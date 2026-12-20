use std::cmp::Ordering;
use std::time::Duration;

use itertools::Itertools;
use jiff::Timestamp;
use meshtastic::protobufs::{self, admin_message, from_radio, log_record, mesh_packet};
use tokio::{
    sync::{broadcast, mpsc, watch},
    time,
};
use tokio_graceful_shutdown::SubsystemHandle;

use crate::{
    meshtastic::types::{CommandToMeshtastic, MeshPacketVariant, MeshtasticEvent},
    state::StateAction,
    types::{Node, UiAction},
};
use crate::{
    meshtastic::types::{DecodedMeshPacketApp, MeshPacket},
    types::{NodePosition, NodeTelemetry, NodesSortBy, Toast, timestamp_to_datetime},
};
use crate::{state::State, ui::helpers::DateTimeExt};

pub const ONLINE_NODE_THRESHOLD_SECS: i64 = 7200;
const UPDATE_ONLINE_NODES_INTERVAL_SECS: u64 = 2;

pub struct NodesService {
    ui_action_rx: broadcast::Receiver<UiAction>,
    state_rx: watch::Receiver<State>,
    state_action_tx: mpsc::UnboundedSender<StateAction>,
    meshtastic_command_tx: mpsc::UnboundedSender<CommandToMeshtastic>,
    meshtastic_event_rx: broadcast::Receiver<MeshtasticEvent>,
}

impl NodesService {
    pub fn new(
        ui_action_rx: broadcast::Receiver<UiAction>,
        state_rx: watch::Receiver<State>,
        state_action_tx: mpsc::UnboundedSender<StateAction>,
        meshtastic_command_tx: mpsc::UnboundedSender<CommandToMeshtastic>,
        meshtastic_event_rx: broadcast::Receiver<MeshtasticEvent>,
    ) -> Self {
        Self {
            ui_action_rx,
            state_rx,
            state_action_tx,
            meshtastic_command_tx,
            meshtastic_event_rx,
        }
    }

    pub async fn run(mut self, subsys: &mut SubsystemHandle) -> anyhow::Result<()> {
        let mut online_nodes_interval = time::interval(Duration::from_secs(UPDATE_ONLINE_NODES_INTERVAL_SECS));

        loop {
            tokio::select! {
                event = self.ui_action_rx.recv() => self.handle_ui_event(event),
                event = self.meshtastic_event_rx.recv() => self.handle_meshtastic_event(event),
                _ = online_nodes_interval.tick() => self.update_online_nodes(),
                _ = subsys.on_shutdown_requested() => {
                    tracing::info!("shutdown");
                    break;
                }
            }
        }

        Ok(())
    }

