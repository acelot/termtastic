use std::time::Instant;

use jiff::Timestamp;
use meshtastic::protobufs::{Routing, from_radio::PayloadVariant, mesh_packet::AckProofStatus, routing};
use tokio::sync::{broadcast, mpsc, watch};
use tokio_graceful_shutdown::SubsystemHandle;
use tracing_unwrap::OptionExt;

use crate::{
    meshtastic::types::{CommandToMeshtastic, MeshPacketVariant, MeshtasticEvent, TextMessage},
    state::StateAction,
    types::{Message, Toast, UiAction},
};
use crate::{
    meshtastic::types::{DecodedMeshPacketApp, MeshPacket},
    types::{Chat, UNKNOWN_NODE},
};
use crate::{state::State, ui::helpers::DateTimeExt};

const CHAT_TOP_DEBOUNCE_DELAY_MILLIS: u128 = 1000;

pub struct ChatService {
    ui_action_rx: broadcast::Receiver<UiAction>,
    state_rx: watch::Receiver<State>,
    state_action_tx: mpsc::UnboundedSender<StateAction>,
    meshtastic_command_tx: mpsc::UnboundedSender<CommandToMeshtastic>,
    meshtastic_event_rx: broadcast::Receiver<MeshtasticEvent>,
    last_chat_top_t: Instant,
}

