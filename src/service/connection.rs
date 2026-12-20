use std::net::IpAddr;
use std::time::{Duration, Instant};

use jiff::Timestamp;

use hostaddr::HostAddr;
use meshtastic::protobufs::from_radio;
use tokio::sync::{broadcast, mpsc, watch};
use tokio_graceful_shutdown::SubsystemHandle;

use crate::state::State;
use crate::types::{Channel, ConnectionState, Device, MeshPacketLogRecord, Toast, UiAction};
use crate::{
    meshtastic::types::{CommandToMeshtastic, MeshtasticEvent},
    state::StateAction,
};

const CONNECTION_CHECK_INTERVAL_MILLIS: u64 = 250;
const RECONNECTION_BACKOFF_BASE_MILLIS: u64 = 1_000;
const RECONNECTION_BACKOFF_MAX_MILLIS: u64 = 30_000;
const BLE_DISCOVERY_TIMEOUT_SECS: u64 = 5;
const MDNS_DISCOVERY_TIMEOUT_SECS: u64 = 5;
const MDNS_MESHTASTIC_DOMAIN: &str = "_meshtastic._tcp.local.";

pub struct ConnectionService {
    ui_action_rx: broadcast::Receiver<UiAction>,
    state_rx: watch::Receiver<State>,
    state_action_tx: mpsc::UnboundedSender<StateAction>,
    stored_action_rx: broadcast::Receiver<StateAction>,
    meshtastic_command_tx: mpsc::UnboundedSender<CommandToMeshtastic>,
    meshtastic_event_rx: broadcast::Receiver<MeshtasticEvent>,
    my_node_key: Option<u32>,
}

impl ConnectionService {
    pub fn new(
        ui_action_rx: broadcast::Receiver<UiAction>,
        state_rx: watch::Receiver<State>,
        state_action_tx: mpsc::UnboundedSender<StateAction>,
        stored_action_rx: broadcast::Receiver<StateAction>,
        meshtastic_command_tx: mpsc::UnboundedSender<CommandToMeshtastic>,
        meshtastic_event_rx: broadcast::Receiver<MeshtasticEvent>,
    ) -> Self {
        Self {
            ui_action_rx,
            state_rx,
            state_action_tx,
            stored_action_rx,
            meshtastic_command_tx,
            meshtastic_event_rx,
            my_node_key: None,
        }
    }

    pub async fn run(mut self, subsys: &mut SubsystemHandle) -> anyhow::Result<()> {
        let mut connection_check_interval =
            tokio::time::interval(Duration::from_millis(CONNECTION_CHECK_INTERVAL_MILLIS));

        loop {
            tokio::select! {
                event = self.stored_action_rx.recv() => self.handle_stored_action(event),
                event = self.ui_action_rx.recv() => self.handle_ui_event(event).await,
                event = self.meshtastic_event_rx.recv() => self.handle_meshtastic_event(event),
                _ = connection_check_interval.tick() => self.check_connection(),
                _ = subsys.on_shutdown_requested() => {
                    tracing::info!("shutdown");
                    break;
                }
            }
        }

        Ok(())
    }

