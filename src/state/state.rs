use crate::types::*;
use crate::ui::theme::Theme;
use jiff::Timestamp;
use meshtastic::protobufs::DeviceMetrics;
use nameof::name_of;
use ordermap::{OrderMap, OrderSet};
use semver::Version;
use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    time::{Duration, Instant},
};
use uuid::Uuid;

pub const MAX_LOG_RECORDS: usize = 1000;
pub const MAX_MESH_PACKETS_LOG_RECORDS: usize = 500;

#[derive(Debug, Clone)]
pub struct State {
    pub active_chat: Option<Chat>,
    pub active_device: Option<Device>,
    pub active_tab: Tab,
    pub active_traceroutes: HashSet<u32>,
    pub app_ui_config: AppUiConfig,
    pub app_general_config: AppGeneralConfig,
    pub channels: HashMap<u32, Channel>,
    pub chats: OrderMap<Chat, ChatState>,
    pub connection_attempt: u32,
    pub connection_state: ConnectionState,
    pub dashboard_layout: DashboardLayout,
    pub db_load_state: DbLoadState,
    pub db_load_transaction_nodes: Option<Vec<Node>>,
    pub db_load_transaction_nodes_last_telemetry: Option<Vec<NodeTelemetry>>,
    pub db_load_transaction_nodes_last_position: Option<HashMap<u32, NodePosition>>,
    pub db_load_transaction_chat_position: Option<HashMap<Chat, ChatPosition>>,
    pub db_load_transaction_messages: Option<Vec<Message>>,
    pub db_load_transaction_traceroutes: Option<Vec<Traceroute>>,
    pub db_load_transaction_my_node_device_metrics: Option<Vec<NodeTelemetryTyped<DeviceMetrics>>>,
    pub db_indicator_t: Instant,
    pub db_indicator: bool,
    pub device_canned_messages: Option<String>,
    pub device_config: DeviceConfig,
    pub device_discovering_state: DeviceDiscoveringState,
    pub device_metadata: Option<meshtastic::protobufs::DeviceMetadata>,
    pub device_fw_version: Option<Version>,
    pub device_module_config: DeviceModuleConfig,
    pub devices_discovered: BTreeSet<Device>,
    pub devices: BTreeSet<Device>,
    pub disable_update_check: bool,
    pub logs: VecDeque<LogRecord>,
    pub mesh_packets_log: VecDeque<MeshPacketLogRecord>,
    pub messages: HashMap<Uuid, Message>,
    pub messages_is_loading: bool,
    pub my_node_key: Option<u32>,
    pub my_node_device_metrics: VecDeque<NodeTelemetryTyped<DeviceMetrics>>,
    pub nodeinfo_telemetry: Vec<TelemetryItem>,
    pub nodeinfo_position: Vec<NodePosition>,
    pub nodeinfo_key: Option<u32>,
    pub nodes_filter: String,
    pub nodes_last_telemetry: HashMap<u32, NodeLastTelemetry>,
    pub nodes_last_position: HashMap<u32, NodePosition>,
    pub nodes_loader_current: u32,
    pub nodes_loader_total: u32,
    pub nodes_sort_by: NodesSortBy,
    pub nodes_traceroutes: HashMap<u32, Vec<u32>>,
    pub nodes_view: Vec<u32>,
    pub nodes: HashMap<u32, Node>,
    pub online_nodes: u32,
    pub packets_id_map: HashMap<u32, Uuid>,
    pub reconnection_backoff: Option<Duration>,
    pub rx_indicator_t: Instant,
    pub rx_indicator: bool,
    pub settings_menu: Vec<SettingsItem>,
    pub settings_form_data: Option<FormData>,
    pub settings_form_is_changed: bool,
    pub settings_form_original_data: Option<FormData>,
    pub settings_form_state: SettingsFormState,
    pub splash_logo_t: Instant,
    pub splash_logo: bool,
    pub terminal_title: Option<String>,
    pub theme_preview: Option<Theme>,
    pub toast_queue: VecDeque<Toast>,
    pub toast_t: Instant,
    pub toast: Option<Toast>,
    pub traceroute_indicator_t: Instant,
    pub traceroute_indicator: TracerouteIndicatorState,
    pub traceroutes: HashMap<u32, Traceroute>,
    pub update_available_version: Option<String>,
    pub update_check_timestamp: Option<Timestamp>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            active_chat: None,
            active_device: None,
            active_tab: Tab::default(),
            active_traceroutes: HashSet::with_capacity(10),
            app_ui_config: AppUiConfig::default(),
            app_general_config: AppGeneralConfig::default(),
            channels: State::default_channels(),
            chats: OrderMap::with_capacity(8),
            connection_attempt: 0,
            connection_state: ConnectionState::default(),
            dashboard_layout: DashboardLayout::default(),
            db_load_state: DbLoadState::default(),
            db_load_transaction_nodes: None,
            db_load_transaction_nodes_last_telemetry: None,
            db_load_transaction_nodes_last_position: None,
            db_load_transaction_chat_position: None,
            db_load_transaction_messages: None,
            db_load_transaction_traceroutes: None,
            db_load_transaction_my_node_device_metrics: None,
            db_indicator: false,
            db_indicator_t: Instant::now(),
            device_discovering_state: DeviceDiscoveringState::default(),
            device_config: DeviceConfig::default(),
            device_metadata: None,
            device_fw_version: None,
            device_module_config: DeviceModuleConfig::default(),
            device_canned_messages: None,
            devices_discovered: BTreeSet::default(),
            devices: BTreeSet::default(),
            disable_update_check: false,
            logs: VecDeque::with_capacity(MAX_LOG_RECORDS),
            mesh_packets_log: VecDeque::with_capacity(MAX_MESH_PACKETS_LOG_RECORDS),
            messages: HashMap::with_capacity(1000),
            messages_is_loading: false,
            my_node_key: None,
            my_node_device_metrics: VecDeque::default(),
            nodeinfo_key: None,
            nodeinfo_telemetry: Vec::default(),
            nodeinfo_position: Vec::default(),
            nodes_traceroutes: HashMap::with_capacity(200),
            nodes_last_telemetry: HashMap::with_capacity(200),
            nodes_last_position: HashMap::with_capacity(200),
            nodes_sort_by: NodesSortBy::default(),
            nodes_filter: String::default(),
            nodes_view: Vec::with_capacity(1000),
            nodes: HashMap::with_capacity(1000),
            nodes_loader_current: 0,
            nodes_loader_total: 0,
            online_nodes: 0,
            packets_id_map: HashMap::with_capacity(1000),
            reconnection_backoff: None,
            rx_indicator_t: Instant::now(),
            rx_indicator: false,
            settings_menu: Vec::default(),
            settings_form_state: SettingsFormState::default(),
            settings_form_original_data: None,
            settings_form_data: None,
            settings_form_is_changed: false,
            splash_logo_t: Instant::now(),
            splash_logo: false,
            terminal_title: None,
            theme_preview: None,
            toast_queue: VecDeque::default(),
            toast_t: Instant::now(),
            toast: None,
            traceroutes: HashMap::with_capacity(400),
            traceroute_indicator: TracerouteIndicatorState::Off,
            traceroute_indicator_t: Instant::now(),
            update_available_version: None,
            update_check_timestamp: None,
        }
    }
}

