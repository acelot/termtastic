use crate::ui::{
    logo::APP_LOGO_TEXT,
    prelude::*,
    screen::{Chat, Connection, Dashboard, Logs, Nodes, Packets, Settings},
};
use ratatui::layout::Layout as RatatuiLayout;
use std::ops::Sub;
use std::time::{Duration, Instant};
use strum::IntoEnumIterator;

pub const MIN_TERMINAL_SIZE: (u16, u16) = (70, 21);

pub struct Layout<'a> {
    chat_screen: Chat<'a>,
    nodes_screen: Nodes<'a>,
    dashboard_screen: Dashboard,
    settings_screen: Settings<'a>,
    connection_screen: Connection<'a>,
    packets_screen: Packets,
    logs_screen: Logs,
    logo: Text<'static>,
    nodeinfo_widget_state: NodeInfoWidgetState,
    last_esc_t: Instant,
    last_tab: Tab,
}

impl<'a> Layout<'a> {
    pub fn new() -> Self {
        Self {
            chat_screen: Chat::new(),
            nodes_screen: Nodes::new(),
            settings_screen: Settings::new(),
            connection_screen: Connection::new(),
            dashboard_screen: Dashboard::new(),
            packets_screen: Packets::new(),
            logs_screen: Logs::new(),
            logo: APP_LOGO_TEXT.clone(),
            nodeinfo_widget_state: NodeInfoWidgetState::default(),
            last_esc_t: Instant::now().sub(Duration::from_secs(1)),
            last_tab: Tab::default(),
        }
    }
}

impl<'a> Screen for Layout<'a> {
    fn get_hotkeys(&self, state: &State) -> Vec<Hotkey> {
        if let Some(node_key) = state.nodeinfo_key {
            return self.nodeinfo_widget_state.get_hotkeys((node_key, state).into());
        }

        match state.active_tab {
            Tab::Chat => self.chat_screen.get_hotkeys(state),
            Tab::Nodes => self.nodes_screen.get_hotkeys(state),
            Tab::Dashboard => self.dashboard_screen.get_hotkeys(state),
            Tab::Settings => self.settings_screen.get_hotkeys(state),
            Tab::Connection => self.connection_screen.get_hotkeys(state),
            Tab::Packets => self.packets_screen.get_hotkeys(state),
            Tab::Logs => self.logs_screen.get_hotkeys(state),
        }
    }

    fn handle_event(&mut self, state: &State, event: &Event) -> UiAction {
        if let Event::Key(KeyEvent {
            code: KeyCode::Char('c'),
            kind: KeyEventKind::Press,
            modifiers,
            ..
        }) = event
            && modifiers.contains(KeyModifiers::CONTROL)
        {
            return UiAction::Quit;
        }

        if let Some(node_key) = state.nodeinfo_key {
            return match self
                .nodeinfo_widget_state
                .handle_event((node_key, state).into(), event.clone())
            {
                NodeInfoWidgetAction::Consumed => UiAction::Consumed,
                NodeInfoWidgetAction::Unhandled => UiAction::Unhandled,
                NodeInfoWidgetAction::Close => UiAction::NodeInfoPopupClose,
                NodeInfoWidgetAction::ClipboardCopy(s) => UiAction::ClipboardCopy(s),
                NodeInfoWidgetAction::DirectChat => UiAction::DirectChat { node_key },
                NodeInfoWidgetAction::RequestNodeInfo => UiAction::RequestNodeInfo { node_key },
                NodeInfoWidgetAction::RequestPosition => UiAction::RequestPosition { node_key },
                NodeInfoWidgetAction::RequestTelemetry => UiAction::RequestTelemetry { node_key },
                NodeInfoWidgetAction::NodeDelete => UiAction::NodeDelete { node_key },
                NodeInfoWidgetAction::Traceroute => UiAction::Traceroute { node_key },
                NodeInfoWidgetAction::NodeToggleFavorite => UiAction::NodeToggleFavorite { node_key },
                NodeInfoWidgetAction::NodeToggleIgnored => UiAction::NodeToggleIgnored { node_key },
                NodeInfoWidgetAction::NodeToggleMuted => UiAction::NodeToggleMuted { node_key },
            };
        }

        let ui_action = match state.active_tab {
            Tab::Chat => self.chat_screen.handle_event(state, event),
            Tab::Nodes => self.nodes_screen.handle_event(state, event),
            Tab::Dashboard => self.dashboard_screen.handle_event(state, event),
            Tab::Settings => self.settings_screen.handle_event(state, event),
            Tab::Connection => self.connection_screen.handle_event(state, event),
            Tab::Packets => self.packets_screen.handle_event(state, event),
            Tab::Logs => self.logs_screen.handle_event(state, event),
        };

        if !matches!(ui_action, UiAction::Unhandled) {
            return ui_action;
        }

        match event {
            Event::Key(KeyEvent {
                code,
                kind: KeyEventKind::Press,
                modifiers,
                ..
            }) => match code {
                KeyCode::Tab if modifiers.is_empty() => {
                    return UiAction::TabSwitchToNext;
                }
                KeyCode::BackTab => {
                    return UiAction::TabSwitchToPrevious;
                }
                KeyCode::Esc if modifiers.is_empty() => {
                    let ui_action = if self.last_esc_t.elapsed() < Duration::from_millis(300) {
                        UiAction::Quit
                    } else {
                        UiAction::TryingToQuit
                    };

                    self.last_esc_t = Instant::now();

                    return ui_action;
                }
                _ => {}
            },
            _ => {}
        }

        UiAction::Unhandled
    }

