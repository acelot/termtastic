use std::{fmt::Write, sync::LazyLock};

use jiff::Timestamp;
use meshtastic::protobufs::mesh_packet::TransportMechanism;
use regex::Regex;
use tui_scrollview::{ScrollView, ScrollViewState, ScrollbarVisibility};

use crate::{meshtastic::types::MeshPacketVariant, ui::prelude::*};

const ROW_CONSTRAINTS: [Constraint; 11] = [
    Constraint::Length(5), // transport
    Constraint::Length(2),
    Constraint::Length(6), // from
    Constraint::Length(2),
    Constraint::Length(9), // to
    Constraint::Length(2),
    Constraint::Length(12), // portnum
    Constraint::Length(2),
    Constraint::Fill(3), // content
    Constraint::Length(2),
    Constraint::Length(8), // time
];

static FOUR_SPACE_INDENT_REGEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^( {4})+").unwrap());

pub struct Packets {
    list_state: ListState,
    follow: bool,
    selected_id: Option<u64>,
    popup_record: Option<MeshPacketLogRecord>,
    popup_scroll_view_state: ScrollViewState,
}

impl Packets {
    pub fn new() -> Self {
        Self {
            list_state: ListState::default(),
            follow: true,
            selected_id: None,
            popup_record: None,
            popup_scroll_view_state: ScrollViewState::default(),
        }
    }

    fn sync_selection(&mut self, state: &State) {
        if self.follow {
            self.selected_id = state.mesh_packets_log.back().map(|r| r.id);
        }

        self.list_state.selected = self
            .selected_id
            .and_then(|id| state.mesh_packets_log.iter().position(|r| r.id == id));
    }
}

impl Screen for Packets {
    fn get_hotkeys(&self, state: &State) -> Vec<Hotkey> {
        if self.popup_record.is_some() {
            return vec![
                Hotkey::new("↑↓".to_string(), "scroll".to_string()),
                Hotkey::new("c".to_string(), "copy".to_string()),
                Hotkey::new("esc".to_string(), "close".to_string()),
            ];
        }

        let has_logs = !state.mesh_packets_log.is_empty();
        let is_list_selected = self.list_state.selected.is_some();

        [
            has_logs.then_some(Hotkey::new("↑↓".to_string(), "scroll".to_string())),
            is_list_selected.then_some(Hotkey::new("enter".to_string(), "expand".to_string())),
            is_list_selected.then_some(Hotkey::new("F4".to_string(), "node info".to_string())),
            is_list_selected.then_some(Hotkey::new("c".to_string(), "copy".to_string())),
            has_logs.then_some(Hotkey::new("home".to_string(), "to top".to_string())),
            has_logs.then_some(Hotkey::new("end".to_string(), "to bottom".to_string())),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn handle_event(&mut self, state: &State, event: &Event) -> UiAction {
        self.sync_selection(state);

        if let Some(record) = &self.popup_record {
            match event {
                Event::Key(KeyEvent {
                    code,
                    kind: KeyEventKind::Press,
                    modifiers,
                    ..
                }) if modifiers.is_empty() => match code {
                    KeyCode::Up => {
                        self.popup_scroll_view_state.scroll_up();
                        return UiAction::Consumed;
                    }
                    KeyCode::Down => {
                        self.popup_scroll_view_state.scroll_down();
                        return UiAction::Consumed;
                    }
                    KeyCode::Home => {
                        self.popup_scroll_view_state.scroll_to_top();
                        return UiAction::Consumed;
                    }
                    KeyCode::End => {
                        self.popup_scroll_view_state.scroll_to_bottom();
                        return UiAction::Consumed;
                    }
                    KeyCode::Char('c') => {
                        return UiAction::ClipboardCopy(record.clone().into());
                    }
                    KeyCode::Esc => {
                        self.popup_record = None;
                        return UiAction::Consumed;
                    }
                    _ => {}
                },
                Event::Mouse(MouseEvent { kind, .. }) => match kind {
                    MouseEventKind::ScrollUp => {
                        self.popup_scroll_view_state.scroll_up();
                        return UiAction::Consumed;
                    }
                    MouseEventKind::ScrollDown => {
                        self.popup_scroll_view_state.scroll_down();
                        return UiAction::Consumed;
                    }
                    _ => {}
                },
                _ => {}
            }

            return UiAction::Unhandled;
        }

        if self
            .list_state
            .handle_navigation_events(event, Some(state.mesh_packets_log.len()))
        {
            if let Some(index) = self.list_state.selected {
                if let Some(record) = state.mesh_packets_log.get(index) {
                    self.selected_id = Some(record.id);
                    self.follow = index == state.mesh_packets_log.len() - 1;
                } else {
                    self.sync_selection(state);
                }
            }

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
                    if let Some(i) = self.list_state.selected {
                        self.popup_record = Some(state.mesh_packets_log[i].clone());
                        self.popup_scroll_view_state.scroll_to_top();
                    }

                    return UiAction::Consumed;
                }
                KeyCode::Char('c')
                    if modifiers.is_empty()
                        && let Some(i) = self.list_state.selected =>
                {
                    return UiAction::ClipboardCopy(state.mesh_packets_log[i].clone().into());
                }
                KeyCode::F(4) if modifiers.is_empty() => {
                    if let Some(node_key) = self
                        .list_state
                        .selected
                        .map(|i| state.mesh_packets_log[i].clone())
                        .map(|record| record.mesh_packet.packet.from)
                    {
                        return UiAction::NodeInfoPopupOpen { node_key };
                    }

                    return UiAction::Consumed;
                }
                _ => {}
            },
            _ => {}
        }

        UiAction::Unhandled
    }

