use crate::types::{FormId, Node};
use btleplug::api::BDAddr;
use emojis::Emoji;
use hostaddr::HostAddr;
use meshtastic::{
    Message as _,
    protobufs::{self, config, from_radio, mesh_packet, module_config},
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct MeshPacket {
    pub packet: protobufs::MeshPacket,
    pub variant: MeshPacketVariant,
}

impl From<protobufs::MeshPacket> for MeshPacket {
    fn from(mut packet: protobufs::MeshPacket) -> Self {
        let payload_variant = packet.payload_variant.take();

        match payload_variant {
            Some(mesh_packet::PayloadVariant::Decoded(data)) => match (&data.portnum(), &data.payload).try_into() {
                Ok(app) => MeshPacket {
                    packet,
                    variant: MeshPacketVariant::Decoded { data, app },
                },
                Err(e) => MeshPacket {
                    packet,
                    variant: MeshPacketVariant::Undecoded { error: e.to_string() },
                },
            },
            Some(mesh_packet::PayloadVariant::Encrypted(data)) => MeshPacket {
                packet,
                variant: MeshPacketVariant::Encrypted { data },
            },
            None => MeshPacket {
                packet,
                variant: MeshPacketVariant::Empty,
            },
        }
    }
}

#[allow(dead_code, clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize)]
pub enum MeshPacketVariant {
    Decoded {
        data: protobufs::Data,
        app: DecodedMeshPacketApp,
    },
    Undecoded {
        error: String,
    },
    Encrypted {
        data: Vec<u8>,
    },
    Empty,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize)]
pub enum DecodedMeshPacketApp {
    AdminApp(protobufs::AdminMessage),
    AlertApp(String),
    AtakForwarder(Vec<u8>),
    AtakPlugin(protobufs::TakPacket),
    AtakPluginV2(Box<protobufs::TakPacketV2>),
    AudioApp(Vec<u8>),
    CayenneApp(Vec<u8>),
    DetectionSensorApp(String),
    GroupalarmApp(Vec<u8>),
    IpTunnelApp(Vec<u8>),
    KeyVerificationApp(protobufs::KeyVerification),
    LoraOtaApp(Vec<u8>),
    LorawanBridge(protobufs::LoRaWanBridge),
    MapReportApp(protobufs::MapReport),
    MeshBeaconApp(protobufs::MeshBeacon),
    NeighborinfoApp(protobufs::NeighborInfo),
    NodeinfoApp(protobufs::User),
    NodeStatusApp(protobufs::StatusMessage),
    PagingApp(Vec<u8>),
    PaxcounterApp(protobufs::Paxcount),
    PositionApp(protobufs::Position),
    PowerstressApp(protobufs::PowerStressMessage),
    PrivateApp(Vec<u8>),
    RangeTestApp(String),
    RemoteHardwareApp(protobufs::HardwareMessage),
    RemoteShellApp(protobufs::RemoteShell),
    ReplyApp(String),
    ReticulumTunnelApp(Vec<u8>),
    RoutingApp(protobufs::Routing),
    SerialApp(Vec<u8>),
    SimulatorApp(Vec<u8>),
    StoreForwardApp(protobufs::StoreAndForward),
    StoreForwardPlusplusApp(protobufs::StoreForwardPlusPlus),
    TelemetryApp(protobufs::Telemetry),
    TextMessageApp(String),
    TextMessageCompressedApp(Vec<u8>),
    TracerouteApp(protobufs::RouteDiscovery),
    UnknownApp(Vec<u8>),
    WaypointApp(protobufs::Waypoint),
    ZpsApp(Vec<u8>),
}

impl TryFrom<(&protobufs::PortNum, &Vec<u8>)> for DecodedMeshPacketApp {
    type Error = anyhow::Error;

