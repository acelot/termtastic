use crate::meshtastic::types::MeshPacket;
use crate::service::{FORMS, ONLINE_NODE_THRESHOLD_SECS};
use crate::state::State;
use crate::ui::theme::Theme;
use anyhow::anyhow;
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use btleplug::api::BDAddr;
use emojis::Emoji;
use hostaddr::HostAddr;
use itertools::Itertools;
use jiff::{SignedDuration, Timestamp};
use meshtastic::protobufs;
use meshtastic::protobufs::{Position, channel, config, mesh_packet::TransportMechanism, module_config, routing};
use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::hash::Hash;
use std::ops::{Deref, DerefMut};
use std::sync::LazyLock;
use std::{
    collections::{BTreeSet, HashMap},
    fmt::Debug,
    str::FromStr,
    time::Instant,
};
use strum::{AsRefStr, Display, EnumCount, EnumIter, EnumString, FromRepr};
use tracing::Level;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, Hash, Default)]
#[serde(default)]
pub struct AppConfig {
    pub active_tab: Tab,
    pub active_device: Option<Device>,
    pub devices: BTreeSet<Device>,
    pub nodes_sort_by: NodesSortBy,
    pub nodes_filter: String,
    pub dashboard_layout: DashboardLayout,
    pub ui_config: AppUiConfig,
    pub general_config: AppGeneralConfig,
}

impl From<&State> for AppConfig {
    fn from(value: &State) -> Self {
        Self {
            active_tab: value.active_tab,
            active_device: value.active_device.clone(),
            devices: value.devices.clone(),
            nodes_sort_by: value.nodes_sort_by,
            nodes_filter: value.nodes_filter.clone(),
            dashboard_layout: value.dashboard_layout.clone(),
            ui_config: value.app_ui_config.clone(),
            general_config: value.app_general_config.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Hash, Default)]
#[serde(default)]
pub struct AppUiConfig {
    pub theme: Theme,
    pub is_top_padding_hidden: bool,
    pub is_bottom_padding_hidden: bool,
    pub is_left_padding_reduced: bool,
    pub is_right_padding_reduced: bool,
    pub chat_compact_mode: bool,
    pub nodes_compact_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Hash, Default)]
#[serde(default)]
pub struct AppGeneralConfig {
    pub disable_update_check: bool,
}