impl ChatService {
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
            last_chat_top_t: Instant::now(),
        }
    }

    pub async fn run(mut self, subsys: &mut SubsystemHandle) -> anyhow::Result<()> {
        loop {
            tokio::select! {
                event = self.ui_action_rx.recv() => self.handle_ui_event(event),
                event = self.meshtastic_event_rx.recv() => self.handle_meshtastic_event(event),
                _ = subsys.on_shutdown_requested() => {
                    tracing::info!("shutdown");
                    break;
                }
            }
        }

        Ok(())
    }

    fn handle_ui_event(&mut self, event: Result<UiAction, broadcast::error::RecvError>) {
        match event {
            Ok(app_event) => match app_event {
                UiAction::ChatSelect(chat) => {
                    let _ = self.state_action_tx.send(StateAction::ActiveChatSet(chat));
                }
                UiAction::ChatPurge(chat) => {
                    let _ = self.state_action_tx.send(StateAction::ChatPurge(chat));

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::success("chat is purged")));
                }
                UiAction::ChatQuit => {
                    let _ = self.state_action_tx.send(StateAction::ActiveChatUnset);
                }
                UiAction::ChatTopReached => {
                    if self.last_chat_top_t.elapsed().as_millis() > CHAT_TOP_DEBOUNCE_DELAY_MILLIS {
                        let _ = self.state_action_tx.send(StateAction::Toast(Toast::normal(
                            "press <Shift+Up> to load previous messages",
                        )));
                    }

                    self.last_chat_top_t = Instant::now();
                }
                UiAction::ChatLoadPreviousMessages => {
                    let active_chat = self.state_rx.borrow().active_chat;

                    if let Some(active_chat) = active_chat {
                        let _ = self
                            .state_action_tx
                            .send(StateAction::PreviousMessagesLoadPending(active_chat));
                    }
                }
                UiAction::ChatSubmitMessage { text, reply_id } => {
                    let (active_chat, my_node_num, reply_packet_id) = {
                        let state = self.state_rx.borrow();

                        let Some(active_chat) = state.active_chat else {
                            return;
                        };

                        (
                            active_chat,
                            state.my_node_key.expect_or_log("my node key should exists"),
                            reply_id.and_then(|id| state.messages.get(&id)).map(|msg| msg.packet_id),
                        )
                    };

                    match active_chat {
                        Chat::Channel(channel_id) => {
                            let _ = self
                                .meshtastic_command_tx
                                .send(CommandToMeshtastic::SendBroadcastTextMessage {
                                    my_node_num,
                                    channel_id,
                                    reply_packet_id,
                                    text: TextMessage::Text(text),
                                });
                        }
                        Chat::Direct(node_num) => {
                            let _ = self
                                .meshtastic_command_tx
                                .send(CommandToMeshtastic::SendDirectTextMessage {
                                    my_node_num,
                                    node_num,
                                    reply_packet_id,
                                    text: TextMessage::Text(text),
                                });
                        }
                    }
                }
                UiAction::ChatSubmitReaction { emoji, reply_id } => {
                    let (active_chat, my_node_num, reply_packet_id) = {
                        let state = self.state_rx.borrow();

                        let Some(active_chat) = state.active_chat else {
                            return;
                        };

                        (
                            active_chat,
                            state.my_node_key.expect_or_log("my node key should exists"),
                            reply_id.and_then(|id| state.messages.get(&id)).map(|msg| msg.packet_id),
                        )
                    };

                    match active_chat {
                        Chat::Channel(channel_id) => {
                            let _ = self
                                .meshtastic_command_tx
                                .send(CommandToMeshtastic::SendBroadcastTextMessage {
                                    my_node_num,
                                    channel_id,
                                    reply_packet_id,
                                    text: TextMessage::Emoji(emoji),
                                });
                        }
                        Chat::Direct(node_num) => {
                            let _ = self
                                .meshtastic_command_tx
                                .send(CommandToMeshtastic::SendDirectTextMessage {
                                    my_node_num,
                                    node_num,
                                    reply_packet_id,
                                    text: TextMessage::Emoji(emoji),
                                });
                        }
                    }
                }
                UiAction::ChatSelectMessage(chat, message_id) => {
                    let _ = self
                        .state_action_tx
                        .send(StateAction::ChatSelectMessage(chat, message_id));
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
                MeshtasticEvent::IncomingRadioPacket(radio_packet) => {
                    self.handle_radio_packet(*radio_packet);
                }
                MeshtasticEvent::IncomingMeshPacket(mesh_packet) => {
                    self.handle_mesh_packet(*mesh_packet);
                }
                MeshtasticEvent::MessageRejected(e) => {
                    tracing::error!("message rejected: {:?}", e);

                    let _ = self
                        .state_action_tx
                        .send(StateAction::Toast(Toast::error("message rejected by node")));
                }
                _ => {}
            },
            Err(broadcast::error::RecvError::Lagged(n)) => {
                tracing::warn!("broadcast receiver lagged by {} events", n);
            }
            _ => {}
        }
    }

    fn handle_radio_packet(&mut self, payload_variant: PayloadVariant) {
        match payload_variant {
            PayloadVariant::QueueStatus(status) => {
                let _ = self.state_action_tx.send(StateAction::MessageSending {
                    packet_id: status.mesh_packet_id,
                });
            }
            _ => {}
        }
    }

    fn handle_mesh_packet(&mut self, MeshPacket { packet, variant }: MeshPacket) {
        let my_node_key = self.state_rx.borrow().my_node_key;

        match variant {
            MeshPacketVariant::Decoded {
                data,
                app:
                    DecodedMeshPacketApp::RoutingApp(Routing {
                        variant: Some(routing::Variant::ErrorReason(e)),
                        ..
                    }),
            } if Some(packet.to) == my_node_key => match routing::Error::try_from(e) {
                Ok(routing::Error::None) => {
                    let is_implicit_ack = Some(packet.from) == my_node_key;

                    let _ = self.state_action_tx.send(if is_implicit_ack {
                        StateAction::MessageDeliveredToMesh {
                            packet_id: data.request_id,
                        }
                    } else {
                        match packet.ack_proof_status() {
                            AckProofStatus::AckProofValid => StateAction::MessageDeliveredToRecipientProven {
                                packet_id: data.request_id,
                            },
                            AckProofStatus::AckProofInvalid => StateAction::MessageDeliveryProofFailed {
                                packet_id: data.request_id,
                            },
                            AckProofStatus::AckProofAbsent | AckProofStatus::AckProofNoKey => {
                                StateAction::MessageDeliveredToRecipient {
                                    packet_id: data.request_id,
                                }
                            }
                        }
                    });
                }
                Ok(error) => {
                    let _ = self.state_action_tx.send(StateAction::MessageRoutingError {
                        packet_id: data.request_id,
                        error,
                        datetime: packet.rx_time.timestamp_to_datetime().unwrap_or_else(Timestamp::now),
                    });
                }
                Err(_) => {
                    tracing::warn!(message_id = data.request_id, "unknown routing error code: {:?}", e);
                }
            },
            MeshPacketVariant::Decoded {
                data,
                app: DecodedMeshPacketApp::TextMessageApp(text) | DecodedMeshPacketApp::ReplyApp(text),
            } => {
                let _ = self
                    .state_action_tx
                    .send(StateAction::MessageAdd(Message::from((&packet, &data, &text))));
            }
            MeshPacketVariant::Decoded {
                app: DecodedMeshPacketApp::RangeTestApp(text),
                ..
            } => {
                let state = self.state_rx.borrow();
                let node = state.nodes.get(&packet.from).unwrap_or(&UNKNOWN_NODE);

                tracing::info!(
                    packet_id = packet.id,
                    node_from = packet.from,
                    node_to = packet.to,
                    channel = packet.channel,
                    "RANGE TEST from [{}] {} ({}), text: \"{}\", hops: {}, snr: {}, rssi: {:?}",
                    node.short_name(),
                    node.long_name(),
                    node.hw_model(),
                    text,
                    packet.hop_start.saturating_sub(packet.hop_limit),
                    packet.rx_snr,
                    packet.rx_rssi,
                );
            }
            _ => {}
        }
    }
}