    fn render(&mut self, state: &State, frame: &mut Frame, area: Rect, _emit: &impl Fn(UiAction)) {
        let palette = state.theme().palette();
        self.sync_selection(state);

        let is_any_popup_visible = self.popup_record.is_some() || state.nodeinfo_key.is_some();

        let [header_area, list_area, _] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(area);

        let [
            header_transport_area,
            _,
            header_from_area,
            _,
            header_to_area,
            _,
            header_port_area,
            _,
            header_payload_area,
            _,
            header_time_area,
        ] = Layout::horizontal(ROW_CONSTRAINTS)
            .areas(header_area.resize(Size::new(header_area.width - 2, header_area.height)));

        Span::from("TRANS")
            .accent(&palette)
            .render(header_transport_area, frame.buffer_mut());

        Span::from("FROM")
            .accent(&palette)
            .render(header_from_area, frame.buffer_mut());

        Span::from("TO")
            .accent(&palette)
            .render(header_to_area, frame.buffer_mut());

        Span::from("PORTNUM")
            .accent(&palette)
            .render(header_port_area, frame.buffer_mut());

        Span::from("PAYLOAD")
            .accent(&palette)
            .render(header_payload_area, frame.buffer_mut());

        Line::from(Span::from("TIME").accent(&palette))
            .right_aligned()
            .render(header_time_area, frame.buffer_mut());

        let my_node_key = state.my_node_key;

        if !state.mesh_packets_log.is_empty() {
            let list_builder = ListBuilder::new(|context| {
                let record = &state.mesh_packets_log[context.index];
                let from = state.nodes.get(&record.mesh_packet.packet.from);
                let to = state.nodes.get(&record.mesh_packet.packet.to);

                let item = MeshPacketLogRecordWidget {
                    record,
                    from,
                    to,
                    my_node_key,
                    is_selected: context.is_selected,
                };

                (Themed::new(item, &palette), 1)
            });

            let list = ListView::new(list_builder, state.mesh_packets_log.len())
                .scrollbar(default_scrollbar(&palette))
                .infinite_scrolling(false)
                .add_modifier(if is_any_popup_visible {
                    Modifier::DIM
                } else {
                    Modifier::empty()
                });

            list.render(list_area, frame.buffer_mut(), &mut self.list_state);
        } else {
            PlaceholderWidget::dark_gray("no packets to show").render(list_area, frame.buffer_mut(), &palette);
        }

        if let Some(record) = &self.popup_record {
            let popup_area = Rect {
                x: area.x,
                y: area.y + area.height / 4,
                width: area.width,
                height: area.height - area.height / 4,
            };

            let popup_block = Block::new()
                .title(" expanded view ")
                .borders(Borders::ALL)
                .border_type(BorderType::Thick)
                .border_style(Style::new().foreground(&palette))
                .padding(Padding::symmetric(1, 0));

            let popup_block_area = popup_block.inner(popup_area);

            clear_area(popup_area.outer(Margin::new(1, 0)), frame.buffer_mut(), &palette);
            popup_block.render(popup_area, frame.buffer_mut());

            let [popup_header_area, popup_content_area] =
                Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(popup_block_area);

            let [popup_header_packet_area, _, popup_header_payload_area, _] = Layout::horizontal([
                Constraint::Fill(1),
                Constraint::Length(2),
                Constraint::Fill(1),
                Constraint::Length(2),
            ])
            .areas(popup_header_area);

            Span::from("PACKET")
                .accent(&palette)
                .render(popup_header_packet_area, frame.buffer_mut());

            Span::from("PAYLOAD")
                .accent(&palette)
                .render(popup_header_payload_area, frame.buffer_mut());

            let payload = match &record.mesh_packet.variant {
                MeshPacketVariant::Decoded { app, .. } => FOUR_SPACE_INDENT_REGEX
                    .replace_all(&format!("{:#?}", app), |caps: &regex::Captures| {
                        "  ".repeat(caps[0].len() / 4)
                    })
                    .into_owned(),
                MeshPacketVariant::Undecoded { data, error } => format!("UNDECODED: {}\n\n{:#?}", error, data),
                MeshPacketVariant::Encrypted { data } => bytes_to_spaced_hex(data.as_slice()),
                MeshPacketVariant::Empty => "<no data>".to_owned(),
            };

            let packet_text = format!("{:#?}", record.mesh_packet.packet);

            let packet_paragraph = Paragraph::new(
                FOUR_SPACE_INDENT_REGEX
                    .replace_all(&packet_text, |caps: &regex::Captures| "  ".repeat(caps[0].len() / 4)),
            )
            .wrap(Wrap { trim: false });
            let packet_paragraph_lines = packet_paragraph.line_count(popup_content_area.width - 2);

            let payload_paragraph = Paragraph::new(payload).wrap(Wrap { trim: false });
            let payload_paragraph_lines = payload_paragraph.line_count(popup_content_area.width - 2);

            let content_size = Size::new(
                popup_content_area.width,
                payload_paragraph_lines.max(packet_paragraph_lines) as u16,
            );

            let [scrollview_packet_area, _, scrollview_payload_area, _] = Layout::horizontal([
                Constraint::Fill(1),
                Constraint::Length(2),
                Constraint::Fill(1),
                Constraint::Length(2),
            ])
            .areas(Rect::new(0, 0, content_size.width, content_size.height));

            let mut scroll_view = ScrollView::new(content_size)
                .horizontal_scrollbar_visibility(ScrollbarVisibility::Never)
                .vertical_scrollbar_symbols(DEFAULT_SCROLLBAR_SET)
                .vertical_scrollbar_style(Style::new().muted(&palette));

            scroll_view.render_widget(packet_paragraph, scrollview_packet_area);
            scroll_view.render_widget(payload_paragraph, scrollview_payload_area);

            scroll_view.render(
                popup_content_area,
                frame.buffer_mut(),
                &mut self.popup_scroll_view_state,
            );
        }
    }
}