    fn handle_stored_action(&self, event: Result<StateAction, broadcast::error::RecvError>) {
        match event {
            Ok(StateAction::DbLoadCommit | StateAction::DbLoadRollback) => {
                let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::ResumeRadio);
                let _ = self.state_action_tx.send(StateAction::ConnectionLoadNodeConfig);

                let _ = self
                    .state_action_tx
                    .send(StateAction::Toast(Toast::normal("loading node config...")));
            }
            Ok(StateAction::ConnectionStart) => {
                let Some(device) = self.state_rx.borrow().active_device.clone() else {
                    return;
                };

                let _ = match device {
                    Device::Tcp { address, .. } => self
                        .meshtastic_command_tx
                        .send(CommandToMeshtastic::ConnectViaTcp(address.clone())),
                    Device::Ble { address, id, .. } => self
                        .meshtastic_command_tx
                        .send(CommandToMeshtastic::ConnectViaBle(address, id.clone())),
                    Device::Serial { address, .. } => self
                        .meshtastic_command_tx
                        .send(CommandToMeshtastic::ConnectViaSerial(address.to_owned())),
                };
            }
            Err(broadcast::error::RecvError::Lagged(n)) => {
                tracing::warn!("broadcast receiver lagged by {} events", n);
            }
            _ => {}
        }
    }

    async fn handle_ui_event(&mut self, event: Result<UiAction, broadcast::error::RecvError>) {
        match event {
            Ok(app_event) => match app_event {
                UiAction::DeviceSelect(hardware) => {
                    let _ = self.state_action_tx.send(StateAction::DeviceActiveSet(hardware));
                }
                UiAction::Disconnect => {
                    let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::Disconnect);
                }
                UiAction::DeviceRediscover => {
                    if self.state_rx.borrow().device_discovering_state.is_scanning() {
                        return;
                    }

                    let _ = self.state_action_tx.send(StateAction::DeviceDiscoveringStart);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::normal("discovering...")));

                    self.discover_devices();
                }
                UiAction::DeviceNodeDbReset { preserve_favorites } => {
                    let my_node_num = self.state_rx.borrow().my_node_key.expect("should be Some");

                    let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::NodeDbReset {
                        preserve_favorites,
                        my_node_num,
                    });
                }
                UiAction::DeviceReboot => {
                    let my_node_num = self.state_rx.borrow().my_node_key.expect("should be Some");

                    let _ = self
                        .meshtastic_command_tx
                        .send(CommandToMeshtastic::Reboot { my_node_num, secs: 3 });
                }
                UiAction::DeviceSetTime => {
                    let my_node_num = self.state_rx.borrow().my_node_key.expect("should be Some");
                    let timestamp = Timestamp::now().as_second() as u32;

                    let _ = self
                        .meshtastic_command_tx
                        .send(CommandToMeshtastic::SetTime { timestamp, my_node_num });
                }
                UiAction::DeviceShutdown => {
                    let my_node_num = self.state_rx.borrow().my_node_key.expect("should be Some");

                    let _ = self
                        .meshtastic_command_tx
                        .send(CommandToMeshtastic::Shutdown { my_node_num, secs: 3 });
                }
                UiAction::DeviceSubmit(device) => {
                    let _ = self.state_action_tx.send(StateAction::DevicesAdd(device));
                }
                UiAction::DeviceRemove(device) => {
                    let _ = self.state_action_tx.send(StateAction::DevicesRemove(device));
                }
                _ => {}
            },
            Err(broadcast::error::RecvError::Lagged(n)) => {
                tracing::warn!("broadcast receiver lagged by {} events", n);
            }
            _ => {}
        }
    }

    fn handle_meshtastic_event(&mut self, event: Result<MeshtasticEvent, broadcast::error::RecvError>) {
        match event {
            Ok(meshtastic_event) => match meshtastic_event {
                MeshtasticEvent::ConnectionError(error) => {
                    tracing::error!("connection error: {:?}", error);

                    let _ = self.state_action_tx.send(StateAction::ConnectionFail { error });
                }
                MeshtasticEvent::Disconnected => {
                    tracing::info!("disconnected");

                    let _ = self.state_action_tx.send(StateAction::ConnectionStop);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::normal("disconnected")));
                }
                MeshtasticEvent::IncomingRadioPacket(radio_packet) => {
                    let _ = self.state_action_tx.send(StateAction::RxIndicatorTrigger);
                    tracing::debug!("{:?}", radio_packet);

                    match *radio_packet {
                        from_radio::PayloadVariant::MyInfo(my_info) => {
                            self.my_node_key = Some(my_info.my_node_num);

                            let _ = self.state_action_tx.send(StateAction::MyNodeInfoSet {
                                node_key: my_info.my_node_num,
                                nodes_count: my_info.nodedb_count,
                            });
                        }
                        from_radio::PayloadVariant::Metadata(metadata) => {
                            let _ = self
                                .state_action_tx
                                .send(StateAction::DeviceMetadataSet(metadata.clone()));
                        }
                        from_radio::PayloadVariant::Channel(ch) => {
                            let _ = self.state_action_tx.send(StateAction::ChannelSet {
                                key: ch.index as u32,
                                channel: Channel::from(&ch),
                            });
                        }
                        from_radio::PayloadVariant::ConfigCompleteId(_) => {
                            let _ = self.state_action_tx.send(StateAction::ConnectionSuccess);

                            if let Some(my_node_key) = self.my_node_key.take() {
                                let _ = self
                                    .meshtastic_command_tx
                                    .send(CommandToMeshtastic::LoadCannedMessages {
                                        my_node_num: my_node_key,
                                    });
                            }

                            let _ = self
                                .state_action_tx
                                .send(StateAction::Toast(Toast::success("connected")));
                        }
                        from_radio::PayloadVariant::Rebooted(true) => {
                            let _ = self
                                .state_action_tx
                                .send(StateAction::Toast(Toast::success("device has been rebooted")));
                        }
                        _ => {}
                    }
                }
                MeshtasticEvent::IncomingMeshPacket(mesh_packet) => {
                    tracing::debug!("{:?}", mesh_packet);

                    let _ = self.state_action_tx.send(StateAction::RxIndicatorTrigger);

                    let _ = self.state_action_tx.send(StateAction::MeshPacketLogRecordAdd(Box::new(
                        MeshPacketLogRecord::new(*mesh_packet),
                    )));
                }
                MeshtasticEvent::RebootFailed => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("reboot failed")));
                }
                MeshtasticEvent::NodeDbResetSent => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::normal("resetting node db...")));
                }
                MeshtasticEvent::NodeDbResetFailed(e) => {
                    tracing::error!("node db reset failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("node db reset failed")));
                }
                MeshtasticEvent::SetTimeSent => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::normal("set time command sent")));
                }
                MeshtasticEvent::SetTimeFailed(e) => {
                    tracing::error!("set node time failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("set node time failed")));
                }
                MeshtasticEvent::ShutdownFailed => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("shutdown failed")));
                }
                MeshtasticEvent::CannedMessagesLoadFailed => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("canned messages load failed")));
                }
                MeshtasticEvent::CannedMessagesSaveFailed => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("canned messages save failed")));
                }
                _ => {}
            },
            Err(broadcast::error::RecvError::Lagged(n)) => {
                tracing::warn!("broadcast receiver lagged by {} events", n);
            }
            _ => {}
        }
    }

    fn check_connection(&self) {
        let (has_active_device, connection_state, connection_attempt) = {
            let state = self.state_rx.borrow();

            (
                state.active_device.is_some(),
                state.connection_state.clone(),
                state.connection_attempt,
            )
        };

        match (has_active_device, &connection_state) {
            (true, ConnectionState::ProblemDetected { since, .. }) => {
                let backoff_duration = Duration::from_millis(
                    RECONNECTION_BACKOFF_BASE_MILLIS
                        .saturating_mul(2_u64.saturating_pow(connection_attempt))
                        .min(RECONNECTION_BACKOFF_MAX_MILLIS),
                );

                let time_left = backoff_duration.saturating_sub(Instant::now().duration_since(*since));

                let _ = self
                    .state_action_tx
                    .send(StateAction::ReconnectionBackoffSet(time_left));

                if time_left.is_zero() {
                    let _ = self.state_action_tx.send(StateAction::ConnectionStart);
                }
            }
            (true, ConnectionState::NotConnected) => {
                let _ = self.state_action_tx.send(StateAction::ConnectionStart);
            }
            _ => {}
        }
    }

    fn discover_devices(&self) {
        let state_action_tx = self.state_action_tx.clone();

        tokio::spawn(async move {
            let (r1, r2, r3) = tokio::join!(
                discover_serial_devices(state_action_tx.clone()),
                discover_ble_devices(state_action_tx.clone()),
                discover_tcp_devices(state_action_tx.clone()),
            );

            if let Err(e) = r1 {
                tracing::error!("Serial devices discovering failed: {:?}", e);

                let _ = state_action_tx.send(StateAction::Toast(Toast::error("Serial devices discovering failed")));
            }

            if let Err(e) = r2 {
                tracing::error!("BLE devices discovering failed: {:?}", e);

                let _ = state_action_tx.send(StateAction::Toast(Toast::error("BLE devices discovering failed")));
            }

            if let Err(e) = r3 {
                tracing::error!("TCP devices discovering failed: {:?}", e);

                let _ = state_action_tx.send(StateAction::Toast(Toast::error("TCP devices discovering failed")));
            }

            let _ = state_action_tx.send(StateAction::DeviceDiscoveringDone);
        });
    }
}