    fn try_from((portnum, data): (&protobufs::PortNum, &Vec<u8>)) -> Result<Self, Self::Error> {
        match portnum {
            protobufs::PortNum::AdminApp => Ok(Self::AdminApp(protobufs::AdminMessage::decode(data.as_slice())?)),
            protobufs::PortNum::AlertApp => Ok(Self::AlertApp(String::from_utf8(data.clone())?)),
            protobufs::PortNum::AtakForwarder => Ok(Self::AtakForwarder(data.clone())),
            protobufs::PortNum::AtakPlugin => Ok(Self::AtakPlugin(protobufs::TakPacket::decode(data.as_slice())?)),
            protobufs::PortNum::AtakPluginV2 => Ok(Self::AtakPluginV2(Box::new(protobufs::TakPacketV2::decode(
                data.as_slice(),
            )?))),
            protobufs::PortNum::AudioApp => Ok(Self::AudioApp(data.clone())),
            protobufs::PortNum::CayenneApp => Ok(Self::CayenneApp(data.clone())),
            protobufs::PortNum::DetectionSensorApp => Ok(Self::DetectionSensorApp(String::from_utf8(data.clone())?)),
            protobufs::PortNum::GroupalarmApp => Ok(Self::GroupalarmApp(data.clone())),
            protobufs::PortNum::IpTunnelApp => Ok(Self::IpTunnelApp(data.clone())),
            protobufs::PortNum::KeyVerificationApp => Ok(Self::KeyVerificationApp(protobufs::KeyVerification::decode(
                data.as_slice(),
            )?)),
            protobufs::PortNum::LoraOtaApp => Ok(Self::LoraOtaApp(data.clone())),
            protobufs::PortNum::LorawanBridge => {
                Ok(Self::LorawanBridge(protobufs::LoRaWanBridge::decode(data.as_slice())?))
            }
            protobufs::PortNum::MapReportApp => Ok(Self::MapReportApp(protobufs::MapReport::decode(data.as_slice())?)),
            protobufs::PortNum::MeshBeaconApp => {
                Ok(Self::MeshBeaconApp(protobufs::MeshBeacon::decode(data.as_slice())?))
            }
            protobufs::PortNum::NeighborinfoApp => {
                Ok(Self::NeighborinfoApp(protobufs::NeighborInfo::decode(data.as_slice())?))
            }
            protobufs::PortNum::NodeinfoApp => Ok(Self::NodeinfoApp(protobufs::User::decode(data.as_slice())?)),
            protobufs::PortNum::NodeStatusApp => {
                Ok(Self::NodeStatusApp(protobufs::StatusMessage::decode(data.as_slice())?))
            }
            protobufs::PortNum::PagingApp => Ok(Self::PagingApp(data.clone())),
            protobufs::PortNum::PaxcounterApp => Ok(Self::PaxcounterApp(protobufs::Paxcount::decode(data.as_slice())?)),
            protobufs::PortNum::PositionApp => Ok(Self::PositionApp(protobufs::Position::decode(data.as_slice())?)),
            protobufs::PortNum::PowerstressApp => Ok(Self::PowerstressApp(protobufs::PowerStressMessage::decode(
                data.as_slice(),
            )?)),
            protobufs::PortNum::PrivateApp => Ok(Self::PrivateApp(data.clone())),
            protobufs::PortNum::RangeTestApp => Ok(Self::RangeTestApp(String::from_utf8(data.clone())?)),
            protobufs::PortNum::RemoteHardwareApp => Ok(Self::RemoteHardwareApp(protobufs::HardwareMessage::decode(
                data.as_slice(),
            )?)),
            protobufs::PortNum::RemoteShellApp => {
                Ok(Self::RemoteShellApp(protobufs::RemoteShell::decode(data.as_slice())?))
            }
            protobufs::PortNum::ReplyApp => Ok(Self::ReplyApp(String::from_utf8(data.clone())?)),
            protobufs::PortNum::ReticulumTunnelApp => Ok(Self::ReticulumTunnelApp(data.clone())),
            protobufs::PortNum::RoutingApp => Ok(Self::RoutingApp(protobufs::Routing::decode(data.as_slice())?)),
            protobufs::PortNum::SerialApp => Ok(Self::SerialApp(data.clone())),
            protobufs::PortNum::SimulatorApp => Ok(Self::SimulatorApp(data.clone())),
            protobufs::PortNum::StoreForwardApp => Ok(Self::StoreForwardApp(protobufs::StoreAndForward::decode(
                data.as_slice(),
            )?)),
            protobufs::PortNum::StoreForwardPlusplusApp => Ok(Self::StoreForwardPlusplusApp(
                protobufs::StoreForwardPlusPlus::decode(data.as_slice())?,
            )),
            protobufs::PortNum::TelemetryApp => Ok(Self::TelemetryApp(protobufs::Telemetry::decode(data.as_slice())?)),
            protobufs::PortNum::TextMessageApp => Ok(Self::TextMessageApp(String::from_utf8(data.clone())?)),
            protobufs::PortNum::TextMessageCompressedApp => Ok(Self::TextMessageCompressedApp(data.clone())),
            protobufs::PortNum::TracerouteApp => {
                Ok(Self::TracerouteApp(protobufs::RouteDiscovery::decode(data.as_slice())?))
            }
            protobufs::PortNum::UnknownApp => Ok(Self::UnknownApp(data.clone())),
            protobufs::PortNum::WaypointApp => Ok(Self::WaypointApp(protobufs::Waypoint::decode(data.as_slice())?)),
            protobufs::PortNum::ZpsApp => Ok(Self::ZpsApp(data.clone())),
            protobufs::PortNum::Max => unreachable!(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum MeshtasticEvent {
    ConnectionError(String),
    Disconnected,
    IncomingRadioPacket(Box<from_radio::PayloadVariant>),
    IncomingMeshPacket(Box<MeshPacket>),
    MessageAccepted,
    MessageRejected(String),
    RadioStopped,
    ConfigSaved(FormId),
    ConfigSaveFailed(FormId),
    ChannelsSaved(FormId),
    ChannelsSaveFailed(FormId),
    CannedMessagesLoadFailed,
    CannedMessagesSaveFailed,
    UserSaved(FormId),
    UserSaveFailed(FormId),
    NodeInfoBroadcastSent,
    NodeInfoBroadcastFailed(String),
    NodeRemoveAccepted,
    NodeRemoveFailed(String),
    NodeFavoriteAccepted(u32),
    NodeFavoriteFailed(String),
    NodeUnfavoriteAccepted(u32),
    NodeUnfavoriteFailed(String),
    NodeIgnoreAccepted(u32),
    NodeIgnoreFailed(String),
    NodeUnignoreAccepted(u32),
    NodeUnignoreFailed(String),
    NodeToggleMutedAccepted(u32),
    NodeToggleMutedFailed(String),
    TracerouteStarted,
    TracerouteFailed(String),
    RebootFailed,
    ShutdownFailed,
    FixedPositionSet,
    FixedPositionFailed,
}

#[derive(Debug, Clone)]
pub enum TextMessage {
    Text(String),
    Emoji(&'static Emoji),
}

#[derive(Debug, Clone)]
pub enum CommandToMeshtastic {
    ConnectViaTcp(HostAddr<String>),
    ConnectViaBle(BDAddr, Option<String>),
    ConnectViaSerial(String),
    Disconnect,
    ResumeRadio,
    Reboot {
        secs: i32,
        my_node_num: u32,
    },
    Shutdown {
        secs: i32,
        my_node_num: u32,
    },
    SendBroadcastTextMessage {
        channel_id: u32,
        reply_packet_id: Option<u32>,
        text: TextMessage,
        my_node_num: u32,
    },
    SendDirectTextMessage {
        node_num: u32,
        reply_packet_id: Option<u32>,
        text: TextMessage,
        my_node_num: u32,
    },
    BroadcastNodeInfo {
        channel_id: u32,
        user: meshtastic::protobufs::User,
    },
    SaveConfig {
        form_id: FormId,
        config: config::PayloadVariant,
        my_node_num: u32,
    },
    SaveModuleConfig {
        form_id: FormId,
        config: module_config::PayloadVariant,
        my_node_num: u32,
    },
    SaveChannelsConfig {
        form_id: FormId,
        channels: Vec<meshtastic::protobufs::Channel>,
        my_node_num: u32,
    },
    SaveUser {
        form_id: FormId,
        user: meshtastic::protobufs::User,
        my_node_num: u32,
    },
    DeleteNode {
        node_num: u32,
        my_node_num: u32,
    },
    FavoriteNode {
        node: Node,
        my_node_num: u32,
    },
    UnfavoriteNode {
        node_num: u32,
        my_node_num: u32,
    },
    IgnoreNode {
        node_num: u32,
        my_node_num: u32,
    },
    UnignoreNode {
        node_num: u32,
        my_node_num: u32,
    },
    ToggleMutedNode {
        node_num: u32,
        my_node_num: u32,
    },
    LoadCannedMessages {
        my_node_num: u32,
    },
    SaveCannedMessages {
        messages: String,
        my_node_num: u32,
    },
    RunTraceroute {
        node_num: u32,
        my_node_num: u32,
    },
    SetPosition {
        position: Option<meshtastic::protobufs::Position>,
        my_node_num: u32,
    },
}