#[derive(Debug, Clone)]
pub enum UiAction {
    ChatPurge(Chat),
    ChatSelect(Chat),
    ChatQuit,
    ChatTopReached,
    ChatLoadPreviousMessages,
    ChatSelectMessage(Chat, Uuid),
    ChatSubmitMessage {
        text: String,
        reply_id: Option<Uuid>,
    },
    ChatSubmitReaction {
        emoji: &'static Emoji,
        reply_id: Option<Uuid>,
    },
    ClipboardCopy(String),
    DashboardLayoutSave(DashboardLayout),
    DeviceNodeDbReset {
        preserve_favorites: bool,
    },
    DeviceReboot,
    DeviceRediscover,
    DeviceRemove(Device),
    DeviceSelect(Device),
    DeviceSetTime,
    DeviceShutdown,
    DeviceSubmit(Device),
    DirectChat {
        node_key: u32,
    },
    Disconnect,
    Initialize,
    NodeDelete {
        node_key: u32,
    },
    NodeToggleFavorite {
        node_key: u32,
    },
    NodeToggleIgnored {
        node_key: u32,
    },
    NodeToggleMuted {
        node_key: u32,
    },
    NodeInfoBroadcast,
    NodeInfoPopupClose,
    NodeInfoPopupOpen {
        node_key: u32,
    },
    NodesFilterChange {
        query: String,
    },
    NodesSortByNext,
    NodesSortByPrev,
    RequestNodeInfo {
        node_key: u32,
    },
    RequestPosition {
        node_key: u32,
    },
    RequestTelemetry {
        node_key: u32,
    },
    SettingsFormCancel,
    SettingsSubmitFormItem(&'static FormItem, FormValue),
    SettingsPreviewTheme(Option<Theme>),
    SettingsResetForm,
    SettingsSaveForm(FormId),
    SettingsCancelFormSaving(FormId),
    SettingsSelectForm(FormId),
    TabSwitchToNext,
    TabSwitchToPrevious,
    Traceroute {
        node_key: u32,
    },
    TryingToQuit,
    Quit,
    Consumed,
    Unhandled,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Device {
    Ble {
        name: Option<String>,
        address: BDAddr,
        id: Option<String>,
    },
    Tcp {
        name: Option<String>,
        address: HostAddr<String>,
    },
    Serial {
        name: Option<String>,
        address: String,
    },
}

impl Device {
    pub fn name(&self) -> Option<&str> {
        match self {
            Device::Ble { name, .. } => name.as_deref(),
            Device::Tcp { name, .. } => name.as_deref(),
            Device::Serial { name, .. } => name.as_deref(),
        }
    }

    pub fn with_name<S: Into<String>>(&self, name: S) -> Self {
        match self {
            Device::Ble { address, id, .. } => Device::Ble {
                name: Some(name.into()),
                address: *address,
                id: id.clone(),
            },
            Device::Tcp { address, .. } => Device::Tcp {
                name: Some(name.into()),
                address: address.clone(),
            },
            Device::Serial { address, .. } => Device::Serial {
                name: Some(name.into()),
                address: address.clone(),
            },
        }
    }

    pub fn without_name(&self) -> Self {
        match self {
            Device::Ble { address, id, .. } => Device::Ble {
                name: None,
                address: *address,
                id: id.clone(),
            },
            Device::Tcp { address, .. } => Device::Tcp {
                name: None,
                address: address.clone(),
            },
            Device::Serial { address, .. } => Device::Serial {
                name: None,
                address: address.clone(),
            },
        }
    }
}

impl PartialOrd for Device {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Device {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Device::Tcp { .. }, Device::Ble { .. }) => std::cmp::Ordering::Less,
            (Device::Tcp { .. }, Device::Serial { .. }) => std::cmp::Ordering::Less,
            (
                Device::Tcp { address, .. },
                Device::Tcp {
                    address: other_address, ..
                },
            ) => address.cmp(other_address),

            (Device::Ble { .. }, Device::Tcp { .. }) => std::cmp::Ordering::Greater,
            (Device::Ble { .. }, Device::Serial { .. }) => std::cmp::Ordering::Less,
            (
                Device::Ble { address, id, .. },
                Device::Ble {
                    address: other_address,
                    id: other_id,
                    ..
                },
            ) => address.cmp(other_address).then(id.cmp(other_id)),

            (Device::Serial { .. }, Device::Tcp { .. }) => std::cmp::Ordering::Greater,
            (Device::Serial { .. }, Device::Ble { .. }) => std::cmp::Ordering::Greater,
            (
                Device::Serial { address, .. },
                Device::Serial {
                    address: other_address, ..
                },
            ) => address.cmp(other_address),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum DeviceDiscoveringState {
    #[default]
    NotStarted,
    Scanning,
    Finished,
}

impl DeviceDiscoveringState {
    pub fn is_scanning(&self) -> bool {
        self == &DeviceDiscoveringState::Scanning
    }
}

#[derive(Debug, Clone, Default)]
pub enum DbLoadState {
    #[default]
    NotLoaded,
    Failed,
    Loaded,
}

#[derive(Debug, Clone, Default)]
pub enum ConnectionState {
    #[default]
    NotConnected,
    ProblemDetected {
        since: Instant,
        error: String,
    },
    Connecting,
    LoadingDbData,
    LoadingNodeConfig,
    Connected,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogRecord {
    pub id: u64,
    pub datetime: Timestamp,
    pub level: Level,
    pub source: String,
    pub message: String,
}

impl From<LogRecord> for String {
    fn from(val: LogRecord) -> Self {
        format!("{} {} {}: {}", val.datetime, val.level, val.source, val.message)
    }
}

#[derive(Debug, Clone)]
pub struct MeshPacketLogRecord {
    pub id: u64,
    pub mesh_packet: MeshPacket,
}

impl MeshPacketLogRecord {
    pub fn new(mesh_packet: MeshPacket) -> Self {
        Self { id: 0, mesh_packet }
    }
}

impl From<MeshPacketLogRecord> for String {
    fn from(value: MeshPacketLogRecord) -> Self {
        serde_json::to_string_pretty(&value.mesh_packet)
            .unwrap_or_else(|e| format!("Serialize to JSON failed: {:?}", e))
    }
}

#[derive(
    Debug, Default, Clone, Copy, PartialEq, Display, FromRepr, EnumIter, EnumCount, Serialize, Deserialize, Hash,
)]
#[strum(serialize_all = "snake_case")]
pub enum Tab {
    #[default]
    Chat,
    Nodes,
    Dashboard,
    Settings,
    Connection,
    Packets,
    Logs,
}

impl Tab {
    pub fn prev(self) -> Self {
        let current_index: usize = self as usize;
        let (previous_index, overflowed) = current_index.overflowing_sub(1);

        Self::from_repr(if overflowed { Tab::COUNT - 1 } else { previous_index }).unwrap_or(self)
    }

    pub fn next(self) -> Self {
        let current_index = self as usize;
        let next_index = current_index.saturating_add(1);

        Self::from_repr(if next_index > Tab::COUNT - 1 { 0 } else { next_index }).unwrap_or(self)
    }
}

#[derive(Debug, Clone)]
pub struct Hotkey {
    pub key: String,
    pub alt: Option<String>,
    pub label: String,
}

impl Hotkey {
    pub fn new<S: Into<String>>(key: S, label: S) -> Self {
        Self {
            key: key.into(),
            alt: None,
            label: label.into().replace(" ", "\u{A0}"),
        }
    }

    pub fn alt<S: Into<String>>(mut self, alt: S) -> Self {
        self.alt = Some(alt.into());
        self
    }
}

#[derive(Debug, Clone)]
#[repr(u128)]
pub enum ToastKind {
    Success,
    Normal,
    Warning,
    Error,
}

impl ToastKind {
    pub fn timeout(&self) -> u128 {
        match self {
            Self::Success => 2500,
            Self::Normal => 2500,
            Self::Warning => 3000,
            Self::Error => 4000,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub kind: ToastKind,
    pub text: String,
}

impl Toast {
    pub fn success<S: Into<String>>(text: S) -> Self {
        Self {
            kind: ToastKind::Success,
            text: text.into(),
        }
    }

    pub fn normal<S: Into<String>>(text: S) -> Self {
        Self {
            kind: ToastKind::Normal,
            text: text.into(),
        }
    }

    pub fn warning<S: Into<String>>(text: S) -> Self {
        Self {
            kind: ToastKind::Warning,
            text: text.into(),
        }
    }

    pub fn error<S: Into<String>>(text: S) -> Self {
        Self {
            kind: ToastKind::Error,
            text: text.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Display, FromRepr, EnumIter, EnumCount, Serialize, Deserialize, Hash, Default)]
pub enum NodesSortBy {
    #[default]
    #[strum(to_string = "hops / snr")]
    Hops,
    #[strum(to_string = "short name")]
    ShortName,
    #[strum(to_string = "long name")]
    LongName,
    #[strum(to_string = "last heard")]
    LastHeard,
    #[strum(to_string = "role / hops / snr")]
    Role,
    #[strum(to_string = "hardware / short name")]
    HwModel,
}

impl NodesSortBy {
    pub fn prev(self) -> Self {
        let current_index: usize = self as usize;
        let (previous_index, overflowed) = current_index.overflowing_sub(1);

        Self::from_repr(if overflowed {
            NodesSortBy::COUNT - 1
        } else {
            previous_index
        })
        .unwrap_or(self)
    }

    pub fn next(self) -> Self {
        let current_index = self as usize;
        let next_index = current_index.saturating_add(1);

        Self::from_repr(if next_index > NodesSortBy::COUNT - 1 {
            0
        } else {
            next_index
        })
        .unwrap_or(self)
    }
}

pub trait HopsSnrRssiAware {
    fn is_mqtt(&self) -> bool;
    fn hops(&self) -> Option<u32>;
    fn snr(&self) -> f32;
    fn rssi(&self) -> Option<i32>;
}

#[derive(Debug, Clone, Hash, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeUser {
    pub id: String,
    pub short_name: String,
    pub long_name: String,
    pub role: i32,
    pub hw_model: i32,
    pub public_key: Vec<u8>,
    pub is_licensed: bool,
    pub is_unmessagable: Option<bool>,
}

impl From<&meshtastic::protobufs::User> for NodeUser {
    fn from(value: &meshtastic::protobufs::User) -> Self {
        Self {
            id: value.id.clone(),
            short_name: value.short_name.sanitized(),
            long_name: value.long_name.sanitized(),
            role: value.role,
            hw_model: value.hw_model,
            public_key: value.public_key.clone(),
            is_licensed: value.is_licensed,
            is_unmessagable: value.is_unmessagable,
        }
    }
}

impl From<&NodeUser> for meshtastic::protobufs::User {
    fn from(value: &NodeUser) -> Self {
        Self {
            id: value.id.clone(),
            short_name: value.short_name.clone(),
            long_name: value.long_name.clone(),
            role: value.role,
            hw_model: value.hw_model,
            public_key: value.public_key.clone(),
            is_licensed: value.is_licensed,
            is_unmessagable: value.is_unmessagable,
            #[allow(deprecated)]
            macaddr: Vec::new(),
        }
    }
}

impl From<NodeUser> for meshtastic::protobufs::User {
    fn from(val: NodeUser) -> Self {
        meshtastic::protobufs::User {
            id: val.id,
            long_name: val.long_name,
            short_name: val.short_name,
            #[allow(deprecated)]
            macaddr: Vec::new(),
            hw_model: val.hw_model,
            is_licensed: val.is_licensed,
            role: val.role,
            public_key: val.public_key,
            is_unmessagable: val.is_unmessagable,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Node {
    pub key: u32,
    pub user: Option<NodeUser>,
    pub hops: Option<u32>,
    pub last_heard: Option<Timestamp>,
    pub snr: f32,
    pub rssi: Option<i32>,
    pub is_favorite: bool,
    pub is_ignored: bool,
    pub is_muted: bool,
    pub fulltext: String,
}

pub static UNKNOWN_NODE: LazyLock<Node> = LazyLock::new(|| Node {
    key: 0,
    user: None,
    hops: None,
    last_heard: None,
    snr: 0.0,
    rssi: None,
    is_favorite: false,
    is_ignored: false,
    is_muted: false,
    fulltext: Default::default(),
});

impl Node {
    pub fn id(&self) -> String {
        format!("!{:x}", self.key)
    }

    pub fn short_name(&self) -> String {
        let id = self.id();

        self.user
            .as_ref()
            .map(|u| u.short_name.clone())
            .unwrap_or_else(|| id[id.len().saturating_sub(4)..].to_string())
    }

    pub fn long_name(&self) -> String {
        if self.key == 0 {
            return "UNKNOWN".to_owned();
        }

        self.user
            .as_ref()
            .map(|u| u.long_name.clone())
            .unwrap_or(format!("Meshtastic {}", self.short_name()))
    }

    pub fn hw_model(&self) -> String {
        self.user
            .as_ref()
            .and_then(|u| meshtastic::protobufs::HardwareModel::try_from(u.hw_model).ok())
            .map(|hw| hw.as_str_name().to_owned())
            .unwrap_or("UNKNOWN".to_owned())
    }

    pub fn role(&self) -> String {
        self.user
            .as_ref()
            .and_then(|u| config::device_config::Role::try_from(u.role).ok())
            .map(|r| r.as_str_name().to_owned())
            .unwrap_or("UNKNOWN".to_owned())
    }

    pub fn update_fulltext(&mut self) {
        let is_direct = self.hops.map(|h| h == 0).unwrap_or(false);

        self.fulltext = [
            self.user
                .as_ref()
                .map(|u| &u.short_name)
                .unwrap_or(&"?".to_owned())
                .to_lowercase(),
            self.user
                .as_ref()
                .map(|u| &u.long_name)
                .unwrap_or(&"unknown".to_owned())
                .to_lowercase(),
            self.role().to_lowercase(),
            self.hw_model().to_lowercase(),
            self.key.to_string(),
            self.id(),
            if is_direct {
                "$direct".to_owned()
            } else {
                "$remote".to_owned()
            },
            if let Some(hops) = self.hops {
                format!("$hops{}", hops)
            } else {
                "".to_owned()
            },
            if self.is_favorite {
                "$favorite".to_owned()
            } else {
                "".to_owned()
            },
            if self.is_ignored {
                "$ignored".to_owned()
            } else {
                "".to_owned()
            },
            if self.is_muted {
                "$muted".to_owned()
            } else {
                "".to_owned()
            },
            if self.user.is_some() {
                "$known".to_owned()
            } else {
                "$unknown".to_owned()
            },
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<String>>()
        .join(" ");
    }

    pub fn is_online(&self) -> bool {
        self.last_heard
            .map(|last_heard| Timestamp::now().duration_since(last_heard).as_secs() < ONLINE_NODE_THRESHOLD_SECS)
            .unwrap_or(false)
    }
}

impl HopsSnrRssiAware for Node {
    fn is_mqtt(&self) -> bool {
        false
    }

    fn hops(&self) -> Option<u32> {
        self.hops
    }

    fn snr(&self) -> f32 {
        self.snr
    }

    fn rssi(&self) -> Option<i32> {
        self.rssi
    }
}

impl From<&Message> for Node {
    fn from(message: &Message) -> Self {
        Self {
            key: message.from,
            user: None,
            hops: None,
            last_heard: None,
            snr: 0.0,
            rssi: None,
            is_favorite: false,
            is_ignored: false,
            is_muted: false,
            fulltext: Default::default(),
        }
    }
}

impl TryFrom<&meshtastic::protobufs::NodeInfo> for Node {
    type Error = anyhow::Error;

    fn try_from(value: &meshtastic::protobufs::NodeInfo) -> Result<Self, Self::Error> {
        let mut node = Self {
            key: value.num,
            user: value.user.as_ref().map(|u| u.into()),
            hops: value.hops_away,
            last_heard: timestamp_to_datetime(Some(value.last_heard)),
            snr: value.snr,
            rssi: None,
            is_favorite: value.is_favorite,
            is_ignored: value.is_ignored,
            is_muted: value.is_muted,
            fulltext: Default::default(),
        };

        node.update_fulltext();

        Ok(node)
    }
}

impl From<&meshtastic::protobufs::MeshPacket> for Node {
    fn from(packet: &meshtastic::protobufs::MeshPacket) -> Self {
        let mut node = Self {
            key: packet.from,
            user: None,
            hops: Some(packet.hop_start.saturating_sub(packet.hop_limit)),
            last_heard: timestamp_to_datetime(packet.rx_time),
            snr: packet.rx_snr,
            rssi: packet.rx_rssi,
            is_favorite: false,
            is_ignored: false,
            is_muted: false,
            fulltext: Default::default(),
        };

        node.update_fulltext();

        node
    }
}

impl From<u32> for Node {
    fn from(value: u32) -> Self {
        let mut node = UNKNOWN_NODE.clone();
        node.key = value;
        node.update_fulltext();

        node
    }
}

impl TryFrom<(&meshtastic::protobufs::MeshPacket, &meshtastic::protobufs::User)> for Node {
    type Error = anyhow::Error;

    fn try_from(
        (packet, user): (&meshtastic::protobufs::MeshPacket, &meshtastic::protobufs::User),
    ) -> Result<Self, Self::Error> {
        let mut node = Self {
            key: packet.from,
            user: Some(user.into()),
            hops: Some(packet.hop_start.saturating_sub(packet.hop_limit)),
            last_heard: timestamp_to_datetime(packet.rx_time),
            snr: packet.rx_snr,
            rssi: packet.rx_rssi,
            is_favorite: false,
            is_ignored: false,
            is_muted: false,
            fulltext: Default::default(),
        };

        node.update_fulltext();

        Ok(node)
    }
}

impl TryInto<meshtastic::protobufs::User> for &Node {
    type Error = anyhow::Error;

    fn try_into(self) -> Result<meshtastic::protobufs::User, Self::Error> {
        match &self.user {
            Some(user) => Ok(meshtastic::protobufs::User {
                id: self.id(),
                long_name: user.long_name.clone(),
                short_name: user.short_name.clone(),
                #[allow(deprecated)]
                macaddr: vec![],
                hw_model: user.hw_model,
                is_licensed: false,
                role: user.role,
                public_key: user.public_key.clone(),
                is_unmessagable: user.is_unmessagable,
            }),
            None => Err(anyhow!("no user information")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[repr(u32)]
pub enum ChannelRole {
    Disabled = 0,
    Primary = 1,
    Secondary = 2,
}

impl ChannelRole {
    pub fn is_disabled(&self) -> bool {
        self == &Self::Disabled
    }
}

impl From<channel::Role> for ChannelRole {
    fn from(value: channel::Role) -> Self {
        match value {
            channel::Role::Disabled => ChannelRole::Disabled,
            channel::Role::Primary => ChannelRole::Primary,
            channel::Role::Secondary => ChannelRole::Secondary,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Copy)]
pub enum Chat {
    Channel(u32),
    Direct(u32),
}

impl Chat {
    pub fn is_direct(&self) -> bool {
        matches!(self, Chat::Direct(_))
    }
}

impl PartialOrd for Chat {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Chat {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Chat::Channel(key), Chat::Channel(other_key)) => key.cmp(other_key),
            (Chat::Channel(_), Chat::Direct(_)) => std::cmp::Ordering::Less,
            (Chat::Direct(_), Chat::Channel(_)) => std::cmp::Ordering::Greater,
            (Chat::Direct(key), Chat::Direct(other_key)) => key.cmp(other_key),
        }
    }
}

impl From<(&Message, u32)> for Chat {
    fn from((message, my_node_key): (&Message, u32)) -> Self {
        if message.to == 0 || message.to == u32::MAX {
            Chat::Channel(message.channel)
        } else if my_node_key == message.to {
            Chat::Direct(message.from)
        } else {
            Chat::Direct(message.to)
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ChatPosition {
    pub selected_id: Uuid,
    pub max_id: Uuid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Channel {
    pub key: u32,
    pub id: u32,
    pub role: ChannelRole,
    pub name: String,
    pub psk: Vec<u8>,
    pub uplink_enabled: bool,
    pub downlink_enabled: bool,
    pub position_precision: u32,
    pub is_muted: bool,
    pub is_enabled: bool,
    pub use_aead: bool,
}

impl Channel {
    pub fn disabled(index: u32) -> Self {
        Self {
            key: index,
            id: 0,
            role: ChannelRole::Disabled,
            name: String::default(),
            psk: Vec::default(),
            uplink_enabled: false,
            downlink_enabled: false,
            position_precision: 0,
            is_muted: false,
            is_enabled: false,
            use_aead: false,
        }
    }
}

impl From<&meshtastic::protobufs::Channel> for Channel {
    fn from(value: &meshtastic::protobufs::Channel) -> Self {
        match &value.settings {
            Some(settings) => Self {
                key: value.index as u32,
                id: settings.id,
                role: value.role().into(),
                name: settings.name.to_string(),
                psk: settings.psk.clone(),
                uplink_enabled: settings.uplink_enabled,
                downlink_enabled: settings.downlink_enabled,
                position_precision: settings.module_settings.map(|ms| ms.position_precision).unwrap_or(0),
                is_muted: settings.module_settings.map(|ms| ms.is_muted).unwrap_or(false),
                is_enabled: value.role() != channel::Role::Disabled,
                use_aead: settings.use_aead,
            },
            None => Channel::disabled(value.index as u32),
        }
    }
}

impl From<&Channel> for meshtastic::protobufs::Channel {
    fn from(val: &Channel) -> Self {
        let settings = if val.is_enabled {
            Some(meshtastic::protobufs::ChannelSettings {
                name: val.name.clone(),
                psk: val.psk.clone(),
                #[allow(deprecated)]
                channel_num: val.key,
                id: val.key,
                uplink_enabled: val.uplink_enabled,
                downlink_enabled: val.downlink_enabled,
                module_settings: Some(meshtastic::protobufs::ModuleSettings {
                    position_precision: val.position_precision,
                    is_muted: val.is_muted,
                }),
                use_aead: val.use_aead,
            })
        } else {
            None
        };

        meshtastic::protobufs::Channel {
            index: val.key as i32,
            settings,
            role: match (val.key, val.is_enabled) {
                (0, true) => channel::Role::Primary as i32,
                (1..=u32::MAX, true) => channel::Role::Secondary as i32,
                (_, false) => channel::Role::Disabled as i32,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct Message {
    pub id: Uuid,
    pub reply_id: Uuid,
    pub packet_id: u32,
    pub reply_packet_id: u32,
    pub from: u32,
    pub to: u32,
    pub channel: u32,
    pub datetime: Timestamp,
    pub text: String,
    pub is_emoji: bool,
    pub reactions: Vec<Uuid>,
    pub hops: u32,
    pub snr: f32,
    pub rssi: Option<i32>,
    pub delivery_state: Option<DeliveryState>,
    pub transport_mechanism: TransportMechanism,
    pub via_mqtt: bool,
}

impl Message {
    pub fn text_oneline(&self) -> String {
        self.text.lines().join("⏎")
    }
}

impl HopsSnrRssiAware for Message {
    fn is_mqtt(&self) -> bool {
        self.via_mqtt || self.transport_mechanism == TransportMechanism::TransportMqtt
    }

    fn hops(&self) -> Option<u32> {
        Some(self.hops)
    }

    fn snr(&self) -> f32 {
        self.snr
    }

    fn rssi(&self) -> Option<i32> {
        self.rssi
    }
}

impl
    From<(
        &meshtastic::protobufs::MeshPacket,
        &meshtastic::protobufs::Data,
        &String,
    )> for Message
{
    fn from(
        (packet, data, text): (
            &meshtastic::protobufs::MeshPacket,
            &meshtastic::protobufs::Data,
            &String,
        ),
    ) -> Self {
        Self {
            id: Uuid::now_v7(),
            reply_id: Uuid::nil(),
            packet_id: packet.id,
            reply_packet_id: data.reply_id,
            from: packet.from,
            to: packet.to,
            channel: packet.channel,
            datetime: timestamp_to_datetime(packet.rx_time).unwrap_or_else(Timestamp::now),
            text: text.clone().sanitized(),
            is_emoji: data.emoji > 0,
            reactions: Vec::default(),
            hops: packet.hop_start.saturating_sub(packet.hop_limit),
            snr: packet.rx_snr,
            rssi: packet.rx_rssi,
            delivery_state: None,
            transport_mechanism: packet.transport_mechanism(),
            via_mqtt: packet.via_mqtt,
        }
    }
}

#[derive(Debug, Clone)]
pub enum DeliveryState {
    Sending,
    DeliveredToRecipient,
    DeliveredToRecipientProven,
    DeliveryProofFailed,
    DeliveredToMesh,
    RoutingError(routing::Error),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Traceroute {
    pub message_id: u32,
    pub node_key: u32,
    pub datetime: Timestamp,
    pub routing_error: Option<routing::Error>,
    pub duration: SignedDuration,
    pub route_towards: Vec<TracerouteItem>,
    pub route_back: Vec<TracerouteItem>,
    pub state: TracerouteState,
}

impl PartialOrd for Traceroute {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Traceroute {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.datetime.cmp(&other.datetime).reverse()
    }
}

impl Eq for Traceroute {}

impl HopsSnrRssiAware for Vec<TracerouteItem> {
    fn is_mqtt(&self) -> bool {
        false
    }

    fn hops(&self) -> Option<u32> {
        Some(self.iter().filter(|i| matches!(i, TracerouteItem::Node(_))).count() as u32)
    }

    fn snr(&self) -> f32 {
        if let Some(TracerouteItem::Snr(snr)) = self.first() {
            return *snr;
        }

        0.0
    }

    fn rssi(&self) -> Option<i32> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Default, FromRepr)]
#[repr(u32)]
pub enum TracerouteState {
    #[default]
    Started = 0,
    RoutingError = 1,
    TimedOut = 2,
    Finished = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TracerouteIndicatorState {
    #[default]
    Off = 0,
    Running = 1000,
    Success = 250,
    Error = 500,
}

#[derive(Debug, Clone, PartialEq, PartialOrd, Serialize, Deserialize)]
pub enum TracerouteItem {
    #[serde(rename = "s")]
    Snr(f32),
    #[serde(rename = "n")]
    Node(u32),
}

#[derive(Debug, Clone, Default)]
pub struct NodeLastTelemetry {
    pub device_metrics: Option<NodeTelemetryTyped<meshtastic::protobufs::DeviceMetrics>>,
    pub environment_metrics: Option<NodeTelemetryTyped<meshtastic::protobufs::EnvironmentMetrics>>,
    pub air_quality_metrics: Option<NodeTelemetryTyped<meshtastic::protobufs::AirQualityMetrics>>,
    pub power_metrics: Option<NodeTelemetryTyped<meshtastic::protobufs::PowerMetrics>>,
    pub local_stats: Option<NodeTelemetryTyped<meshtastic::protobufs::LocalStats>>,
    pub health_metrics: Option<NodeTelemetryTyped<meshtastic::protobufs::HealthMetrics>>,
    pub host_metrics: Option<NodeTelemetryTyped<meshtastic::protobufs::HostMetrics>>,
    pub traffic_management_stats: Option<NodeTelemetryTyped<meshtastic::protobufs::TrafficManagementStats>>,
    pub soil_water_metrics: Option<NodeTelemetryTyped<meshtastic::protobufs::SoilWaterMetrics>>,
}

#[derive(Debug, Clone)]
pub struct NodeTelemetryTyped<T: Sized> {
    pub datetime: Timestamp,
    pub data: T,
}

#[derive(Debug, Clone)]
pub struct NodeTelemetry {
    pub node_key: u32,
    pub datetime: Timestamp,
    pub variant: meshtastic::protobufs::telemetry::Variant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, EnumString, AsRefStr, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum TelemetryKind {
    DeviceMetrics,
    EnvironmentMetrics,
    AirQualityMetrics,
    PowerMetrics,
    LocalStats,
    HealthMetrics,
    HostMetrics,
    TrafficManagementStats,
    SoilWaterMetrics,
}

impl rusqlite::types::ToSql for TelemetryKind {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        Ok(rusqlite::types::ToSqlOutput::from(self.as_ref()))
    }
}

impl rusqlite::types::FromSql for TelemetryKind {
    fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        let s = value.as_str()?;

        Self::from_str(s).map_err(|_| {
            rusqlite::types::FromSqlError::Other(Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("Unknown variant: {}", s),
            )))
        })
    }
}

#[derive(Debug, Clone)]
pub enum TelemetryItem {
    Group {
        title: String,
        datetime: Timestamp,
        json: String,
    },
    Item {
        title: String,
        value: Option<String>,
        formatted_value: Option<String>,
    },
}

impl TelemetryItem {
    pub fn group(title: impl AsRef<str>, datetime: Timestamp, json: String) -> Self {
        Self::Group {
            title: title.as_ref().to_owned(),
            datetime,
            json,
        }
    }

    pub fn item(title: impl AsRef<str>, value: Option<impl ToString>, formatted_value: Option<impl ToString>) -> Self {
        Self::Item {
            title: title.as_ref().to_owned(),
            value: value.map(|v| v.to_string()),
            formatted_value: formatted_value.map(|v| v.to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct NodePosition {
    pub node_key: u32,
    pub datetime: Timestamp,
    pub position: Position,
}

impl NodePosition {
    pub fn coordinates(&self) -> (FixedPrecisionCoordinate, FixedPrecisionCoordinate) {
        (
            FixedPrecisionCoordinate::from_raw_value(self.position.latitude_i()),
            FixedPrecisionCoordinate::from_raw_value(self.position.longitude_i()),
        )
    }

    pub fn coordinates_as_str(&self) -> String {
        let (lat, lon) = self.coordinates();
        format!("{}, {}", lat, lon)
    }
}

#[derive(Debug, Display, Copy, Clone, PartialEq, Eq, Hash)]
pub enum FormId {
    RadioLora,
    RadioChannels,
    RadioSecurity,
    DeviceUser,
    DeviceDevice,
    DevicePosition,
    DevicePower,
    DeviceDisplay,
    DeviceBluetooth,
    DeviceNetwork,
    DeviceAdministration,
    ModuleMqtt,
    ModuleSerial,
    ModuleExternalNotification,
    ModuleStoreAndForward,
    ModuleRangeTest,
    ModuleTelemetry,
    ModuleCannedMessage,
    ModuleNeighborInfo,
    ModuleAmbientLighting,
    ModuleDetectionSensor,
    ModuleTrafficManagement,
    ModuleTak,
    ModuleMeshBeacon,
    AppGeneral,
    AppUi,
}

#[derive(Debug, Clone, Default)]
pub struct SettingsFormItems(Vec<&'static FormItem>);

impl PartialEq for SettingsFormItems {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::ops::Deref for SettingsFormItems {
    type Target = [&'static FormItem];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<(&FormId, &FormData)> for SettingsFormItems {
    fn from((id, data): (&FormId, &FormData)) -> Self {
        Self(FORMS[id].items.iter().filter(|item| item.is_visible(data)).collect())
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum SettingsFormState {
    #[default]
    Inactive,
    Loading {
        id: FormId,
    },
    LoadingFailed {
        id: FormId,
        error: String,
    },
    Loaded {
        id: FormId,
        form_items: SettingsFormItems,
    },
    Saving {
        id: FormId,
    },
}

#[derive(Debug, Clone)]
pub enum SettingsItem {
    Group { title: &'static str },
    Form { title: &'static str, id: FormId },
}

impl SettingsItem {
    pub fn group(title: &'static str) -> Self {
        Self::Group { title }
    }

    pub fn form(title: &'static str, id: FormId) -> Self {
        Self::Form { title, id }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FormDataContext {
    pub is_fw_version_gt_2_8: bool,
    pub excluded_modules: u32,
    pub has_wifi: bool,
    pub has_ethernet: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormData {
    data: HashMap<String, FormValue>,
    context: FormDataContext,
}

impl FormData {
    pub fn new() -> Self {
        Self {
            data: HashMap::default(),
            context: FormDataContext::default(),
        }
    }

    pub fn with_context(mut self, context: FormDataContext) -> Self {
        self.context = context;
        self
    }

    pub fn context(&self) -> &FormDataContext {
        &self.context
    }
}

impl Deref for FormData {
    type Target = HashMap<String, FormValue>;

    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl DerefMut for FormData {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.data
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FormValue {
    String(String),
    Int32(i32),
    UnsignedInt8(u8),
    UnsignedInt32(u32),
    UnsignedInt64(u64),
    Float32(f32),
    Bool(bool),
    Option(Option<Box<FormValue>>),
    Vec(Vec<FormValue>),
    Nested(FormData),
}

impl FormValue {
    pub fn as_string(&self) -> &String {
        let Self::String(v) = self else {
            panic!("expected String");
        };

        v
    }

    pub fn as_i32(&self) -> i32 {
        let Self::Int32(v) = self else {
            panic!("expected Int32");
        };

        *v
    }

    pub fn as_u8(&self) -> u8 {
        let Self::UnsignedInt8(v) = self else {
            panic!("expected UnsignedInt8");
        };

        *v
    }

    pub fn as_u32(&self) -> u32 {
        let Self::UnsignedInt32(v) = self else {
            panic!("expected UnsignedInt32");
        };

        *v
    }

    pub fn as_u64(&self) -> u64 {
        let Self::UnsignedInt64(v) = self else {
            panic!("expected UnsignedInt64");
        };

        *v
    }

    pub fn as_f32(&self) -> f32 {
        let Self::Float32(v) = self else {
            panic!("expected Float32");
        };

        *v
    }

    pub fn as_bool(&self) -> bool {
        let Self::Bool(v) = self else {
            panic!("expected Bool");
        };

        *v
    }

    pub fn as_option(&self) -> Option<&Self> {
        let Self::Option(v) = self else {
            panic!("expected Option");
        };

        v.as_deref()
    }

    pub fn as_option_mut(&mut self) -> Option<&mut Self> {
        let Self::Option(v) = self else {
            panic!("expected Option");
        };

        v.as_deref_mut()
    }

    pub fn as_vec(&self) -> &Vec<Self> {
        let Self::Vec(v) = self else {
            panic!("expected Vec");
        };

        v
    }

    pub fn as_nested(&self) -> &FormData {
        let Self::Nested(v) = self else {
            panic!("expected Nested");
        };

        v
    }

    pub fn as_nested_mut(&mut self) -> &mut FormData {
        let Self::Nested(v) = self else {
            panic!("expected Nested");
        };

        v
    }
}

impl std::fmt::Display for FormValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            Self::String(v) => write!(f, "{}", v),
            Self::Int32(v) => write!(f, "{}", v),
            Self::UnsignedInt8(v) => write!(f, "{}", v),
            Self::UnsignedInt32(v) => write!(f, "{}", v),
            Self::UnsignedInt64(v) => write!(f, "{}", v),
            Self::Float32(v) => write!(f, "{}", v),
            Self::Bool(v) => {
                if *v {
                    write!(f, "true")
                } else {
                    write!(f, "false")
                }
            }
            Self::Option(v) => write!(f, "{:?}", v),
            Self::Vec(v) => write!(f, "{:?}", v),
            Self::Nested(v) => write!(f, "{:?}", v),
        }
    }
}

impl From<String> for FormValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<i32> for FormValue {
    fn from(value: i32) -> Self {
        Self::Int32(value)
    }
}

impl From<u8> for FormValue {
    fn from(value: u8) -> Self {
        Self::UnsignedInt8(value)
    }
}

impl From<u32> for FormValue {
    fn from(value: u32) -> Self {
        Self::UnsignedInt32(value)
    }
}

impl From<u64> for FormValue {
    fn from(value: u64) -> Self {
        Self::UnsignedInt64(value)
    }
}

impl From<f32> for FormValue {
    fn from(value: f32) -> Self {
        Self::Float32(value)
    }
}

impl From<bool> for FormValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<Vec<u8>> for FormValue {
    fn from(value: Vec<u8>) -> Self {
        Self::Vec(value.iter().map(|b| FormValue::UnsignedInt8(*b)).collect())
    }
}

#[derive(Debug, Clone)]
pub struct FormItem {
    pub key: FormItemKey,
    pub title: &'static str,
    pub description: Option<&'static str>,
    pub kind: FormItemKind,
    formatter: Option<fn(&FormValue) -> String>,
    validator: fn(&FormValue) -> anyhow::Result<()>,
    visibility: fn(&FormData) -> bool,
}

impl FormItem {
    pub fn new(key: FormItemKey, title: &'static str, description: Option<&'static str>, kind: FormItemKind) -> Self {
        Self {
            key,
            title,
            description,
            kind,
            formatter: None,
            validator: |_| Ok(()),
            visibility: |_| true,
        }
    }

    pub fn with_visibility(self, visibility: fn(&FormData) -> bool) -> Self {
        Self { visibility, ..self }
    }

    pub fn is_visible(&self, data: &FormData) -> bool {
        (self.visibility)(data)
    }

    pub fn with_formatter(self, formatter: fn(&FormValue) -> String) -> Self {
        Self {
            formatter: Some(formatter),
            ..self
        }
    }

    pub fn with_validator(self, validator: fn(&FormValue) -> anyhow::Result<()>) -> Self {
        Self { validator, ..self }
    }

    pub fn default_format(&self, value: &FormValue) -> String {
        match &self.kind {
            FormItemKind::ReadOnly
            | FormItemKind::InputOfString
            | FormItemKind::InputOfInt32
            | FormItemKind::InputOfUnsignedInt32
            | FormItemKind::InputOfFloat32
            | FormItemKind::MaskedInputOfString
            | FormItemKind::BitMask(_)
            | FormItemKind::Switch
            | FormItemKind::Button(_)
            | FormItemKind::Action(_)
            | FormItemKind::ActionWithConfirmation(_) => value.to_string(),
            FormItemKind::InputOfBase64 | FormItemKind::MaskedInputOfBase64 => {
                BASE64_STANDARD.encode(value.as_vec().iter().map(|v| v.as_u8()).collect::<Vec<u8>>())
            }
            FormItemKind::Enum(form_enum_variants) => form_enum_variants
                .iter()
                .find(|variant| &variant.value == value)
                .map_or("?".to_string(), |variant| variant.title.clone()),
        }
    }

    pub fn format(&self, value: &FormValue) -> String {
        if let Some(formatter) = self.formatter {
            formatter(value)
        } else {
            self.default_format(value)
        }
    }

    pub fn parse_input(&self, input_value: String) -> anyhow::Result<FormValue> {
        match self.kind {
            FormItemKind::InputOfString | FormItemKind::MaskedInputOfString => {
                let value = FormValue::from(input_value);
                (self.validator)(&value).map(|_| value)
            }
            FormItemKind::InputOfInt32 => {
                let value = FormValue::from(input_value.parse::<i32>()?);
                (self.validator)(&value).map(|_| value)
            }
            FormItemKind::InputOfUnsignedInt32 => {
                let value = FormValue::from(input_value.parse::<u32>()?);
                (self.validator)(&value).map(|_| value)
            }
            FormItemKind::InputOfFloat32 => {
                let value = FormValue::from(input_value.parse::<f32>()?);
                (self.validator)(&value).map(|_| value)
            }
            FormItemKind::InputOfBase64 | FormItemKind::MaskedInputOfBase64 => {
                if input_value.is_empty() {
                    return Ok(FormValue::from(vec![]));
                }

                let value = FormValue::from(BASE64_STANDARD.decode(input_value)?);
                (self.validator)(&value).map(|_| value)
            }
            _ => unimplemented!(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FormItemSet {
    pub items: Vec<FormItem>,
    visibility: fn(&FormDataContext) -> bool,
}

impl<T: IntoIterator<Item = FormItem>> From<T> for FormItemSet {
    fn from(items: T) -> Self {
        Self {
            items: items.into_iter().collect(),
            visibility: |_| true,
        }
    }
}

impl FormItemSet {
    pub fn with_visibility(self, visibility: fn(&FormDataContext) -> bool) -> Self {
        Self { visibility, ..self }
    }

    pub fn is_visible(&self, context: &FormDataContext) -> bool {
        (self.visibility)(context)
    }
}

#[derive(Debug, Clone)]
pub enum FormItemKey {
    Simple(&'static str),
    Custom {
        getter: fn(&FormData) -> FormValue,
        setter: fn(&mut FormData, FormValue),
    },
    None,
}

#[derive(Debug, Clone)]
pub enum FormItemKind {
    #[allow(unused)]
    ReadOnly,
    InputOfString,
    InputOfInt32,
    InputOfUnsignedInt32,
    InputOfFloat32,
    InputOfBase64,
    #[allow(dead_code)]
    MaskedInputOfString,
    MaskedInputOfBase64,
    Enum(Vec<FormEnumVariant>),
    BitMask(Vec<FormBitMaskVariant>),
    Switch,
    Button(fn(&FormValue) -> FormValue),
    Action(UiAction),
    ActionWithConfirmation(UiAction),
}

#[derive(Debug, Clone)]
pub struct FormEnumVariant {
    pub title: String,
    pub value: FormValue,
}

impl FormEnumVariant {
    pub fn new<S: Into<String>, F: Into<FormValue>>(title: S, value: F) -> Self {
        Self {
            title: title.into(),
            value: value.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FormBitMaskVariant {
    pub title: String,
    pub value: u32,
}

impl FormBitMaskVariant {
    pub fn new<S: Into<String>>(title: S, value: u32) -> Self {
        Self {
            title: title.into(),
            value,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DeviceConfig {
    pub bluetooth: Option<config::BluetoothConfig>,
    pub device: Option<config::DeviceConfig>,
    pub device_ui: Option<meshtastic::protobufs::DeviceUiConfig>,
    pub display: Option<config::DisplayConfig>,
    pub lora: Option<config::LoRaConfig>,
    pub network: Option<config::NetworkConfig>,
    pub position: Option<config::PositionConfig>,
    pub power: Option<config::PowerConfig>,
    pub security: Option<config::SecurityConfig>,
    pub sessionkey: Option<config::SessionkeyConfig>,
}

#[derive(Debug, Clone, Default)]
pub struct DeviceModuleConfig {
    pub ambient_lighting: Option<module_config::AmbientLightingConfig>,
    pub audio: Option<module_config::AudioConfig>,
    pub canned_message: Option<module_config::CannedMessageConfig>,
    pub detection_sensor: Option<module_config::DetectionSensorConfig>,
    pub external_notification: Option<module_config::ExternalNotificationConfig>,
    pub mqtt: Option<module_config::MqttConfig>,
    pub neighbor: Option<module_config::NeighborInfoConfig>,
    pub paxcounter: Option<module_config::PaxcounterConfig>,
    pub range_test: Option<module_config::RangeTestConfig>,
    pub remote_hardware: Option<module_config::RemoteHardwareConfig>,
    pub serial: Option<module_config::SerialConfig>,
    pub status_message: Option<module_config::StatusMessageConfig>,
    pub store_forward: Option<module_config::StoreForwardConfig>,
    pub telemetry: Option<module_config::TelemetryConfig>,
    pub traffic_management: Option<module_config::TrafficManagementConfig>,
    pub tak: Option<module_config::TakConfig>,
    pub mesh_beacon: Option<module_config::MeshBeaconConfig>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct FixedPrecisionCoordinate(i32);

impl FixedPrecisionCoordinate {
    const POSITION_DENOMINATOR: f64 = 10_000_000_f64;

    pub fn from_raw_value(value: i32) -> Self {
        Self(value)
    }
}

impl From<FixedPrecisionCoordinate> for f64 {
    fn from(value: FixedPrecisionCoordinate) -> Self {
        (value.0 as f64) / FixedPrecisionCoordinate::POSITION_DENOMINATOR
    }
}

impl From<f64> for FixedPrecisionCoordinate {
    fn from(value: f64) -> Self {
        FixedPrecisionCoordinate((value * FixedPrecisionCoordinate::POSITION_DENOMINATOR).round() as i32)
    }
}

impl Display for FixedPrecisionCoordinate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:.7}", f64::from(*self))
    }
}

impl Serialize for FixedPrecisionCoordinate {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&format!("{:.7}", f64::from(*self)))
    }
}

struct FixedPrecisionCoordinateVisitor {}

impl<'de> serde::de::Visitor<'de> for FixedPrecisionCoordinateVisitor {
    type Value = FixedPrecisionCoordinate;

    fn expecting(&self, fmt: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(fmt, "coordinate with precision 1.0e-7")
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        let val = v
            .parse::<f64>()
            .map_err(|_| E::invalid_value(serde::de::Unexpected::Str(v), &self))?;
        Ok(val.into())
    }
}

impl<'de> Deserialize<'de> for FixedPrecisionCoordinate {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        serde::Deserializer::deserialize_str(deserializer, FixedPrecisionCoordinateVisitor {})
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PositionConfigWithPosition {
    pub latitude: FixedPrecisionCoordinate,
    pub longitude: FixedPrecisionCoordinate,
    pub altitude: i32,
    #[serde(flatten)]
    pub config: config::PositionConfig,
}

impl PositionConfigWithPosition {
    pub fn fixed_position(&self) -> Option<Position> {
        if !self.config.fixed_position {
            return None;
        }
        Some(Position {
            latitude_i: Some(self.latitude.0),
            longitude_i: Some(self.longitude.0),
            altitude: Some(self.altitude),
            time: jiff::Timestamp::now().as_second() as u32,
            location_source: protobufs::position::LocSource::LocManual as i32,
            altitude_source: protobufs::position::AltSource::AltManual as i32,
            ..Default::default()
        })
    }
}

impl From<(&protobufs::config::PositionConfig, &protobufs::Position)> for PositionConfigWithPosition {
    fn from((config, position): (&protobufs::config::PositionConfig, &protobufs::Position)) -> Self {
        let (latitude, longitude, altitude) = {
            (
                FixedPrecisionCoordinate::from_raw_value(position.latitude_i()),
                FixedPrecisionCoordinate::from_raw_value(position.longitude_i()),
                position.altitude(),
            )
        };
        PositionConfigWithPosition {
            latitude,
            longitude,
            altitude,
            config: *config,
        }
    }
}

pub fn timestamp_to_datetime(timestamp: Option<u32>) -> Option<Timestamp> {
    match timestamp {
        Some(0) => None,
        Some(t) => Timestamp::from_second(t as i64).ok(),
        None => None,
    }
}

pub trait SanitizeExt {
    fn sanitized(&self) -> String;
}

impl SanitizeExt for String {
    fn sanitized(&self) -> String {
        self.chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Hash)]
pub struct DashboardLayout {
    pub rows: Vec<DashboardLayoutRow>,
}

impl Default for DashboardLayout {
    fn default() -> Self {
        Self {
            rows: vec![
                DashboardLayoutRow {
                    height: 8,
                    columns: DashboardLayoutColumns::C111(
                        DashboardLayoutCell {
                            widget: DashboardWidget::MyNode,
                        },
                        DashboardLayoutCell {
                            widget: DashboardWidget::Uptime,
                        },
                        DashboardLayoutCell {
                            widget: DashboardWidget::OnlineNodes,
                        },
                    ),
                },
                DashboardLayoutRow {
                    height: 10,
                    columns: DashboardLayoutColumns::C111(
                        DashboardLayoutCell {
                            widget: DashboardWidget::HopsDistribution,
                        },
                        DashboardLayoutCell {
                            widget: DashboardWidget::RoleDistribution,
                        },
                        DashboardLayoutCell {
                            widget: DashboardWidget::HardwareDistribution,
                        },
                    ),
                },
                DashboardLayoutRow {
                    height: 14,
                    columns: DashboardLayoutColumns::C3(DashboardLayoutCell {
                        widget: DashboardWidget::DeviceMetricsGraph,
                    }),
                },
                DashboardLayoutRow {
                    height: 9,
                    columns: DashboardLayoutColumns::C111(
                        DashboardLayoutCell {
                            widget: DashboardWidget::NearestNode,
                        },
                        DashboardLayoutCell {
                            widget: DashboardWidget::FarthestNode,
                        },
                        DashboardLayoutCell {
                            widget: DashboardWidget::Clock,
                        },
                    ),
                },
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Hash)]
pub struct DashboardLayoutRow {
    pub height: u16,
    pub columns: DashboardLayoutColumns,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Hash)]
pub enum DashboardLayoutColumns {
    C111(DashboardLayoutCell, DashboardLayoutCell, DashboardLayoutCell),
    C12(DashboardLayoutCell, DashboardLayoutCell),
    C21(DashboardLayoutCell, DashboardLayoutCell),
    C3(DashboardLayoutCell),
}

impl DashboardLayoutColumns {
    pub fn cell_count(&self) -> usize {
        match self {
            Self::C111(..) => 3,
            Self::C12(..) | Self::C21(..) => 2,
            Self::C3(..) => 1,
        }
    }

    pub fn cell(&self, index: usize) -> Option<&DashboardLayoutCell> {
        match self {
            Self::C111(c1, c2, c3) => [c1, c2, c3].get(index).copied(),
            Self::C12(c1, c2) | Self::C21(c1, c2) => [c1, c2].get(index).copied(),
            Self::C3(c1) => [c1].get(index).copied(),
        }
    }

    pub fn cell_mut(&mut self, index: usize) -> Option<&mut DashboardLayoutCell> {
        match self {
            Self::C111(c1, c2, c3) => match index {
                0 => Some(c1),
                1 => Some(c2),
                2 => Some(c3),
                _ => None,
            },
            Self::C12(c1, c2) | Self::C21(c1, c2) => match index {
                0 => Some(c1),
                1 => Some(c2),
                _ => None,
            },
            Self::C3(c1) => (index == 0).then_some(c1),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Hash)]
pub struct DashboardLayoutCell {
    pub widget: DashboardWidget,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Hash, Copy, EnumIter, Display)]
pub enum DashboardWidget {
    #[strum(to_string = "Clock")]
    Clock,
    #[strum(to_string = "Device Metrics Graph")]
    DeviceMetricsGraph,
    #[strum(to_string = "Environment Metrics")]
    EnvironmentMetrics,
    #[strum(to_string = "Farthest Node")]
    FarthestNode,
    #[strum(to_string = "Hardware Distribution")]
    HardwareDistribution,
    #[strum(to_string = "Hops Distribution")]
    HopsDistribution,
    #[strum(to_string = "My Node")]
    MyNode,
    #[strum(to_string = "Nearest Node")]
    NearestNode,
    #[strum(to_string = "Online Nodes")]
    OnlineNodes,
    #[strum(to_string = "Roles Distribution")]
    RoleDistribution,
    #[strum(to_string = "Uptime")]
    Uptime,
    #[strum(to_string = "<empty>")]
    Empty,
}
