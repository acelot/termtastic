use itertools::Itertools;
use jiff::Timestamp;
use meshtastic::protobufs::telemetry::Variant::DeviceMetrics;
use meshtastic::protobufs::{config, module_config, routing, telemetry};
use ordermap::OrderSet;
use ordermap::map::Entry::{Occupied, Vacant};
use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};
use std::iter;
use std::time::{Duration, Instant};
use tokio::{
    sync::{broadcast, mpsc, watch},
    time,
};
use tokio_graceful_shutdown::SubsystemHandle;
use uuid::Uuid;

use crate::service::{
    DEVICE_METRICS_TIME_LIMIT_HOURS, update_nodeinfo_telemetry, update_nodes_view, update_settings_menu,
    update_terminal_title,
};
use crate::state::{ChatState, MAX_MESH_PACKETS_LOG_RECORDS};
use crate::types::{
    Chat, ChatPosition, DbLoadState, DeliveryState, Message, Node, NodeTelemetry, NodeTelemetryTyped,
    SettingsFormItems, Traceroute, TracerouteIndicatorState, TracerouteItem, TracerouteState,
};
use crate::{
    state::{MAX_LOG_RECORDS, State, StateAction},
    types::{ConnectionState, DeviceDiscoveringState, FormItemKey, SettingsFormState, Tab},
};

const TICK_INTERVAL_MILLIS: u64 = 33;
const RX_INDICATOR_TIMEOUT_MILLIS: u128 = 250;
const DB_INDICATOR_TIMEOUT_MILLIS: u128 = 250;
const TOAST_QUICK_TIMEOUT_MILLIS: u128 = 500;
const SPLASH_LOGO_TIMEOUT_MILLIS: u128 = 1500;

pub struct Store {
    state_action_rx: mpsc::UnboundedReceiver<StateAction>,
    state_tx: watch::Sender<State>,
    stored_action_tx: broadcast::Sender<StateAction>,
}

impl Store {
    pub fn new(
        initial_state: State,
    ) -> (
        Self,
        mpsc::UnboundedSender<StateAction>,
        watch::Receiver<State>,
        broadcast::Receiver<StateAction>,
    ) {
        let (state_action_tx, state_action_rx) = mpsc::unbounded_channel::<StateAction>();
        let (state_tx, state_rx) = watch::channel(initial_state);
        let (stored_action_tx, stored_action_rx) = broadcast::channel::<StateAction>(1000);

        (
            Self {
                state_action_rx,
                state_tx,
                stored_action_tx,
            },
            state_action_tx,
            state_rx,
            stored_action_rx,
        )
    }

    pub async fn run(mut self, subsys: &mut SubsystemHandle) -> anyhow::Result<()> {
        let mut tick_interval = time::interval(Duration::from_millis(TICK_INTERVAL_MILLIS));

        loop {
            tokio::select! {
                Some(action) = self.state_action_rx.recv() => self.handle_action(action)?,
                _ = tick_interval.tick() => self.handle_tick()?,
                _ = subsys.on_shutdown_requested() => {
                    tracing::info!("shutdown");
                    break;
                }
            }
        }

        Ok(())
    }