    fn render(&mut self, state: &State, frame: &mut Frame, area: Rect, emit: &impl Fn(UiAction)) {
        let palette = state.theme().palette();
        let frame_area = frame.area();
        frame.buffer_mut().set_style(frame_area, palette.base_style());

        if area.width < MIN_TERMINAL_SIZE.0 || area.height < MIN_TERMINAL_SIZE.1 {
            TerminalSizeWidget::new(MIN_TERMINAL_SIZE).render(area, frame.buffer_mut(), &palette);
            return;
        }

        let container = Block::default().padding(Padding::new(
            if state.app_ui_config.is_left_padding_reduced {
                1
            } else {
                2
            },
            if state.app_ui_config.is_right_padding_reduced {
                1
            } else {
                2
            },
            if state.app_ui_config.is_top_padding_hidden {
                0
            } else {
                1
            },
            if state.app_ui_config.is_bottom_padding_hidden {
                0
            } else {
                1
            },
        ));

        let area = container.inner(frame.area());
        let hotkeys_widget = HotkeysWidget::new(self.get_hotkeys(state));

        let [header_area, _, tabs_area, _, content_area, hotkeys_area] = RatatuiLayout::vertical([
            Constraint::Length(1),                                            // header
            Constraint::Length(1),                                            // gap
            Constraint::Length(1),                                            // tabs
            Constraint::Length(1),                                            // gap
            Constraint::Fill(1),                                              // content
            Constraint::Length(hotkeys_widget.height(area, &palette) as u16), // hotkeys
        ])
        .areas(area);

        HeaderWidget::new(HeaderContext::from(state)).render(header_area, frame.buffer_mut(), &palette);

        TabsWidget::new(
            Tab::iter()
                .map(|t| match t {
                    Tab::Chat => (
                        t as usize,
                        format!(
                            "{}{}",
                            t,
                            if state.has_unread_messages() {
                                "*"
                            } else {
                                Default::default()
                            }
                        ),
                    ),
                    _ => (t as usize, t.to_string()),
                })
                .collect(),
            state.active_tab as usize,
        )
        .render(tabs_area, frame.buffer_mut(), &palette);

        if self.last_tab != state.active_tab {
            clear_area(content_area, frame.buffer_mut(), &palette);
            self.last_tab = state.active_tab;
        }

        match state.active_tab {
            Tab::Chat => self.chat_screen.render(state, frame, content_area, emit),
            Tab::Nodes => self.nodes_screen.render(state, frame, content_area, emit),
            Tab::Dashboard => self.dashboard_screen.render(state, frame, content_area, emit),
            Tab::Settings => self.settings_screen.render(state, frame, content_area, emit),
            Tab::Connection => self.connection_screen.render(state, frame, content_area, emit),
            Tab::Packets => self.packets_screen.render(state, frame, content_area, emit),
            Tab::Logs => self.logs_screen.render(state, frame, content_area, emit),
        }

        // hotkeys
        hotkeys_widget.render(hotkeys_area, frame.buffer_mut(), &palette);

        // node info popup
        if let Some(node_key) = state.nodeinfo_key {
            let popup_area = area.centered(Constraint::Length(60), Constraint::Length(17));

            clear_area(popup_area.outer(Margin::new(1, 0)), frame.buffer_mut(), &palette);

            NodeInfoWidget::new((node_key, state).into()).render(
                popup_area,
                frame.buffer_mut(),
                &mut self.nodeinfo_widget_state,
                &palette,
            );
        }

        // splash logo
        if state.splash_logo {
            let logo_popup_area = area.centered(
                Constraint::Length(self.logo.width() as u16),
                Constraint::Length(self.logo.height() as u16),
            );

            (&self.logo).render(logo_popup_area, frame.buffer_mut());
        }

        // toast
        if let Some(Toast { kind, text, .. }) = &state.toast {
            let toast_width = text.len() as u16 + 4;

            let toast_area = Rect {
                x: area.x + area.width / 2 - toast_width / 2,
                y: area.y + area.height - area.height / 6,
                width: toast_width,
                height: 3,
            };

            let (border_style, text_span) = match kind {
                ToastKind::Success => (Style::new().success(&palette), Span::from(text).success(&palette)),
                ToastKind::Normal => (Style::new().muted(&palette), Span::from(text).foreground(&palette)),
                ToastKind::Warning => (Style::new().muted(&palette), Span::from(text).warning(&palette)),
                ToastKind::Error => (Style::new().error(&palette), Span::from(text).error(&palette)),
            };

            let toast_block = Block::new()
                .borders(Borders::ALL)
                .border_type(BorderType::Thick)
                .border_style(border_style)
                .padding(Padding::symmetric(1, 0));

            let toast_block_area = toast_block.inner(toast_area);

            clear_area(toast_area.outer(Margin::new(1, 0)), frame.buffer_mut(), &palette);
            toast_block.render(toast_area, frame.buffer_mut());

            Paragraph::new(text_span)
                .centered()
                .render(toast_block_area, frame.buffer_mut());
        }

        apply_theme_colors(frame.area(), frame.buffer_mut(), &palette);
    }
}
