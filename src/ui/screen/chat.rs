use crate::state::ChatState;
use crate::ui::prelude::*;
use crate::ui::screen::Messenger;

pub struct Chat<'a> {
    messenger_screen: Messenger<'a>,
    list_state: ListState,
    chat_purge: Option<crate::types::Chat>,
}

impl<'a> Chat<'a> {
    pub fn new() -> Self {
        Self {
            messenger_screen: Messenger::new(),
            list_state: ListState::default(),
            chat_purge: None,
        }
    }
}

impl<'a> Screen for Chat<'a> {
    fn get_hotkeys(&self, state: &State) -> Vec<Hotkey> {
        if state.active_chat.is_some() {
            return self.messenger_screen.get_hotkeys(state);
        }

        [
            (!state.chats.is_empty()).then_some(Hotkey::new("↑↓", "scroll")),
            (!state.chats.is_empty()).then_some(Hotkey::new("enter", "open")),
            self.list_state
                .selected
                .is_some()
                .then_some(Hotkey::new("del", "purge chat")),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn handle_event(&mut self, state: &State, event: &Event) -> UiAction {
        if state.active_chat.is_some() {
            return self.messenger_screen.handle_event(state, event);
        }

        if self.chat_purge.is_some() {
            match event {
                Event::Key(KeyEvent {
                    code,
                    kind: KeyEventKind::Press,
                    modifiers,
                    ..
                }) if modifiers.is_empty() => match code {
                    KeyCode::Enter => {
                        return UiAction::ChatPurge(self.chat_purge.take().unwrap());
                    }
                    KeyCode::Esc => {
                        self.chat_purge = None;
                    }
                    _ => {}
                },
                _ => {}
            }

            return UiAction::Consumed;
        }

        if self.list_state.handle_navigation_events(event, Some(state.chats.len())) {
            return UiAction::Consumed;
        }

        match event {
            Event::Key(KeyEvent {
                code,
                kind: KeyEventKind::Press,
                modifiers,
                ..
            }) => match code {
                KeyCode::Enter if modifiers.is_empty() => {
                    if let Some((chat, _)) = self.list_state.selected.and_then(|i| state.chats.get_index(i)) {
                        return UiAction::ChatSelect(*chat);
                    }

                    return UiAction::Consumed;
                }
                KeyCode::Delete | KeyCode::Backspace if modifiers.is_empty() => {
                    if let Some((chat, _)) = self.list_state.selected.and_then(|i| state.chats.get_index(i)) {
                        self.chat_purge = Some(*chat);
                    }

                    return UiAction::Consumed;
                }
                _ => {}
            },
            _ => {}
        }

        UiAction::Unhandled
    }

    fn render(&mut self, state: &State, frame: &mut Frame, area: Rect, emit: &impl Fn(UiAction)) {
        let palette = state.theme().palette();

        if state.active_chat.is_some() {
            self.messenger_screen.render(state, frame, area, emit);
            return;
        }

        self.list_state.fix_selection(state.chats.len());

        if state.chats.is_empty() {
            PlaceholderWidget::dark_gray("no channels").render(area, frame.buffer_mut(), &palette);
            return;
        }

        let list_builder = ListBuilder::new(|context| {
            let (chat, ChatState { ids: message_ids, .. }) = state.chats.get_index(context.index).unwrap();
            let last_message = message_ids.iter().last().and_then(|id| state.messages.get(id));
            let last_message_node = last_message.and_then(|message| state.nodes.get(&message.from));
            let unread_messages_count = state.unread_messages_count_by_chat(*chat);

            let chat_type = match chat {
                crate::types::Chat::Channel(channel_key) => {
                    let channel = state.channels.get(channel_key).expect("should be Some");

                    match channel.role {
                        ChannelRole::Primary => "PRIMARY",
                        ChannelRole::Secondary => "SECONDARY",
                        ChannelRole::Disabled => "DISABLED",
                    }
                }
                crate::types::Chat::Direct(_) => "DIRECT",
            };

            let item = ChannelWidget {
                chat,
                chat_type,
                chat_name_spans: chat_to_spans(chat, state, &palette),
                last_message,
                last_message_node,
                unread_messages_count,
                is_last_message_node_my: last_message_node
                    .map(|node| state.is_my_node(node.key))
                    .unwrap_or(false),
                is_selected: context.is_selected,
            };

            (Themed::new(item, &palette), 4)
        });

        let list = ListView::new(list_builder, state.chats.len())
            .infinite_scrolling(false)
            .scrollbar(default_scrollbar(&palette));

        list.render(area, frame.buffer_mut(), &mut self.list_state);

        if let Some(chat_purge) = &self.chat_purge {
            PopupConfirmWidget::new(
                if chat_purge.is_direct() {
                    "Are you sure to delete the chat?"
                } else {
                    "Are you sure to clear the channel messages?"
                },
                "confirm",
                "cancel",
                40,
                Style::new().error(&palette),
            )
            .render(area, frame.buffer_mut(), &palette);
        }
    }
}

struct ChannelWidget<'a> {
    pub chat: &'a crate::types::Chat,
    pub chat_type: &'a str,
    pub chat_name_spans: Vec<Span<'a>>,
    pub last_message: Option<&'a Message>,
    pub last_message_node: Option<&'a Node>,
    pub unread_messages_count: usize,
    pub is_last_message_node_my: bool,
    pub is_selected: bool,
}

impl ThemedWidget for ChannelWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let area = Rect {
            x: area.x,
            y: area.y,
            width: area.width - 2,
            height: area.height,
        };