    fn handle_action(&mut self, action: StateAction) -> anyhow::Result<()> {
        let mut rebroadcast_action = action.should_rebroadcast().then(|| action.clone());

        let is_changed: bool = match action {
            StateAction::SplashLogo => {
                self.state_tx.send_modify(|state| {
                    state.splash_logo = true;
                    state.splash_logo_t = Instant::now();
                });

                true
            }
            StateAction::AppConfigApply(cfg) => {
                self.state_tx.send_modify(|state| {
                    state.active_tab = cfg.active_tab;
                    state.active_device = cfg.active_device;
                    state.devices = cfg.devices;
                    state.nodes_sort_by = cfg.nodes_sort_by;
                    state.nodes_filter = cfg.nodes_filter;
                    state.app_ui_config = cfg.ui_config;
                    state.app_general_config = cfg.general_config;
                    state.theme_preview = None;
                    state.dashboard_layout = cfg.dashboard_layout;

                    update_nodes_view(state);
                    update_terminal_title(state);
                    update_settings_menu(state);
                });

                true
            }
            StateAction::TabSwitchToNext => {
                self.state_tx.send_modify(|state| {
                    state.active_tab = state.active_tab.next();
                    update_terminal_title(state);
                });

                true
            }
            StateAction::TabSwitchToPrevious => {
                self.state_tx.send_modify(|state| {
                    state.active_tab = state.active_tab.prev();
                    update_terminal_title(state);
                });

                true
            }
            StateAction::DeviceActiveSet(device) => {
                self.state_tx.send_modify(|state| {
                    state.active_device = Some(device);
                });

                true
            }
            StateAction::ConnectionStart => {
                self.state_tx.send_modify(|state| {
                    state.connection_state = ConnectionState::Connecting;
                    state.connection_attempt += 1;
                    state.reconnection_backoff = None;

                    tracing::debug!("connection attempt #{}", state.connection_attempt);
                });

                true
            }
            StateAction::ConnectionFail { error } => {
                self.state_tx.send_modify(|state| {
                    state.connection_state = ConnectionState::ProblemDetected {
                        since: Instant::now(),
                        error,
                    };

                    state.device_config = Default::default();
                    state.device_module_config = Default::default();
                    state.nodes_loader_current = 0;
                    state.nodes_loader_total = 0;
                    state.settings_form_data = None;
                    state.settings_form_is_changed = false;
                    state.settings_form_original_data = None;
                    state.settings_form_state = Default::default();

                    update_settings_menu(state);
                });

                true
            }
            StateAction::ConnectionStop => {
                self.state_tx.send_modify(|state| {
                    state.reset_connection();

                    update_nodes_view(state);
                    update_settings_menu(state);
                    update_terminal_title(state);
                });

                true
            }
            StateAction::ConnectionLoadDbData => {
                self.state_tx.send_modify(|state| {
                    state.connection_state = ConnectionState::LoadingDbData;
                });

                true
            }
            StateAction::ConnectionLoadNodeConfig => {
                self.state_tx.send_modify(|state| {
                    state.connection_state = ConnectionState::LoadingNodeConfig;
                });

                true
            }
            StateAction::ConnectionSuccess => {
                self.state_tx.send_modify(|state| {
                    state.connection_state = ConnectionState::Connected;
                    state.connection_attempt = 0;
                    state.reconnection_backoff = None;

                    update_settings_menu(state);
                });

                true
            }
            StateAction::DbLoadRollback => {
                self.state_tx.send_modify(|state| {
                    state.db_load_transaction_nodes = None;
                    state.db_load_transaction_nodes_last_telemetry = None;
                    state.db_load_transaction_nodes_last_position = None;
                    state.db_load_transaction_chat_position = None;
                    state.db_load_transaction_messages = None;
                    state.db_load_transaction_traceroutes = None;
                    state.db_load_transaction_my_node_device_metrics = None;
                    state.db_load_state = DbLoadState::Failed;
                });

                true
            }
            StateAction::DbLoadCommit => {
                self.state_tx.send_modify(|state| {
                    // nodes
                    if let Some(nodes) = state.db_load_transaction_nodes.take() {
                        for node in nodes {
                            if state.is_my_node(node.key) {
                                continue;
                            }

                            match state.nodes.entry(node.key) {
                                Entry::Vacant(entry) => {
                                    entry.insert(node);
                                }
                                Entry::Occupied(mut entry) => {
                                    if node.last_heard > entry.get().last_heard {
                                        entry.insert(node);
                                    }
                                }
                            }
                        }
                    }

                    // nodes last telemetry
                    if let Some(last_telemetry) = state.db_load_transaction_nodes_last_telemetry.take() {
                        for telemetry in last_telemetry {
                            set_last_telemetry(telemetry, state);
                        }
                    }

                    // nodes last position
                    if let Some(last_position) = state.db_load_transaction_nodes_last_position.take() {
                        state.nodes_last_position = last_position;
                    }

                    // messages
                    if let Some(messages) = state.db_load_transaction_messages.take() {
                        for message in messages {
                            add_message(message, state);
                        }

                        let chat_position = state.db_load_transaction_chat_position.take().unwrap_or_default();

                        for (chat, chat_state) in state.chats.iter_mut() {
                            if let Some(ChatPosition { selected_id, max_id }) = chat_position.get(chat).cloned()
                                && chat_state.ids.contains(&selected_id)
                            {
                                chat_state.position = ChatPosition { selected_id, max_id };
                            } else {
                                chat_state.select_last();
                            }
                        }
                    }

                    // traceroutes
                    if let Some(traceroutes) = state.db_load_transaction_traceroutes.take() {
                        for t in traceroutes {
                            add_node_traceroute(t.node_key, t.message_id, state);
                            state.traceroutes.insert(t.message_id, t);
                        }
                    }

                    // my node device metrics
                    if let Some(metrics) = state.db_load_transaction_my_node_device_metrics.take() {
                        state.my_node_device_metrics = VecDeque::from(metrics);
                    }

                    update_nodes_view(state);

                    state.db_load_state = DbLoadState::Loaded;
                });

                true
            }
            StateAction::DbIndicatorTrigger => {
                self.state_tx.send_modify(|state| {
                    state.db_indicator = true;
                    state.db_indicator_t = Instant::now();
                });

                true
            }
            StateAction::DbNodesLoad(nodes) => {
                self.state_tx.send_modify(|state| {
                    state.db_load_transaction_nodes = Some(nodes);
                });

                true
            }
            StateAction::DbNodesLastTelemetryLoad(last_telemetry) => {
                self.state_tx.send_modify(|state| {
                    state.db_load_transaction_nodes_last_telemetry = Some(last_telemetry);
                });

                true
            }
            StateAction::DbNodesLastPositionLoad(position) => {
                self.state_tx.send_modify(|state| {
                    state.db_load_transaction_nodes_last_position = Some(position);
                });

                true
            }
            StateAction::DbChatPositionLoad(chat_position) => {
                self.state_tx.send_modify(|state| {
                    state.db_load_transaction_chat_position = Some(chat_position);
                });

                true
            }
            StateAction::DbMessagesLoad(messages) => {
                self.state_tx.send_modify(|state| {
                    state.db_load_transaction_messages = Some(messages);
                });

                true
            }
            StateAction::DbTracerouteLoad(traceroutes) => {
                self.state_tx.send_modify(|state| {
                    state.db_load_transaction_traceroutes = Some(traceroutes);
                });

                true
            }
            StateAction::DbMyNodeDeviceMetricsLoad(metrics) => {
                self.state_tx.send_modify(|state| {
                    state.db_load_transaction_my_node_device_metrics = Some(metrics);
                });

                true
            }
            StateAction::ReconnectionBackoffSet(duration) => {
                self.state_tx.send_modify(|state| {
                    state.reconnection_backoff = Some(duration);
                });

                true
            }
            StateAction::LogRecordAdd(mut r) => {
                self.state_tx.send_modify(|state| {
                    if state.logs.len() >= MAX_LOG_RECORDS {
                        state.logs.pop_front();
                    }

                    r.id = state.logs.back().map_or(0, |last| last.id + 1);
                    state.logs.push_back(r);
                });

                true
            }
            StateAction::MeshPacketLogRecordAdd(mut r) => {
                self.state_tx.send_modify(|state| {
                    if state.mesh_packets_log.len() >= MAX_MESH_PACKETS_LOG_RECORDS {
                        state.mesh_packets_log.pop_front();
                    }

                    r.id = state.mesh_packets_log.back().map_or(0, |last| last.id + 1);
                    state.mesh_packets_log.push_back(*r);
                });

                true
            }
            StateAction::DevicesDiscoveredAdd(device) => {
                self.state_tx.send_modify(|state| {
                    state.devices_discovered.replace(device);
                });

                true
            }
            StateAction::DeviceDiscoveringStart => {
                self.state_tx.send_modify(|state| {
                    state.device_discovering_state = DeviceDiscoveringState::Scanning;
                    state.devices_discovered = Default::default();
                });

                true
            }
            StateAction::DeviceDiscoveringDone => {
                self.state_tx.send_modify(|state| {
                    state.device_discovering_state = DeviceDiscoveringState::Finished;
                });

                true
            }
            StateAction::DevicesAdd(device) => {
                self.state_tx.send_modify(|state| {
                    state.devices.replace(device);
                });

                true
            }
            StateAction::DevicesRemove(device) => self.state_tx.send_if_modified(|state| state.devices.remove(&device)),
            StateAction::DeviceConfigSet(variant) => {
                self.state_tx.send_modify(|state| match variant {
                    config::PayloadVariant::Bluetooth(cfg) => {
                        state.device_config.bluetooth = Some(cfg);
                    }
                    config::PayloadVariant::Device(cfg) => {
                        state.device_config.device = Some(cfg);
                    }
                    config::PayloadVariant::DeviceUi(cfg) => {
                        state.device_config.device_ui = Some(cfg);
                    }
                    config::PayloadVariant::Display(cfg) => {
                        state.device_config.display = Some(cfg);
                    }
                    config::PayloadVariant::Lora(cfg) => {
                        state.device_config.lora = Some(cfg);
                    }
                    config::PayloadVariant::Network(cfg) => {
                        state.device_config.network = Some(cfg);
                    }
                    config::PayloadVariant::Position(cfg) => {
                        state.device_config.position = Some(cfg);
                    }
                    config::PayloadVariant::Power(cfg) => {
                        state.device_config.power = Some(cfg);
                    }
                    config::PayloadVariant::Security(cfg) => {
                        state.device_config.security = Some(cfg);
                    }
                    config::PayloadVariant::Sessionkey(cfg) => {
                        state.device_config.sessionkey = Some(cfg);
                    }
                });

                true
            }
            StateAction::DeviceModuleConfigSet(variant) => {
                self.state_tx.send_modify(|state| match variant {
                    module_config::PayloadVariant::AmbientLighting(cfg) => {
                        state.device_module_config.ambient_lighting = Some(cfg);
                    }
                    module_config::PayloadVariant::Audio(cfg) => {
                        state.device_module_config.audio = Some(cfg);
                    }
                    module_config::PayloadVariant::CannedMessage(cfg) => {
                        state.device_module_config.canned_message = Some(cfg);
                    }
                    module_config::PayloadVariant::DetectionSensor(cfg) => {
                        state.device_module_config.detection_sensor = Some(cfg);
                    }
                    module_config::PayloadVariant::ExternalNotification(cfg) => {
                        state.device_module_config.external_notification = Some(cfg);
                    }
                    module_config::PayloadVariant::Mqtt(cfg) => {
                        state.device_module_config.mqtt = Some(cfg);
                    }
                    module_config::PayloadVariant::NeighborInfo(cfg) => {
                        state.device_module_config.neighbor = Some(cfg);
                    }
                    module_config::PayloadVariant::Paxcounter(cfg) => {
                        state.device_module_config.paxcounter = Some(cfg);
                    }
                    module_config::PayloadVariant::RangeTest(cfg) => {
                        state.device_module_config.range_test = Some(cfg);
                    }
                    module_config::PayloadVariant::RemoteHardware(cfg) => {
                        state.device_module_config.remote_hardware = Some(cfg);
                    }
                    module_config::PayloadVariant::Serial(cfg) => {
                        state.device_module_config.serial = Some(cfg);
                    }
                    module_config::PayloadVariant::Statusmessage(cfg) => {
                        state.device_module_config.status_message = Some(cfg);
                    }
                    module_config::PayloadVariant::StoreForward(cfg) => {
                        state.device_module_config.store_forward = Some(cfg);
                    }
                    module_config::PayloadVariant::Telemetry(cfg) => {
                        state.device_module_config.telemetry = Some(cfg);
                    }
                    module_config::PayloadVariant::TrafficManagement(cfg) => {
                        state.device_module_config.traffic_management = Some(cfg);
                    }
                    module_config::PayloadVariant::Tak(cfg) => {
                        state.device_module_config.tak = Some(cfg);
                    }
                    module_config::PayloadVariant::MeshBeacon(cfg) => {
                        state.device_module_config.mesh_beacon = Some(cfg);
                    }
                });

                true
            }
            StateAction::DeviceMetadataSet(metadata) => {
                self.state_tx.send_modify(|state| {
                    let cleaned_version = metadata.firmware_version.split('.').take(3).join(".");

                    state.device_fw_version = semver::Version::parse(&cleaned_version)
                        .inspect_err(|e| {
                            tracing::warn!("can't parse firmware version \"{}\": {}", metadata.firmware_version, e)
                        })
                        .ok();

                    state.device_metadata = Some(metadata);

                    update_settings_menu(state);
                });

                true
            }
            StateAction::DeviceCannedMessagesSet { messages } => {
                self.state_tx.send_modify(|state| {
                    state.device_canned_messages = Some(messages);
                });

                true
            }
            StateAction::NodesLoaderIncrement => {
                self.state_tx.send_modify(|state| {
                    state.nodes_loader_current += 1;
                });

                true
            }
            StateAction::NodeInit(node) => self.state_tx.send_if_modified(|state| node_init(node, state)),
            StateAction::NodeInfoKeySet { node_key } => {
                self.state_tx.send_modify(|state| {
                    state.nodeinfo_key = Some(node_key);

                    update_nodeinfo_telemetry(state);
                });

                true
            }
            StateAction::NodeInfoKeyUnset => {
                self.state_tx.send_modify(|state| {
                    state.nodeinfo_key = None;
                    state.nodeinfo_telemetry = Default::default();
                    state.nodeinfo_position = Default::default();
                });

                true
            }
            StateAction::NodeInfoPositionSet(items) => {
                self.state_tx.send_modify(|state| {
                    state.nodeinfo_position = items;
                });

                true
            }
            StateAction::NodeUpdate(node) => self.state_tx.send_if_modified(|state| {
                let Some(existing_node) = state.nodes.get_mut(&node.key) else {
                    return false;
                };

                existing_node.user = node.user;
                existing_node.hops = node.hops;
                existing_node.last_heard = node.last_heard;
                existing_node.snr = node.snr;
                existing_node.rssi = node.rssi;
                existing_node.update_fulltext();

                update_nodes_view(state);
                update_terminal_title(state);

                true
            }),
            StateAction::NodeUpdateLastHeard {
                node_key,
                hops,
                snr,
                rssi,
            } => self.state_tx.send_if_modified(|state| {
                let Some(node) = state.nodes.get_mut(&node_key) else {
                    return false;
                };

                node.last_heard = Some(Timestamp::now());
                node.hops = Some(hops);

                if hops == 0 {
                    node.snr = snr;
                    node.rssi = rssi;
                }

                node.update_fulltext();

                update_nodes_view(state);

                true
            }),
            StateAction::NodeDelete { node_key } => self.state_tx.send_if_modified(|state| {
                if state.nodes.remove(&node_key).is_none() {
                    return false;
                }

                state.nodes_last_telemetry.remove(&node_key);

                if let Some(nodeinfo_key) = state.nodeinfo_key
                    && nodeinfo_key == node_key
                {
                    state.nodeinfo_key = None;
                    state.nodeinfo_telemetry = Default::default();
                }

                update_nodes_view(state);

                true
            }),
            StateAction::NodeFavorite { node_key } => self.state_tx.send_if_modified(|state| {
                let Some(node) = state.nodes.get_mut(&node_key) else {
                    return false;
                };

                node.is_favorite = true;
                node.update_fulltext();
                update_nodes_view(state);

                true
            }),
            StateAction::NodeUnfavorite { node_key } => self.state_tx.send_if_modified(|state| {
                let Some(node) = state.nodes.get_mut(&node_key) else {
                    return false;
                };

                node.is_favorite = false;
                node.update_fulltext();
                update_nodes_view(state);

                true
            }),
            StateAction::NodeIgnore { node_key } => self.state_tx.send_if_modified(|state| {
                let Some(node) = state.nodes.get_mut(&node_key) else {
                    return false;
                };

                node.is_ignored = true;
                node.update_fulltext();
                update_nodes_view(state);

                true
            }),
            StateAction::NodeUnignore { node_key } => self.state_tx.send_if_modified(|state| {
                let Some(node) = state.nodes.get_mut(&node_key) else {
                    return false;
                };

                node.is_ignored = false;
                node.update_fulltext();
                update_nodes_view(state);

                true
            }),
            StateAction::NodeToggleMuted { node_key } => self.state_tx.send_if_modified(|state| {
                let Some(node) = state.nodes.get_mut(&node_key) else {
                    return false;
                };

                node.is_muted = !node.is_muted;
                node.update_fulltext();
                update_nodes_view(state);

                true
            }),
            StateAction::NodeOwnerSet(user) => self.state_tx.send_if_modified(|state| {
                let Some(my_node_key) = state.my_node_key else {
                    tracing::warn!("node owner not set: my node key is unknown");
                    return false;
                };

                if let Some(node) = state.nodes.get_mut(&my_node_key) {
                    node.user = Some(user);
                    node.update_fulltext();

                    update_nodes_view(state);
                    update_terminal_title(state);

                    return true;
                }

                false
            }),
            StateAction::NodeLastTelemetrySet(node_telemetry) => {
                self.state_tx.send_modify(|state| {
                    if let DeviceMetrics(data) = node_telemetry.variant
                        && Some(node_telemetry.node_key) == state.my_node_key
                    {
                        state.my_node_device_metrics.push_back(NodeTelemetryTyped {
                            datetime: node_telemetry.datetime,
                            data,
                        });

                        // remove old records
                        let old = Timestamp::now() - Duration::from_hours(DEVICE_METRICS_TIME_LIMIT_HOURS);

                        loop {
                            if let Some(oldest) = state.my_node_device_metrics.front()
                                && oldest.datetime < old
                            {
                                state.my_node_device_metrics.pop_front();
                            } else {
                                break;
                            }
                        }
                    }

                    set_last_telemetry(*node_telemetry, state);
                    update_nodeinfo_telemetry(state);
                    update_nodes_view(state);
                });

                true
            }
            StateAction::NodeLastPositionSet(node_position) => {
                self.state_tx.send_modify(|state| {
                    if Some(node_position.node_key) == state.nodeinfo_key {
                        state.nodeinfo_position.insert(0, node_position.clone());
                    }

                    state.nodes_last_position.insert(node_position.node_key, node_position);

                    update_nodes_view(state);
                });

                true
            }
            StateAction::ChannelSet { key, channel } => {
                self.state_tx.send_modify(|state| {
                    let chat = Chat::Channel(key);

                    if channel.role.is_disabled() {
                        state.chats.remove(&chat);

                        if state.active_chat.as_ref() == Some(&chat) {
                            state.active_chat = None;
                            update_terminal_title(state);
                        }
                    } else if !state.chats.contains_key(&chat) {
                        state.chats.insert_sorted(chat, ChatState::default());
                    }

                    state.channels.insert(key, channel);
                });

                true
            }
            StateAction::ActiveChatSet(chat) => {
                self.state_tx.send_modify(|state| {
                    state.active_chat = Some(chat);
                    update_terminal_title(state);
                });

                true
            }
            StateAction::ActiveChatUnset => {
                self.state_tx.send_modify(|state| {
                    state.active_chat = None;
                    update_terminal_title(state);
                });

                true
            }
            StateAction::ChatPurge(chat) => self.state_tx.send_if_modified(|state| {
                let my_node_key = state.my_node_key.expect("should be Some");

                let message_ids: Vec<Uuid> = state
                    .messages
                    .iter()
                    .filter_map(|(id, m)| {
                        if chat == Chat::from((m, my_node_key)) {
                            Some(iter::once(*id).chain(m.reactions.clone()).collect::<Vec<Uuid>>())
                        } else {
                            None
                        }
                    })
                    .flatten()
                    .collect();

                let packet_ids: Vec<u32> = message_ids
                    .iter()
                    .filter_map(|id| state.messages.get(id).map(|m| m.packet_id))
                    .collect();

                for message_id in message_ids {
                    state.messages.remove(&message_id);
                }

                for packet_id in packet_ids {
                    state.packets_id_map.remove(&packet_id);
                }

                match chat {
                    Chat::Channel(key) => {
                        if state
                            .channels
                            .get(&key)
                            .map(|ch| ch.role.is_disabled())
                            .unwrap_or(false)
                        {
                            state.chats.remove(&chat);
                        } else {
                            if let Some(chat_state) = state.chats.get_mut(&chat) {
                                chat_state.clear();
                            }
                        }
                    }
                    Chat::Direct(_) => {
                        state.chats.remove(&chat);
                    }
                };

                true
            }),
            StateAction::ChatSelectMessage(chat, message_id) => self
                .state_tx
                .send_if_modified(|state| state.chats.entry(chat).or_default().select(message_id)),
            StateAction::RxIndicatorTrigger => {
                self.state_tx.send_modify(|state| {
                    state.rx_indicator_t = Instant::now();
                    state.rx_indicator = true;
                });

                true
            }
            StateAction::NodesSortBySet(sort_by) => {
                self.state_tx.send_modify(|state| {
                    state.nodes_sort_by = sort_by;
                    update_nodes_view(state);
                });

                true
            }
            StateAction::NodesFilterSet { query } => {
                self.state_tx.send_modify(|state| {
                    state.nodes_filter = query.to_lowercase();
                    update_nodes_view(state);
                });

                true
            }
            StateAction::NodesOnlineSet { count } => self.state_tx.send_if_modified(|state| {
                if state.online_nodes == count {
                    return false;
                }

                state.online_nodes = count;

                true
            }),
            StateAction::MyNodeInfoSet { node_key, nodes_count } => {
                self.state_tx.send_modify(|state| {
                    state.my_node_key = Some(node_key);
                    state.nodes_loader_total = nodes_count;

                    update_nodes_view(state);
                });

                true
            }
            StateAction::DirectChatStart { node_key } => {
                self.state_tx.send_modify(|state| {
                    let chat = Chat::Direct(node_key);

                    if !state.chats.contains_key(&chat) {
                        state.chats.insert_sorted(chat, ChatState::default());
                    }

                    state.nodeinfo_key = None;
                    state.active_chat = Some(chat);
                    state.active_tab = Tab::Chat;
                    update_terminal_title(state);
                });

                true
            }
            StateAction::MessageAdd(mut message) => {
                self.state_tx.send_modify(|state| {
                    if message.reply_packet_id > 0 && message.reply_id.is_nil() {
                        message.reply_id = state
                            .packets_id_map
                            .get(&message.reply_packet_id)
                            .cloned()
                            .unwrap_or(Uuid::nil());
                    }

                    rebroadcast_action = Some(StateAction::MessageAdd(message.clone()));

                    add_message(message, state);
                });

                true
            }
            StateAction::MessageSending { packet_id } => self.state_tx.send_if_modified(|state| {
                let Some(message_id) = state.packets_id_map.get(&packet_id) else {
                    return false;
                };

                if let Some(message) = state.messages.get_mut(message_id) {
                    message.delivery_state = Some(DeliveryState::Sending);

                    return true;
                }

                false
            }),
            StateAction::MessageDeliveredToRecipient { packet_id } => self.state_tx.send_if_modified(|state| {
                let Some(message_id) = state.packets_id_map.get(&packet_id) else {
                    return false;
                };

                if let Some(message) = state.messages.get_mut(message_id) {
                    message.delivery_state = Some(DeliveryState::DeliveredToRecipient);

                    return true;
                }

                false
            }),
            StateAction::MessageDeliveredToRecipientProven { packet_id } => self.state_tx.send_if_modified(|state| {
                let Some(message_id) = state.packets_id_map.get(&packet_id) else {
                    return false;
                };

                if let Some(message) = state.messages.get_mut(message_id) {
                    message.delivery_state = Some(DeliveryState::DeliveredToRecipientProven);

                    return true;
                }

                false
            }),
            StateAction::MessageDeliveryProofFailed { packet_id } => self.state_tx.send_if_modified(|state| {
                let Some(message_id) = state.packets_id_map.get(&packet_id) else {
                    return false;
                };

                if let Some(message) = state.messages.get_mut(message_id) {
                    message.delivery_state = Some(DeliveryState::DeliveryProofFailed);

                    return true;
                }

                false
            }),
            StateAction::MessageDeliveredToMesh { packet_id } => self.state_tx.send_if_modified(|state| {
                let Some(message_id) = state.packets_id_map.get(&packet_id) else {
                    return false;
                };

                if let Some(message) = state.messages.get_mut(message_id) {
                    message.delivery_state = Some(DeliveryState::DeliveredToMesh);

                    return true;
                }

                false
            }),
            StateAction::MessageRoutingError {
                packet_id,
                error,
                datetime,
            } => self.state_tx.send_if_modified(|state| {
                let Some(message_id) = state.packets_id_map.get(&packet_id) else {
                    return false;
                };

                if let Some(message) = state.messages.get_mut(message_id) {
                    message.delivery_state = Some(DeliveryState::RoutingError(error));

                    return true;
                }

                if let Some(traceroute) = state.traceroutes.get_mut(&packet_id) {
                    traceroute.routing_error = Some(error);
                    traceroute.duration = datetime.duration_since(traceroute.datetime);

                    if !matches!(error, routing::Error::None) {
                        traceroute.state = TracerouteState::RoutingError;

                        state.active_traceroutes.remove(&packet_id);
                        state.traceroute_indicator = TracerouteIndicatorState::Error;
                        state.traceroute_indicator_t = Instant::now();
                    }

                    return true;
                }

                false
            }),
            StateAction::PreviousMessagesLoadPending(_) => self.state_tx.send_if_modified(|state| {
                if state.messages_is_loading {
                    return false;
                }

                state.messages_is_loading = true;
                true
            }),
            StateAction::PreviousMessagesLoadFailed => {
                self.state_tx.send_modify(|state| {
                    state.messages_is_loading = false;
                });

                true
            }
            StateAction::PreviousMessagesLoadFinished { chat, messages } => {
                self.state_tx.send_modify(|state| {
                    let Some(chat_state) = state.chats.get_mut(&chat) else {
                        return;
                    };

                    let mut new_ids: OrderSet<Uuid> =
                        messages.iter().filter_map(|m| (!m.is_emoji).then_some(m.id)).collect();

                    new_ids.extend(chat_state.ids.clone());

                    chat_state.ids = new_ids;

                    for message in messages {
                        if message.is_emoji
                            && let Some(reply_message) = state.messages.get_mut(&message.reply_id)
                        {
                            reply_message.reactions.push(message.id);
                        }

                        state.packets_id_map.insert(message.packet_id, message.id);
                        state.messages.insert(message.id, message);
                    }

                    state.messages_is_loading = false;
                });

                true
            }
            StateAction::Toast(toast) => {
                tracing::info!("TOAST kind=\"{:?}\" text=\"{}\"", toast.kind, toast.text);

                self.state_tx.send_modify(|state| {
                    state.toast_queue.push_back(toast);
                });

                true
            }
            StateAction::SettingsFormLoadingStart { id } => {
                self.state_tx.send_modify(|state| {
                    state.settings_form_original_data = None;
                    state.settings_form_data = None;
                    state.settings_form_is_changed = false;
                    state.settings_form_state = SettingsFormState::Loading { id };
                    state.theme_preview = None;
                });

                true
            }
            StateAction::SettingsFormLoadingFail { id, error } => {
                self.state_tx.send_modify(|state| {
                    state.settings_form_original_data = None;
                    state.settings_form_data = None;
                    state.settings_form_is_changed = false;
                    state.settings_form_state = SettingsFormState::LoadingFailed { id, error };
                    state.theme_preview = None;
                });

                true
            }
            StateAction::SettingsFormLoadingDone { id, data } => {
                self.state_tx.send_modify(|state| {
                    let form_items: SettingsFormItems = (&id, &data).into();

                    state.settings_form_original_data = Some(data.clone());
                    state.settings_form_data = Some(data);
                    state.settings_form_is_changed = false;
                    state.settings_form_state = SettingsFormState::Loaded { id, form_items };
                });

                true
            }
            StateAction::SettingsFormSavingStart { id } => {
                self.state_tx.send_modify(|state| {
                    state.settings_form_state = SettingsFormState::Saving { id };
                });

                true
            }
            StateAction::SettingsFormSavingFailed { id } => {
                self.state_tx.send_modify(|state| {
                    if let Some(data) = state.settings_form_data.as_ref() {
                        let form_items: SettingsFormItems = (&id, data).into();

                        state.settings_form_state = SettingsFormState::Loaded { id, form_items };
                    } else {
                        state.settings_form_state = SettingsFormState::Loaded {
                            id,
                            form_items: Default::default(),
                        };
                    }
                });

                true
            }
            StateAction::SettingsFormClose => {
                self.state_tx.send_modify(|state| {
                    state.settings_form_original_data = None;
                    state.settings_form_data = None;
                    state.settings_form_is_changed = false;
                    state.settings_form_state = SettingsFormState::Inactive;
                    state.theme_preview = None;
                });

                true
            }
            StateAction::SettingsFormReset => {
                self.state_tx.send_modify(|state| {
                    state.settings_form_data = state.settings_form_original_data.clone();
                    state.settings_form_is_changed = false;
                    state.theme_preview = None;
                });

                true
            }
            StateAction::SettingsFormValueSet { key, value } => self.state_tx.send_if_modified(|state| {
                let Some(data) = state.settings_form_data.as_mut() else {
                    return false;
                };

                match key {
                    FormItemKey::Simple(k) => {
                        data.insert(k.to_owned(), value);
                    }
                    FormItemKey::Custom { setter, .. } => {
                        setter(data, value);
                    }
                    FormItemKey::None => {}
                }

                if let SettingsFormState::Loaded { id, .. } = &state.settings_form_state {
                    state.settings_form_state = SettingsFormState::Loaded {
                        id: *id,
                        form_items: (id, &*data).into(),
                    };
                }

                state.settings_form_is_changed = state.settings_form_data != state.settings_form_original_data;
                state.theme_preview = None;

                true
            }),
            StateAction::ThemePreviewSet(theme) => {
                self.state_tx.send_if_modified(|state| {
                    if state.theme_preview == theme {
                        return false;
                    }

                    state.theme_preview = theme;

                    true
                });

                true
            }
            StateAction::AppUiConfigSet(config) => {
                self.state_tx.send_modify(|state| {
                    state.app_ui_config = config;
                    state.theme_preview = None;
                });

                true
            }
            StateAction::AppGeneralConfigSet(config) => {
                self.state_tx.send_modify(|state| {
                    state.app_general_config = config;
                });

                true
            }
            StateAction::DashboardLayoutSet(layout) => {
                self.state_tx.send_modify(|state| {
                    state.dashboard_layout = layout;
                });

                true
            }
            StateAction::UpdateAvailableVersionSet(version) => {
                self.state_tx.send_modify(|state| {
                    state.update_available_version = version;
                });

                true
            }
            StateAction::UpdateCheckTimestampSet(timestamp) => {
                self.state_tx.send_modify(|state| {
                    state.update_check_timestamp = Some(timestamp);
                });

                true
            }
            StateAction::TracerouteStart {
                message_id,
                node_key,
                datetime,
            } => {
                self.state_tx.send_modify(|state| {
                    state.traceroutes.insert(
                        message_id,
                        Traceroute {
                            message_id,
                            node_key,
                            datetime,
                            ..Default::default()
                        },
                    );

                    add_node_traceroute(node_key, message_id, state);

                    state.active_traceroutes.insert(message_id);

                    update_nodes_view(state);
                });

                true
            }
            StateAction::TracerouteTimeout { message_id } => {
                self.state_tx.send_modify(|state| {
                    state.traceroutes.entry(message_id).and_modify(|t| {
                        t.state = TracerouteState::TimedOut;
                        t.duration = Timestamp::now().duration_since(t.datetime);
                    });

                    state.active_traceroutes.remove(&message_id);
                    state.traceroute_indicator = TracerouteIndicatorState::Error;
                    state.traceroute_indicator_t = Instant::now();

                    update_nodes_view(state);
                });

                true
            }
            StateAction::TracerouteFinish {
                message_id,
                datetime,
                route_towards,
                route_back,
            } => {
                let mut is_changed = false;

                self.state_tx.send_modify(|state| {
                    get_traceroute_unknown_nodes(&route_towards, &state.nodes)
                        .into_iter()
                        .chain(get_traceroute_unknown_nodes(&route_back, &state.nodes))
                        .for_each(|node| {
                            is_changed |= node_init(node, state);
                        });

                    state.traceroutes.entry(message_id).and_modify(|t| {
                        t.duration = datetime.duration_since(t.datetime);
                        t.route_towards = route_towards;
                        t.route_back = route_back;
                        t.state = TracerouteState::Finished;

                        is_changed = true;
                    });

                    if state.active_traceroutes.remove(&message_id) {
                        is_changed = true;
                    }

                    if is_changed {
                        state.traceroute_indicator = TracerouteIndicatorState::Success;
                        state.traceroute_indicator_t = Instant::now();

                        update_nodes_view(state);
                    }
                });

                is_changed
            }
            StateAction::TracerouteRemove { message_id } => {
                self.state_tx.send_modify(|state| {
                    if let Some(traceroute) = state.traceroutes.remove(&message_id) {
                        state
                            .nodes_traceroutes
                            .entry(traceroute.node_key)
                            .and_modify(|nt| nt.retain(|id| *id != message_id));
                    }

                    state.active_traceroutes.remove(&message_id);
                    state.traceroute_indicator = TracerouteIndicatorState::Off;

                    update_nodes_view(state);
                });

                true
            }
        };

        if is_changed && let Some(rebroadcast_action) = rebroadcast_action {
            let _ = self.stored_action_tx.send(rebroadcast_action);
        }

        Ok(())
    }

