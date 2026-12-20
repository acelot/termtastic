use crate::ui::prelude::*;

pub struct Nodes<'a> {
    list_state: ListState,
    filter_input: TextArea<'a>,
    is_filter_input_dirty: bool,
    is_filter_help_visible: bool,
    filter_help_scroll_state: ScrollbarState,
    is_emoji_selector_visible: bool,
    emoji_selector_state: EmojiSelectorState<'a>,
}

impl<'a> Nodes<'a> {
    pub fn new() -> Self {
        let mut filter_input = TextArea::default();
        filter_input.set_placeholder_text("nodes filter...");
        filter_input.set_cursor_line_style(Style::default());

        Self {
            list_state: ListState::default(),
            filter_input,
            is_filter_input_dirty: false,
            is_filter_help_visible: false,
            filter_help_scroll_state: ScrollbarState::default(),
            is_emoji_selector_visible: false,
            emoji_selector_state: EmojiSelectorState::new(),
        }
    }

    fn render_filter_help(&mut self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let popup_area = area.centered(Constraint::Length(54), Constraint::Length(16));

        let popup_block = Block::bordered()
            .border_type(BorderType::Thick)
            .padding(Padding::symmetric(2, 1))
            .title(" help ");

        let popup_block_area = popup_block.inner(popup_area);

        clear_area(popup_area.outer(Margin::new(1, 0)), buf, palette);
        popup_block.render(popup_area, buf);

        let h = Layout::horizontal([Constraint::Fill(1), Constraint::Length(1), Constraint::Length(1)])
            .split(popup_block_area);

        let paragraph = Paragraph::new(vec![
            Line::from(vec![
                Span::from("The nodes filter can accept one or more "),
                Span::from("space-separated").bold(),
                Span::from(" tokens. All tokens are applied using the logical "),
                Span::from("AND").bold().primary(palette),
                Span::from(" operator. Special tokens begin with the "),
                Span::from("$").accent(palette),
                Span::from(" symbol; a\u{00A0}list of them is provided below:"),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::from("$online     ").accent(palette),
                Span::from("show only online nodes"),
            ]),
            Line::from(vec![
                Span::from("$offline    ").accent(palette),
                Span::from("show only offline nodes"),
            ]),
            Line::from(vec![
                Span::from("$direct     ").accent(palette),
                Span::from("show only direct nodes"),
            ]),
            Line::from(vec![
                Span::from("$remote     ").accent(palette),
                Span::from("show only nodes with hops > 0"),
            ]),
            Line::from(vec![
                Span::from("$hops").accent(palette),
                Span::from("X      ").info(palette),
                Span::from("show only nodes with hops == "),
                Span::from("X").info(palette),
            ]),
            Line::from(vec![
                Span::from("$favorite   ").accent(palette),
                Span::from("show only favorite nodes"),
            ]),
            Line::from(vec![
                Span::from("$ignored    ").accent(palette),
                Span::from("show only ignored nodes"),
            ]),
            Line::from(vec![
                Span::from("$muted      ").accent(palette),
                Span::from("show only muted nodes"),
            ]),
            Line::from(vec![
                Span::from("$known      ").accent(palette),
                Span::from("show only nodes with NodeInfo"),
            ]),
            Line::from(vec![
                Span::from("$unknown    ").accent(palette),
                Span::from("show only unknown nodes"),
            ]),
            Line::from(vec![
                Span::from("$traceroute ").accent(palette),
                Span::from("show only nodes with traceroute"),
            ]),
            Line::from(vec![
                Span::from("$telemetry  ").accent(palette),
                Span::from("show only nodes with telemetry"),
            ]),
            Line::from(vec![
                Span::from("$position   ").accent(palette),
                Span::from("show only nodes with position"),
            ]),
        ])
        .wrap(Wrap { trim: false })
        .scroll((self.filter_help_scroll_state.get_position() as u16, 0));

        let paragraph_lines = paragraph.line_count(h[0].width);
        self.filter_help_scroll_state = self
            .filter_help_scroll_state
            .content_length(paragraph_lines.saturating_sub(popup_block_area.height as usize) + 1);

        paragraph.render(h[0], buf);

        default_scrollbar(palette).render(h[2], buf, &mut self.filter_help_scroll_state);
    }
}

