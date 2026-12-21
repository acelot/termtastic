use tracing::Level;

use crate::ui::prelude::*;

pub struct Logs {
    list_state: ListState,
    follow: bool,
    selected_id: Option<u64>,
    popup_record: Option<LogRecord>,
    popup_scroll_state: ScrollbarState,
}

impl Logs {
    pub fn new() -> Self {
        Self {
            list_state: ListState::default(),
            follow: true,
            selected_id: None,
            popup_record: None,
            popup_scroll_state: ScrollbarState::default(),
        }
    }

    fn sync_selection(&mut self, state: &State) {
        if self.follow {
            self.selected_id = state.logs.back().map(|r| r.id);
        }

        self.list_state.selected = self
            .selected_id
            .and_then(|id| state.logs.iter().position(|r| r.id == id));
    }
}

impl Screen for Logs {
    fn get_hotkeys(&self, state: &State) -> Vec<Hotkey> {
        if self.popup_record.is_some() {
            return vec![
                Hotkey::new("↑↓".to_string(), "scroll".to_string()),
                Hotkey::new("c".to_string(), "copy".to_string()),
                Hotkey::new("esc".to_string(), "close".to_string()),
            ];
        }

        let has_logs = !state.logs.is_empty();
        let is_list_selected = self.list_state.selected.is_some();

        [
            has_logs.then_some(Hotkey::new("↑↓".to_string(), "scroll".to_string())),
            is_list_selected.then_some(Hotkey::new("enter".to_string(), "expand".to_string())),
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
                        self.popup_scroll_state.prev();
                        return UiAction::Consumed;
                    }
                    KeyCode::Down => {
                        self.popup_scroll_state.next();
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
                        self.popup_scroll_state.prev();
                        return UiAction::Consumed;
                    }
                    MouseEventKind::ScrollDown => {
                        self.popup_scroll_state.next();
                        return UiAction::Consumed;
                    }
                    _ => {}
                },
                _ => {}
            }

            return UiAction::Unhandled;
        }

        if self.list_state.handle_navigation_events(event, Some(state.logs.len())) {
            if let Some(index) = self.list_state.selected {
                if let Some(record) = state.logs.get(index) {
                    self.selected_id = Some(record.id);
                    self.follow = index == state.logs.len() - 1;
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
                        self.popup_record = Some(state.logs[i].clone());
                        self.popup_scroll_state.first();
                    }

                    return UiAction::Consumed;
                }
                KeyCode::Char('c')
                    if modifiers.is_empty()
                        && let Some(i) = self.list_state.selected =>
                {
                    return UiAction::ClipboardCopy(state.logs[i].clone().into());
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

        let v = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).split(area);

        if !state.logs.is_empty() {
            let list_builder = ListBuilder::new(|context| {
                let item = LogRecordWidget {
                    paragraph: get_record_paragraph(
                        &state.logs[context.index],
                        context.is_selected,
                        false,
                        false,
                        &palette,
                    ),
                };

                (Themed::new(item, &palette), 1)
            });

            let list = ListView::new(list_builder, state.logs.len())
                .scrollbar(default_scrollbar(&palette))
                .infinite_scrolling(false)
                .add_modifier(if self.popup_record.is_some() {
                    Modifier::DIM
                } else {
                    Modifier::empty()
                });

            list.render(v[0], frame.buffer_mut(), &mut self.list_state);
        } else {
            PlaceholderWidget::dark_gray("no logs yet").render(v[0], frame.buffer_mut(), &palette);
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

            let paragraph = get_record_paragraph(record, false, true, true, &palette);
            let paragraph_lines = paragraph.line_count(popup_block_area.width - 2);
            self.popup_scroll_state = self
                .popup_scroll_state
                .content_length(paragraph_lines.saturating_sub(popup_block_area.height as usize) + 1);

            ThemedStatefulWidget::render(
                LogRecordWidget { paragraph },
                popup_block_area,
                frame.buffer_mut(),
                &mut self.popup_scroll_state,
                &palette,
            );
        }
    }
}

struct LogRecordWidget<'a> {
    pub paragraph: Paragraph<'a>,
}

impl ThemedWidget for LogRecordWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, _palette: &Palette) {
        let area = Rect::new(area.x, area.y, area.width - 2, area.height);
        self.paragraph.render(area, buf);
    }
}

impl ThemedStatefulWidget for LogRecordWidget<'_> {
    type State = ScrollbarState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State, palette: &Palette) {
        let h = Layout::horizontal([Constraint::Fill(1), Constraint::Length(1), Constraint::Length(1)]).split(area);

        self.paragraph
            .scroll((state.get_position() as u16, 0))
            .render(h[0], buf);

        default_scrollbar(palette).render(h[2], buf, state);
    }
}

fn get_record_paragraph<'a>(
    record: &'a LogRecord,
    is_selected: bool,
    with_source: bool,
    wrap: bool,
    palette: &Palette,
) -> Paragraph<'a> {
    Paragraph::new(Line::from(
        vec![
            Some(Span::from(to_local(record.datetime).strftime("%H:%M:%S").to_string()).muted(palette)),
            Some(
                Span::from(format!("{:^7}", record.level.to_string())).style(match record.level {
                    Level::TRACE | Level::DEBUG => Style::default().success(palette),
                    Level::INFO => Style::default().primary(palette),
                    Level::WARN => Style::default().warning(palette),
                    Level::ERROR => Style::default().error(palette),
                }),
            ),
            with_source.then_some(format!("[{}]", record.source).accent(palette)),
            with_source.then_some(Span::from(" ")),
            Some(Span::from(&record.message)),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<Span<'_>>>(),
    ))
    .add_modifier(if is_selected {
        Modifier::REVERSED
    } else {
        Modifier::empty()
    })
    .wrap(Wrap { trim: !wrap })
}