    fn handle_tick(&mut self) -> anyhow::Result<()> {
        self.state_tx.send_if_modified(|state| {
            let mut is_changed = false;

            if state.rx_indicator && state.rx_indicator_t.elapsed().as_millis() > RX_INDICATOR_TIMEOUT_MILLIS {
                state.rx_indicator = false;

                is_changed = true;
            }

            if state.db_indicator && state.db_indicator_t.elapsed().as_millis() > DB_INDICATOR_TIMEOUT_MILLIS {
                state.db_indicator = false;

                is_changed = true;
            }

            if !state.active_traceroutes.is_empty()
                && state.traceroute_indicator == TracerouteIndicatorState::Off
                && state.traceroute_indicator_t.elapsed().as_millis() > TracerouteIndicatorState::Running as u128
            {
                state.traceroute_indicator = TracerouteIndicatorState::Running;
                state.traceroute_indicator_t = Instant::now();

                is_changed = true;
            }

            if state.traceroute_indicator != TracerouteIndicatorState::Off
                && state.traceroute_indicator_t.elapsed().as_millis() > state.traceroute_indicator as u128
            {
                state.traceroute_indicator = TracerouteIndicatorState::Off;
                state.traceroute_indicator_t = Instant::now();

                is_changed = true;
            }

            if state.splash_logo && state.splash_logo_t.elapsed().as_millis() > SPLASH_LOGO_TIMEOUT_MILLIS {
                state.splash_logo = false;

                is_changed = true;
            }

            if let Some(toast) = &state.toast {
                // skip toast quickly if there is another in queue
                let timeout = toast.kind.timeout().min(if state.toast_queue.is_empty() {
                    u128::MAX
                } else {
                    TOAST_QUICK_TIMEOUT_MILLIS
                });

                if state.toast_t.elapsed().as_millis() > timeout {
                    state.toast = None;

                    is_changed = true;
                }
            }

            if state.toast.is_none() && !state.toast_queue.is_empty() {
                state.toast = state.toast_queue.pop_front();
                state.toast_t = Instant::now();

                is_changed = true;
            }

            is_changed
        });

        Ok(())
    }
}