impl<'a> Screen for Nodes<'a> {
    fn get_hotkeys(&self, state: &State) -> Vec<Hotkey> {
        if self.is_emoji_selector_visible {
            return [
                Some(Hotkey::new("↑↓", "scroll")),
                self.emoji_selector_state
                    .is_selected()
                    .then_some(Hotkey::new("enter", "insert")),
                Some(Hotkey::new("esc", "close")),
            ]
            .into_iter()
            .flatten()
            .collect();
        }

        if self.is_filter_help_visible {
            return vec![Hotkey::new("↑↓", "scroll"), Hotkey::new("esc", "close")];
        }

        let is_node_selected = self.list_state.selected.is_some();

        [
            (!state.nodes_view.is_empty()).then_some(Hotkey::new("↑↓", "scroll")),
            is_node_selected.then_some(Hotkey::new("enter", "info").alt("F4")),
            Some(Hotkey::new("F1", "help")),
            is_node_selected.then_some(Hotkey::new("F2", "direct")),
            Some(Hotkey::new("F5", "emoji")),
            Some(Hotkey::new("F6", "sort")),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn handle_event(&mut self, state: &State, event: &Event) -> UiAction {
        if self.is_emoji_selector_visible {
            match self.emoji_selector_state.handle_event(event.clone()) {
                EmojiSelectorWidgetEvent::EmojiSubmitted(emoji) => {
                    self.filter_input.insert_str(emoji.as_str());
                    self.is_emoji_selector_visible = false;

                    return UiAction::NodesFilterChange {
                        query: self.filter_input.lines()[0].clone(),
                    };
                }
                EmojiSelectorWidgetEvent::CloseRequested => {
                    self.is_emoji_selector_visible = false;

                    return UiAction::Consumed;
                }
                EmojiSelectorWidgetEvent::Consumed => return UiAction::Consumed,
                EmojiSelectorWidgetEvent::Unhandled => {}
            }
        }

        if self.is_filter_help_visible {
            match event {
                Event::Key(KeyEvent {
                    code,
                    kind: KeyEventKind::Press,
                    modifiers,
                    ..
                }) if modifiers.is_empty() => match code {
                    KeyCode::Esc => {
                        self.is_filter_help_visible = false;
                        return UiAction::Consumed;
                    }
                    KeyCode::Up => {
                        self.filter_help_scroll_state.prev();
                        return UiAction::Consumed;
                    }
                    KeyCode::Down => {
                        self.filter_help_scroll_state.next();
                        return UiAction::Consumed;
                    }
                    _ => {}
                },
                Event::Mouse(MouseEvent { kind, .. }) => match kind {
                    MouseEventKind::ScrollUp => {
                        self.filter_help_scroll_state.prev();
                        return UiAction::Consumed;
                    }
                    MouseEventKind::ScrollDown => {
                        self.filter_help_scroll_state.next();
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
            .handle_navigation_events(event, Some(state.nodes_view.len()))
        {
            return UiAction::Consumed;
        }

        match event {
            Event::Key(KeyEvent {
                code,
                kind: KeyEventKind::Press,
                modifiers,
                ..
            }) => match code {
                KeyCode::F(1) if modifiers.is_empty() => {
                    self.is_filter_help_visible = true;
                    return UiAction::Consumed;
                }
                KeyCode::F(4) | KeyCode::Enter if modifiers.is_empty() => {
                    if let Some(node_key) = self.list_state.selected.and_then(|index| state.nodes_view.get(index)) {
                        return UiAction::NodeInfoPopupOpen { node_key: *node_key };
                    }

                    return UiAction::Consumed;
                }
                KeyCode::F(5) if modifiers.is_empty() => {
                    self.is_emoji_selector_visible = true;
                    return UiAction::Consumed;
                }
                KeyCode::F(6) if modifiers.contains(KeyModifiers::SHIFT) => {
                    return UiAction::NodesSortByPrev;
                }
                KeyCode::F(6) if modifiers.is_empty() => {
                    return UiAction::NodesSortByNext;
                }
                KeyCode::F(2) if modifiers.is_empty() => {
                    if let Some(node_key) = self.list_state.selected.and_then(|index| state.nodes_view.get(index)) {
                        return UiAction::DirectChat { node_key: *node_key };
                    }

                    return UiAction::Consumed;
                }
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Esc | KeyCode::F(12) => {
                    // capture these events to prevent handling them by input widget
                    return UiAction::Unhandled;
                }
                _ => {}
            },
            Event::Paste(text) => {
                self.filter_input.insert_str(text);

                return UiAction::NodesFilterChange {
                    query: self.filter_input.lines()[0].clone(),
                };
            }
            _ => {}
        }

        if self.filter_input.input(event.clone()) {
            self.is_filter_input_dirty = true;

            UiAction::NodesFilterChange {
                query: self.filter_input.lines()[0].clone(),
            }
        } else {
            UiAction::Consumed
        }
    }

    fn render(&mut self, state: &State, frame: &mut Frame, area: Rect, _emit: &impl Fn(UiAction)) {
        let palette = state.theme().palette();

        if self
            .list_state
            .selected
            .map(|i| i >= state.nodes_view.len())
            .unwrap_or(false)
        {
            self.list_state.selected = None;
        }

        if !self.is_filter_input_dirty {
            self.filter_input.clear();
            self.filter_input.insert_str(&state.nodes_filter);
            self.is_filter_input_dirty = true;
        }

        self.list_state.fix_selection(state.nodes_view.len());

        let [list_area, filter_area] = Layout::vertical([Constraint::Fill(1), Constraint::Length(3)]).areas(area);

        let is_nodes_compact_mode = state.app_ui_config.nodes_compact_mode;

        let is_popup_visible =
            state.nodeinfo_key.is_some() || self.is_filter_help_visible || self.is_emoji_selector_visible;

        if !state.nodes_view.is_empty() {
            let list_builder = ListBuilder::new(|context| {
                let node = &state.nodes[&state.nodes_view[context.index]];

                let item = if is_nodes_compact_mode {
                    NodeListItem::Compact(CompactNodeWidget {
                        node,
                        is_my_node: state.is_my_node(node.key),
                        is_selected: context.is_selected,
                    })
                } else {
                    NodeListItem::Full(NodeWidget {
                        node,
                        is_my_node: state.is_my_node(node.key),
                        is_selected: context.is_selected,
                    })
                };

                let height = item.height();

                (Themed::new(item, &palette), height)
            });

            let list = ListView::new(list_builder, state.nodes_view.len())
                .gap_size(if is_nodes_compact_mode { 0 } else { 1 })
                .infinite_scrolling(false)
                .scrollbar(default_scrollbar(&palette))
                .add_modifier(if is_popup_visible {
                    Modifier::DIM
                } else {
                    Modifier::empty()
                });

            list.render(list_area, frame.buffer_mut(), &mut self.list_state);
        } else {
            PlaceholderWidget::dark_gray(if state.nodes.is_empty() {
                "no nodes"
            } else {
                "no nodes found"
            })
            .render(list_area, frame.buffer_mut(), &palette);
        }

        let count_filtered = state.nodes_view.len().to_string();
        let count_total = state.nodes.len().to_string();

        let [filter_input_area, filter_count_area, filter_sort_area] = Layout::horizontal([
            Constraint::Fill(3),
            Constraint::Max(count_filtered.len() as u16 + count_total.len() as u16 + 5),
            Constraint::Fill(2),
        ])
        .areas(filter_area);

        let filter_block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().muted(&palette))
            .padding(Padding::symmetric(1, 0))
            .add_modifier(if is_popup_visible {
                Modifier::DIM
            } else {
                Modifier::empty()
            });

        let filter_block_area = filter_block.inner(filter_input_area);
        filter_block.render(filter_input_area, frame.buffer_mut());

        self.filter_input.set_placeholder_style(Style::new().muted(&palette));
        self.filter_input.render(filter_block_area, frame.buffer_mut());

        let count_block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().muted(&palette))
            .padding(Padding::symmetric(1, 0))
            .add_modifier(if is_popup_visible {
                Modifier::DIM
            } else {
                Modifier::empty()
            });

        let count_block_area = count_block.inner(filter_count_area);
        count_block.render(filter_count_area, frame.buffer_mut());

        Line::from(vec![
            Span::from(count_filtered),
            Span::from("/").dim(),
            Span::from(count_total),
        ])
        .centered()
        .render(count_block_area, frame.buffer_mut());

        let sort_block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().accent(&palette))
            .padding(Padding::symmetric(1, 0))
            .add_modifier(if is_popup_visible {
                Modifier::DIM
            } else {
                Modifier::empty()
            });

        let sort_block_area = sort_block.inner(filter_sort_area);
        sort_block.render(filter_sort_area, frame.buffer_mut());

        Line::from(Span::from(state.nodes_sort_by.to_string()).accent(&palette))
            .centered()
            .render(sort_block_area, frame.buffer_mut());

        // filter help popup
        if self.is_filter_help_visible {
            self.render_filter_help(list_area, frame.buffer_mut(), &palette);
        }

        // emoji selector
        if self.is_emoji_selector_visible {
            let popup_area = list_area.centered(Constraint::Length(40), Constraint::Length(14));

            clear_area(popup_area.outer(Margin::new(1, 0)), frame.buffer_mut(), &palette);

            EmojiSelectorWidget::new().render(popup_area, frame.buffer_mut(), &mut self.emoji_selector_state, &palette);
        }
    }
}

enum NodeListItem<'a> {
    Full(NodeWidget<'a>),
    Compact(CompactNodeWidget<'a>),
}

impl NodeListItem<'_> {
    fn height(&self) -> u16 {
        match self {
            Self::Full(widget) => widget.height(),
            Self::Compact(widget) => widget.height(),
        }
    }
}

impl ThemedWidget for NodeListItem<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        match self {
            Self::Full(widget) => widget.render(area, buf, palette),
            Self::Compact(widget) => widget.render(area, buf, palette),
        }
    }
}