    fn handle_ui_event(&self, event: Result<UiAction, broadcast::error::RecvError>) {
        match event {
            Ok(app_event) => match app_event {
                UiAction::DirectChat { node_key } => {
                    let _ = self.state_action_tx.send(StateAction::DirectChatStart { node_key });
                }
                UiAction::NodesSortByPrev => {
                    let sort_by = self.state_rx.borrow().nodes_sort_by.prev();

                    let _ = self.state_action_tx.send(StateAction::NodesSortBySet(sort_by));
                }
                UiAction::NodesSortByNext => {
                    let sort_by = self.state_rx.borrow().nodes_sort_by.next();

                    let _ = self.state_action_tx.send(StateAction::NodesSortBySet(sort_by));
                }
                UiAction::NodesFilterChange { query } => {
                    let _ = self.state_action_tx.send(StateAction::NodesFilterSet { query });
                }
                UiAction::NodeInfoBroadcast => {
                    let state = self.state_rx.borrow();
                    let my_node = state.get_my_node().expect("should be Some");

                    let user = match my_node.try_into() {
                        Ok(user) => user,
                        Err(e) => {
                            tracing::error!("NodeInfo broadcast failed: {:?}", e);

                            let _ = self
                                .state_action_tx
                                .send(StateAction::Toast(Toast::error("NodeInfo broadcast failed")));

                            return;
                        }
                    };

                    let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::BroadcastNodeInfo {
                        channel_id: 0,
                        user,
                        my_node_num: my_node.key,
                    });
                }
                UiAction::NodeInfoPopupOpen { node_key } => {
                    let _ = self.state_action_tx.send(StateAction::NodeInfoKeySet { node_key });
                }
                UiAction::NodeInfoPopupClose => {
                    let _ = self.state_action_tx.send(StateAction::NodeInfoKeyUnset);
                }
                UiAction::NodeDelete { node_key } => {
                    let my_node_num = self.state_rx.borrow().my_node_key.expect("should be Some");

                    let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::DeleteNode {
                        node_num: node_key,
                        my_node_num,
                    });
                }
                UiAction::NodeToggleFavorite { node_key } => {
                    let state = self.state_rx.borrow();
                    let my_node_num = state.my_node_key.expect("should be Some");

                    if let Some(node) = state.nodes.get(&node_key) {
                        if node.is_favorite {
                            let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::UnfavoriteNode {
                                node_num: node_key,
                                my_node_num,
                            });
                        } else {
                            let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::FavoriteNode {
                                node: node.clone(),
                                my_node_num,
                            });
                        }
                    }
                }
                UiAction::NodeToggleIgnored { node_key } => {
                    let state = self.state_rx.borrow();
                    let my_node_num = state.my_node_key.expect("should be Some");

                    if let Some(node) = state.nodes.get(&node_key) {
                        if node.is_ignored {
                            let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::UnignoreNode {
                                node_num: node_key,
                                my_node_num,
                            });
                        } else {
                            let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::IgnoreNode {
                                node_num: node_key,
                                my_node_num,
                            });
                        }
                    }
                }
                UiAction::NodeToggleMuted { node_key } => {
                    let my_node_num = self.state_rx.borrow().my_node_key.expect("should be Some");

                    let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::ToggleMutedNode {
                        node_num: node_key,
                        my_node_num,
                    });
                }
                UiAction::RequestNodeInfo { node_key } => {
                    let my_node_num = self.state_rx.borrow().my_node_key.expect("should be Some");

                    let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::RequestNodeInfo {
                        node_num: node_key,
                        my_node_num,
                    });
                }
                UiAction::RequestPosition { node_key } => {
                    let my_node_num = self.state_rx.borrow().my_node_key.expect("should be Some");

                    let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::RequestPosition {
                        node_num: node_key,
                        my_node_num,
                    });
                }
                UiAction::RequestTelemetry { node_key } => {
                    let my_node_num = self.state_rx.borrow().my_node_key.expect("should be Some");

                    let _ = self.meshtastic_command_tx.send(CommandToMeshtastic::RequestTelemetry {
                        node_num: node_key,
                        my_node_num,
                    });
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
                MeshtasticEvent::IncomingRadioPacket(radio_packet) => self.handle_radio_packet(*radio_packet),
                MeshtasticEvent::IncomingMeshPacket(mesh_packet) => self.handle_mesh_packet(*mesh_packet),
                MeshtasticEvent::NodeInfoBroadcastSent => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success("NodeInfo broadcast sent")));
                }
                MeshtasticEvent::NodeInfoBroadcastFailed(e) => {
                    tracing::error!("NodeInfo broadcast failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("NodeInfo broadcast failed")));
                }
                MeshtasticEvent::NodeInfoRequestSent => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success("node info request sent")));
                }
                MeshtasticEvent::NodeInfoRequestFailed(e) => {
                    tracing::error!("node info request failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("node info request failed")));
                }
                MeshtasticEvent::PositionRequestSent => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success("position request sent")));
                }
                MeshtasticEvent::PositionRequestFailed(e) => {
                    tracing::error!("position request failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("position request failed")));
                }
                MeshtasticEvent::TelemetryRequestSent => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success("telemetry request sent")));
                }
                MeshtasticEvent::TelemetryRequestFailed(e) => {
                    tracing::error!("telemetry request failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("telemetry request failed")));
                }
                MeshtasticEvent::NodeRemoveAccepted => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success("node removed")));
                }
                MeshtasticEvent::NodeRemoveFailed(e) => {
                    tracing::error!("node remove failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("node remove failed")));
                }
                MeshtasticEvent::NodeFavoriteAccepted(node_key) => {
                    let _ = self.state_action_tx.send(StateAction::NodeFavorite { node_key });

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success("node marked as favorite")));
                }
                MeshtasticEvent::NodeFavoriteFailed(e) => {
                    tracing::error!("node favorite failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("node favorite failed")));
                }
                MeshtasticEvent::NodeUnfavoriteAccepted(node_key) => {
                    let _ = self.state_action_tx.send(StateAction::NodeUnfavorite { node_key });

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success("node removed from favorite")));
                }
                MeshtasticEvent::NodeUnfavoriteFailed(e) => {
                    tracing::error!("node unfavorite failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("node unfavorite failed")));
                }
                MeshtasticEvent::NodeIgnoreAccepted(node_key) => {
                    let _ = self.state_action_tx.send(StateAction::NodeIgnore { node_key });

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success("node ignored")));
                }
                MeshtasticEvent::NodeIgnoreFailed(e) => {
                    tracing::error!("node ignore failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("node ignore failed")));
                }
                MeshtasticEvent::NodeUnignoreAccepted(node_key) => {
                    let _ = self.state_action_tx.send(StateAction::NodeUnignore { node_key });

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success("node removed from ignore")));
                }
                MeshtasticEvent::NodeUnignoreFailed(e) => {
                    tracing::error!("node unignore failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("node unignore failed")));
                }
                MeshtasticEvent::NodeToggleMutedAccepted(node_key) => {
                    let _ = self.state_action_tx.send(StateAction::NodeToggleMuted { node_key });

                    let is_muted = self
                        .state_rx
                        .borrow()
                        .nodes
                        .get(&node_key)
                        .map(|n| n.is_muted)
                        .unwrap_or_default();

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success(if is_muted {
                            "node unmuted"
                        } else {
                            "node muted"
                        })));
                }
                MeshtasticEvent::NodeToggleMutedFailed(e) => {
                    tracing::error!("node toggle muted failed: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("node toggle muted failed")));
                }
                _ => {}
            },
            Err(broadcast::error::RecvError::Lagged(n)) => {
                tracing::warn!("broadcast receiver lagged by {} events", n);
            }
            _ => {}
        }
    }

    fn handle_radio_packet(&mut self, radio_packet: from_radio::PayloadVariant) {
        match radio_packet {
            from_radio::PayloadVariant::NodeInfo(node_info) => {
                let _ = self.state_action_tx.send(StateAction::NodesLoaderIncrement);

                match Node::try_from(&node_info) {
                    Ok(node) => {
                        let node_key = node.key;
                        let last_heard = node.last_heard.unwrap_or_else(Timestamp::now);

                        let _ = self.state_action_tx.send(StateAction::NodeInit(node));
                        if let Some(position) = node_info.position {
                            let _ = self
                                .state_action_tx
                                .send(StateAction::NodeLastPositionSet(NodePosition {
                                    node_key,
                                    datetime: last_heard,
                                    position,
                                }));
                        }

                        if let Some(device_metrics) = node_info.device_metrics {
                            let _ =
                                self.state_action_tx
                                    .send(StateAction::NodeLastTelemetrySet(Box::new(NodeTelemetry {
                                        node_key,
                                        datetime: last_heard,
                                        variant: meshtastic::protobufs::telemetry::Variant::DeviceMetrics(
                                            device_metrics,
                                        ),
                                    })));
                        }
                    }
                    Err(e) => {
                        tracing::debug!(node_key = node_info.num, "can't convert NodeInfo into Node: {:?}", e);
                    }
                };
            }
            from_radio::PayloadVariant::ClientNotification(notification) => {
                let _ = self
                    .state_action_tx
                    .send(StateAction::Toast(match notification.level() {
                        log_record::Level::Warning => Toast::warning(notification.message),
                        log_record::Level::Error | log_record::Level::Critical => Toast::error(notification.message),
                        _ => Toast::normal(notification.message),
                    }));
            }
            _ => {}
        }
    }

    fn handle_mesh_packet(&mut self, MeshPacket { packet, variant }: MeshPacket) {
        if packet.transport_mechanism() != mesh_packet::TransportMechanism::TransportInternal {
            let _ = self.state_action_tx.send(StateAction::NodeInit((&packet).into()));
        }

        let my_node_key = self.state_rx.borrow().my_node_key;

        match variant {
            MeshPacketVariant::Decoded { app, .. } => match app {
                DecodedMeshPacketApp::NodeinfoApp(user) if Some(packet.from) != my_node_key => {
                    match Node::try_from((&packet, &user)) {
                        Ok(node) => {
                            let _ = self.state_action_tx.send(StateAction::NodeUpdate(node));
                        }
                        Err(e) => {
                            tracing::debug!(node_key = packet.from, "can't convert NodeInfo into Node: {:?}", e);
                        }
                    };
                }
                DecodedMeshPacketApp::AdminApp(admin_message) => match admin_message.payload_variant {
                    Some(admin_message::PayloadVariant::SetOwner(user)) => {
                        let _ = self.state_action_tx.send(StateAction::NodeOwnerSet((&user).into()));
                    }
                    Some(admin_message::PayloadVariant::RemoveByNodenum(node_key)) => {
                        let _ = self.state_action_tx.send(StateAction::NodeDelete { node_key });
                    }
                    _ => {}
                },
                DecodedMeshPacketApp::TelemetryApp(protobufs::Telemetry {
                    time,
                    variant: Some(telemetry_variant),
                }) => {
                    let node_telemetry = NodeTelemetry {
                        node_key: packet.from,
                        datetime: timestamp_to_datetime(Some(time)).unwrap_or_else(Timestamp::now),
                        variant: telemetry_variant.clone(),
                    };

                    let _ = self
                        .state_action_tx
                        .send(StateAction::NodeLastTelemetrySet(Box::new(node_telemetry)));
                }
                DecodedMeshPacketApp::PositionApp(position) => {
                    let node_position = NodePosition {
                        node_key: packet.from,
                        datetime: packet.rx_time.timestamp_to_datetime().unwrap_or_else(Timestamp::now),
                        position,
                    };

                    let _ = self
                        .state_action_tx
                        .send(StateAction::NodeLastPositionSet(node_position));
                }
                _ => {}
            },
            _ => {}
        }

        let _ = self.state_action_tx.send(StateAction::NodeUpdateLastHeard {
            node_key: packet.from,
            hops: packet.hop_start.saturating_sub(packet.hop_limit),
            snr: packet.rx_snr,
            rssi: packet.rx_rssi,
        });

        self.update_online_nodes();
    }

    fn update_online_nodes(&self) {
        let count = self.state_rx.borrow().nodes.iter().fold(0, |mut counter, (_, node)| {
            if node.is_online() {
                counter += 1;
            }

            counter
        });

        let _ = self.state_action_tx.send(StateAction::NodesOnlineSet { count });
    }
}