fn node_init(node: Node, state: &mut State) -> bool {
    match state.nodes.entry(node.key) {
        Entry::Vacant(entry) => {
            entry.insert(node);

            update_nodes_view(state);
            update_terminal_title(state);

            true
        }
        Entry::Occupied(mut entry) => {
            if node.user.is_some() && node.last_heard > entry.get().last_heard {
                entry.insert(node);

                update_nodes_view(state);
                update_terminal_title(state);

                return true;
            }

            false
        }
    }
}

fn set_last_telemetry(node_telemetry: NodeTelemetry, state: &mut State) {
    let telemetry = state.nodes_last_telemetry.entry(node_telemetry.node_key).or_default();

    match node_telemetry.variant {
        telemetry::Variant::DeviceMetrics(metrics) => {
            if telemetry
                .device_metrics
                .as_ref()
                .is_none_or(|m| node_telemetry.datetime > m.datetime)
            {
                telemetry.device_metrics = Some(NodeTelemetryTyped {
                    data: metrics,
                    datetime: node_telemetry.datetime,
                });
            }
        }
        telemetry::Variant::EnvironmentMetrics(metrics) => {
            if telemetry
                .environment_metrics
                .as_ref()
                .is_none_or(|m| node_telemetry.datetime > m.datetime)
            {
                telemetry.environment_metrics = Some(NodeTelemetryTyped {
                    data: metrics,
                    datetime: node_telemetry.datetime,
                });
            }
        }
        telemetry::Variant::AirQualityMetrics(metrics) => {
            if telemetry
                .air_quality_metrics
                .as_ref()
                .is_none_or(|m| node_telemetry.datetime > m.datetime)
            {
                telemetry.air_quality_metrics = Some(NodeTelemetryTyped {
                    data: metrics,
                    datetime: node_telemetry.datetime,
                });
            }
        }
        telemetry::Variant::PowerMetrics(metrics) => {
            if telemetry
                .power_metrics
                .as_ref()
                .is_none_or(|m| node_telemetry.datetime > m.datetime)
            {
                telemetry.power_metrics = Some(NodeTelemetryTyped {
                    data: metrics,
                    datetime: node_telemetry.datetime,
                });
            }
        }
        telemetry::Variant::LocalStats(metrics) => {
            if telemetry
                .local_stats
                .as_ref()
                .is_none_or(|m| node_telemetry.datetime > m.datetime)
            {
                telemetry.local_stats = Some(NodeTelemetryTyped {
                    data: metrics,
                    datetime: node_telemetry.datetime,
                });
            }
        }
        telemetry::Variant::HealthMetrics(metrics) => {
            if telemetry
                .health_metrics
                .as_ref()
                .is_none_or(|m| node_telemetry.datetime > m.datetime)
            {
                telemetry.health_metrics = Some(NodeTelemetryTyped {
                    data: metrics,
                    datetime: node_telemetry.datetime,
                });
            }
        }
        telemetry::Variant::HostMetrics(metrics) => {
            if telemetry
                .host_metrics
                .as_ref()
                .is_none_or(|m| node_telemetry.datetime > m.datetime)
            {
                telemetry.host_metrics = Some(NodeTelemetryTyped {
                    data: metrics,
                    datetime: node_telemetry.datetime,
                });
            }
        }
        telemetry::Variant::TrafficManagementStats(metrics) => {
            if telemetry
                .traffic_management_stats
                .as_ref()
                .is_none_or(|m| node_telemetry.datetime > m.datetime)
            {
                telemetry.traffic_management_stats = Some(NodeTelemetryTyped {
                    data: metrics,
                    datetime: node_telemetry.datetime,
                });
            }
        }
        telemetry::Variant::SoilWaterMetrics(metrics) => {
            if telemetry
                .soil_water_metrics
                .as_ref()
                .is_none_or(|m| node_telemetry.datetime > m.datetime)
            {
                telemetry.soil_water_metrics = Some(NodeTelemetryTyped {
                    data: metrics,
                    datetime: node_telemetry.datetime,
                });
            }
        }
    };
}