async fn discover_serial_devices(state_action_tx: mpsc::UnboundedSender<StateAction>) -> anyhow::Result<()> {
    tokio::spawn(async move {
        let ports = meshtastic::utils::stream::available_serial_ports()?;
        let serial_devices = ports.iter().map(|port| Device::Serial {
            address: port.to_owned(),
            name: None,
        });

        for device in serial_devices.into_iter() {
            let _ = state_action_tx.send(StateAction::DevicesDiscoveredAdd(device));
        }

        Ok(())
    })
    .await?
}

async fn discover_ble_devices(state_action_tx: mpsc::UnboundedSender<StateAction>) -> anyhow::Result<()> {
    let devices =
        meshtastic::utils::stream::available_ble_devices(Duration::from_secs(BLE_DISCOVERY_TIMEOUT_SECS)).await?;

    let ble_devices = devices.iter().map(|device| Device::Ble {
        address: device.mac_address,
        id: device.name.clone(),
        name: None,
    });

    for device in ble_devices.into_iter() {
        let _ = state_action_tx.send(StateAction::DevicesDiscoveredAdd(device));
    }

    Ok(())
}

async fn discover_tcp_devices(state_action_tx: mpsc::UnboundedSender<StateAction>) -> anyhow::Result<()> {
    let mdns_daemon = mdns_sd::ServiceDaemon::new()?;
    let receiver = mdns_daemon.browse(MDNS_MESHTASTIC_DOMAIN)?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(MDNS_DISCOVERY_TIMEOUT_SECS);

    let result: anyhow::Result<()> = 'browse: loop {
        let event = match tokio::time::timeout_at(deadline, receiver.recv_async()).await {
            Ok(Ok(event)) => event,
            Ok(Err(_)) => break Ok(()),
            Err(_) => {
                tracing::debug!("mDNS timeout, stopping discovery");
                break Ok(());
            }
        };

        let mdns_sd::ServiceEvent::ServiceResolved(info) = event else {
            continue;
        };

        let short_name = info.txt_properties.get("shortname").map(|txt| txt.val_str().to_owned());

        for addr in info.addresses.iter() {
            let mdns_sd::ScopedIp::V4(ipv4) = addr else {
                continue;
            };

            if let Err(e) = state_action_tx.send(StateAction::DevicesDiscoveredAdd(Device::Tcp {
                address: HostAddr::from_ip_addr(IpAddr::from(*ipv4.addr())).with_port(info.port),
                name: short_name.clone(),
            })) {
                break 'browse Err(e.into());
            }
        }
    };

    if result.is_err() {
        let _ = mdns_daemon.shutdown();
        return result;
    }

    mdns_daemon.shutdown()?;

    Ok(())
}