pub fn update_nodes_view(state: &mut State) {
    let filter: Vec<&str> = state
        .nodes_filter
        .split_whitespace()
        .map(|t| t.trim())
        .filter(|s| !s.is_empty())
        .collect();

    state.nodes_view = state
        .nodes
        .values()
        .filter(|node| {
            if filter.is_empty() {
                return true;
            }

            let online_token = if node.is_online() { "$online" } else { "$offline" };

            let traceroute_token = if state
                .nodes_traceroutes
                .get(&node.key)
                .map(|nt| !nt.is_empty())
                .unwrap_or(false)
            {
                "$traceroute"
            } else {
                ""
            };

            let telemetry_token = if state.nodes_last_telemetry.contains_key(&node.key) {
                "$telemetry"
            } else {
                ""
            };

            let position_token = if state.nodes_last_position.contains_key(&node.key) {
                "$position"
            } else {
                ""
            };

            filter.iter().all(|token| {
                node.fulltext.contains(token)
                    || online_token.contains(token)
                    || traceroute_token.contains(token)
                    || telemetry_token.contains(token)
                    || position_token.contains(token)
            })
        })
        .sorted_by(|n1, n2| {
            match (Some(n1.key) == state.my_node_key, Some(n2.key) == state.my_node_key) {
                (true, true) => return Ordering::Equal,
                (false, true) => return Ordering::Greater,
                (true, false) => return Ordering::Less,
                _ => {}
            };

            match &state.nodes_sort_by {
                NodesSortBy::Hops => n1
                    .hops
                    .unwrap_or(u32::MAX)
                    .cmp(&n2.hops.unwrap_or(u32::MAX))
                    .then(n1.snr.total_cmp(&n2.snr).reverse()),
                NodesSortBy::LastHeard => n1
                    .last_heard
                    .unwrap_or(Timestamp::default())
                    .cmp(&n2.last_heard.unwrap_or(Timestamp::default()))
                    .reverse(),
                NodesSortBy::ShortName => n1.short_name().cmp(&n2.short_name()),
                NodesSortBy::LongName => n1.long_name().cmp(&n2.long_name()),
                NodesSortBy::HwModel => n1
                    .hw_model()
                    .cmp(&n2.hw_model())
                    .then(n1.short_name().cmp(&n2.short_name())),
                NodesSortBy::Role => n1.role().cmp(&n2.role()).then(
                    n1.hops
                        .unwrap_or(u32::MAX)
                        .cmp(&n2.hops.unwrap_or(u32::MAX))
                        .then(n1.snr.total_cmp(&n2.snr).reverse()),
                ),
            }
        })
        .map(|node| node.key)
        .collect();
}