        let block = Block::bordered()
            .border_type(if self.is_selected {
                BorderType::Thick
            } else {
                BorderType::Plain
            })
            .border_style(if self.is_selected {
                Style::new().border_focused(palette)
            } else {
                Style::new().border(palette)
            })
            .padding(Padding::symmetric(1, 0));

        let block_area = block.inner(area);
        block.render(area, buf);

        let v = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).split(block_area);
        let v0_h = Layout::horizontal([Constraint::Fill(1), Constraint::Length(11)]).split(v[0]);
        let v1_h = Layout::horizontal([Constraint::Fill(1), Constraint::Length(17)]).split(v[1]);

        // first line
        let mut chat_name_line = Line::from(self.chat_name_spans);

        if self.unread_messages_count > 0 {
            chat_name_line.push_span(Span::from(" "));
            chat_name_line.push_span(Span::from(format!(" {} ", self.unread_messages_count)).badge_primary(palette));
        }

        chat_name_line.render(v0_h[0], buf);

        Line::from(self.chat_type)
            .accent(palette)
            .right_aligned()
            .render(v0_h[1], buf);

        // second line
        let message_style = if self.unread_messages_count > 0 {
            Style::new().foreground(palette)
        } else {
            Style::new().muted(palette)
        };

        let message_spans = match (self.chat, self.last_message_node, self.last_message) {
            (crate::types::Chat::Direct(_), _, Some(message)) => {
                vec![Span::from(message.text_oneline().strip_images()).style(message_style)]
            }
            (_, None, Some(message)) => {
                vec![
                    short_name_to_span(&UNKNOWN_NODE, false, palette),
                    Span::from(" "),
                    Span::from(message.text_oneline().strip_images()).style(message_style),
                ]
            }
            (_, Some(node), Some(message)) => {
                vec![
                    short_name_to_span(node, self.is_last_message_node_my, palette),
                    Span::from(" "),
                    Span::from(message.text_oneline().strip_images()).style(message_style),
                ]
            }
            (_, _, None) => {
                vec![]
            }
        };

        Line::from(message_spans).render(v1_h[0], buf);

        Line::from(if let Some(message) = self.last_message {
            Span::from(humanize_datetime(to_local(message.datetime))).style(message_style)
        } else {
            Span::from("no messages").muted(palette)
        })
        .right_aligned()
        .render(v1_h[1], buf);
    }
}