impl State {
    // Resets everything tied to the current device connection; app-level state
    // (settings, active tab, logs, toasts, etc.) is intentionally preserved.
    pub fn reset_connection(&mut self) {
        let default_state = State::default();

        self.active_chat = default_state.active_chat;
        self.active_device = default_state.active_device;
        self.active_traceroutes = default_state.active_traceroutes;
        self.channels = default_state.channels;
        self.chats = default_state.chats;
        self.connection_attempt = default_state.connection_attempt;
        self.connection_state = default_state.connection_state;
        self.db_load_state = default_state.db_load_state;
        self.device_metadata = default_state.device_metadata;
        self.device_fw_version = default_state.device_fw_version;
        self.device_canned_messages = default_state.device_canned_messages;
        self.device_config = default_state.device_config;
        self.device_module_config = default_state.device_module_config;
        self.mesh_packets_log = default_state.mesh_packets_log;
        self.messages = default_state.messages;
        self.messages_is_loading = default_state.messages_is_loading;
        self.my_node_key = default_state.my_node_key;
        self.my_node_device_metrics = default_state.my_node_device_metrics;
        self.nodeinfo_key = default_state.nodeinfo_key;
        self.nodeinfo_telemetry = default_state.nodeinfo_telemetry;
        self.nodeinfo_position = default_state.nodeinfo_position;
        self.nodes_loader_current = default_state.nodes_loader_current;
        self.nodes_loader_total = default_state.nodes_loader_total;
        self.nodes_last_telemetry = default_state.nodes_last_telemetry;
        self.nodes_last_position = default_state.nodes_last_position;
        self.nodes_traceroutes = default_state.nodes_traceroutes;
        self.nodes_view = default_state.nodes_view;
        self.nodes = default_state.nodes;
        self.online_nodes = default_state.online_nodes;
        self.packets_id_map = default_state.packets_id_map;
        self.reconnection_backoff = default_state.reconnection_backoff;
        self.settings_menu = default_state.settings_menu;
        self.settings_form_data = default_state.settings_form_data;
        self.settings_form_is_changed = default_state.settings_form_is_changed;
        self.settings_form_original_data = default_state.settings_form_original_data;
        self.settings_form_state = default_state.settings_form_state;
        self.theme_preview = default_state.theme_preview;
        self.traceroutes = default_state.traceroutes;
    }