struct MeshPacketLogRecordWidget<'a> {
    pub record: &'a MeshPacketLogRecord,
    pub from: Option<&'a Node>,
    pub to: Option<&'a Node>,
    pub my_node_key: Option<u32>,
    pub is_selected: bool,
}

impl ThemedWidget for MeshPacketLogRecordWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let area = area.resize(Size::new(area.width - 2, area.height));

        let block = Block::new().add_modifier(if self.is_selected {
            Modifier::REVERSED
        } else {
            Modifier::empty()
        });

        let block_area = block.inner(area);
        block.render(area, buf);

        let [
            transport_area,
            _,
            from_area,
            _,
            to_area,
            _,
            port_area,
            _,
            payload_area,
            _,
            time_area,
        ] = Layout::horizontal(ROW_CONSTRAINTS).areas(block_area);

        let (transport, transport_style) = match self.record.mesh_packet.packet.transport_mechanism() {
            TransportMechanism::TransportApi => ("API", None),
            TransportMechanism::TransportInternal => ("INT", Some(Style::new().dim())),
            TransportMechanism::TransportLora => ("LORA", None),
            TransportMechanism::TransportLoraAlt1 => ("LORA1", None),
            TransportMechanism::TransportLoraAlt2 => ("LORA2", None),
            TransportMechanism::TransportLoraAlt3 => ("LORA3", None),
            TransportMechanism::TransportMqtt => ("MQTT", Some(Style::new().info(palette))),
            TransportMechanism::TransportUnicastUdp => ("UCAST", None),
            TransportMechanism::TransportMulticastUdp => ("MCAST", None),
        };

        let mut transport_span = Span::from(transport);

        if let Some(style) = transport_style {
            transport_span = transport_span.style(style);
        }

        transport_span.render(transport_area, buf);

        if let Some(from_node) = self.from {
            short_name_to_span(from_node, Some(from_node.key) == self.my_node_key, palette).render(from_area, buf);
        } else {
            Span::from("UNKNOWN").dim().render(from_area, buf);
        }

        if let Some(to_node) = self.to {
            short_name_to_span(to_node, Some(to_node.key) == self.my_node_key, palette).render(to_area, buf);
        } else {
            Span::from("BROADCAST").success(palette).render(to_area, buf);
        }

        match &self.record.mesh_packet.variant {
            MeshPacketVariant::Decoded { data, app } => {
                Span::from(data.portnum().as_str_name().replace("_APP", ""))
                    .primary(palette)
                    .render(port_area, buf);

                Span::from(format!("{:?}", app)).render(payload_area, buf);
            }
            MeshPacketVariant::Undecoded { data, error } => {
                Span::from(data.portnum().as_str_name().replace("_APP", ""))
                    .primary(palette)
                    .render(port_area, buf);

                Line::from(vec![
                    Span::from("UNDECODED:").error(palette),
                    Span::from(" "),
                    Span::from(error),
                ])
                .render(payload_area, buf);
            }
            MeshPacketVariant::Encrypted { data } => {
                Span::from("ENCRYPTED").warning(palette).render(port_area, buf);

                Span::from(bytes_to_spaced_hex(data.as_slice()))
                    .dim()
                    .render(payload_area, buf);
            }
            MeshPacketVariant::Empty => {
                Span::from("EMPTY").dim().render(port_area, buf);
                Span::from("<no data>").dim().render(payload_area, buf);
            }
        }

        let timestamp = timestamp_to_datetime(self.record.mesh_packet.packet.rx_time).unwrap_or_else(Timestamp::now);

        Line::from(to_local(timestamp).strftime("%H:%M:%S").to_string())
            .dim()
            .right_aligned()
            .render(time_area, buf);
    }
}

fn bytes_to_spaced_hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 3);

    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            output.push(' ');
        }

        write!(output, "{:02x}", b).unwrap();
    }

    output
}