fn get_traceroute_unknown_nodes(traceroute: &[TracerouteItem], nodes: &HashMap<u32, Node>) -> Vec<Node> {
    traceroute
        .iter()
        .filter_map(|item| match item {
            TracerouteItem::Node(node_key) => {
                if *node_key == 0 || *node_key == u32::MAX {
                    return None;
                }

                if nodes.contains_key(node_key) {
                    return None;
                }

                Some(Node::from(*node_key))
            }
            TracerouteItem::Snr(_) => None,
        })
        .collect()
}

fn add_message(message: Message, state: &mut State) {
    let Some(my_node_key) = state.my_node_key else {
        tracing::warn!(
            message_id = message.id.to_string(),
            "message skipped: my node key is unknown"
        );
        return;
    };

    if state.messages.contains_key(&message.id) {
        return;
    }

    if message.is_emoji {
        if let Some(reply_message) = state.messages.get_mut(&message.reply_id) {
            reply_message.reactions.push(message.id);
        }
    } else {
        let chat = Chat::from((&message, my_node_key));

        match state.chats.entry(chat) {
            Occupied(mut entry) => {
                entry.get_mut().ids.insert(message.id);
            }
            Vacant(entry) => {
                entry.insert_sorted(ChatState::new([message.id]));
            }
        };
    }

    state.packets_id_map.insert(message.packet_id, message.id);
    state.messages.insert(message.id, message);
}

fn add_node_traceroute(node_key: u32, message_id: u32, state: &mut State) {
    let node_traceroutes = state.nodes_traceroutes.entry(node_key).or_default();

    if !node_traceroutes.contains(&message_id) {
        node_traceroutes.push(message_id);
    }
}