    pub fn theme(&self) -> Theme {
        if let Some(theme) = self.theme_preview {
            return theme;
        }

        if let SettingsFormState::Loaded { id: FormId::AppUi, .. } = &self.settings_form_state
            && let Some(FormValue::String(value)) = self
                .settings_form_data
                .as_ref()
                .and_then(|data| data.get(name_of!(theme in AppUiConfig)))
            && let Ok(theme) = value.parse::<Theme>()
        {
            return theme;
        }

        self.app_ui_config.theme
    }

    pub fn is_my_node(&self, node_key: u32) -> bool {
        self.my_node_key == Some(node_key)
    }

    pub fn get_my_node(&self) -> Option<&Node> {
        self.my_node_key.and_then(|key| self.nodes.get(&key))
    }

    pub fn default_channels() -> HashMap<u32, Channel> {
        (0..=7).map(|i| (i, Channel::disabled(i))).collect()
    }

    pub fn unread_messages_count_by_chat(&self, chat: Chat) -> usize {
        let Some(chat_state) = self.chats.get(&chat) else {
            return 0;
        };

        chat_state
            .ids
            .get_index_of(&chat_state.position.max_id)
            .and_then(|index| chat_state.ids.len().checked_sub(index + 1))
            .unwrap_or(0)
    }

    pub fn has_unread_messages(&self) -> bool {
        self.chats.keys().any(|ch| self.unread_messages_count_by_chat(*ch) > 0)
    }
}

#[derive(Debug, Clone, Default)]
pub struct ChatState {
    pub ids: OrderSet<Uuid>,
    pub position: ChatPosition,
}

impl ChatState {
    pub fn new<I>(ids: I) -> Self
    where
        I: IntoIterator<Item = Uuid>,
    {
        Self {
            ids: OrderSet::from_iter(ids),
            position: ChatPosition::default(),
        }
    }

    pub fn select(&mut self, id: Uuid) -> bool {
        let mut changed = false;

        if self.position.selected_id != id && self.ids.contains(&id) {
            self.position.selected_id = id;
            changed = true;
        }

        if id > self.position.max_id {
            self.position.max_id = id;
            changed = true;
        }

        changed
    }

    pub fn select_last(&mut self) -> bool {
        if let Some(last_id) = self.ids.last() {
            return self.select(*last_id);
        }

        false
    }

    pub fn clear(&mut self) {
        self.ids = Default::default();
        self.position = ChatPosition::default();
    }
}
