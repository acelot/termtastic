use tui_scrollview::{ScrollView, ScrollViewState, ScrollbarVisibility};

use crate::ui::prelude::*;

pub struct Dashboard {
    scroll_view_state: ScrollViewState,
    editor_state: Option<DashboardEditorState>,
}

impl Dashboard {
    pub fn new() -> Self {
        Self {
            scroll_view_state: ScrollViewState::default(),
            editor_state: None,
        }
    }
}

impl Screen for Dashboard {
    fn get_hotkeys(&self, _state: &State) -> Vec<Hotkey> {
        if let Some(editor_state) = &self.editor_state {
            return editor_state.get_hotkeys();
        }

        vec![
            Hotkey::new("↑↓".to_string(), "scroll".to_string()),
            Hotkey::new("e".to_string(), "edit layout".to_string()),
        ]
    }

    fn handle_event(&mut self, state: &State, event: &Event) -> UiAction {
        if self.editor_state.is_some() {
            let action = self.editor_state.as_mut().expect("should be Some").handle_event(event);

            return match action {
                DashboardEditorAction::Save(layout) => UiAction::DashboardLayoutSave(layout),
                DashboardEditorAction::Close => {
                    self.editor_state = None;
                    UiAction::Consumed
                }
                DashboardEditorAction::Consumed => UiAction::Consumed,
            };
        }

        match event {
            Event::Key(KeyEvent {
                code,
                kind: KeyEventKind::Press,
                modifiers,
                ..
            }) => match code {
                KeyCode::Up if modifiers.is_empty() => {
                    self.scroll_view_state.scroll_up();
                    return UiAction::Consumed;
                }
                KeyCode::Down if modifiers.is_empty() => {
                    self.scroll_view_state.scroll_down();
                    return UiAction::Consumed;
                }
                KeyCode::Home if modifiers.is_empty() => {
                    self.scroll_view_state.scroll_to_top();
                    return UiAction::Consumed;
                }
                KeyCode::End if modifiers.is_empty() => {
                    self.scroll_view_state.scroll_to_bottom();
                    return UiAction::Consumed;
                }
                KeyCode::Char('e') if modifiers.is_empty() => {
                    self.editor_state = Some(DashboardEditorState::new(state.dashboard_layout.clone()));
                    return UiAction::Consumed;
                }
                _ => {}
            },
            Event::Mouse(MouseEvent { kind, modifiers, .. }) => match kind {
                MouseEventKind::ScrollUp if modifiers.is_empty() => {
                    self.scroll_view_state.scroll_up();
                    return UiAction::Consumed;
                }
                MouseEventKind::ScrollDown if modifiers.is_empty() => {
                    self.scroll_view_state.scroll_down();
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
        let rows: Vec<u16> = state
            .dashboard_layout
            .rows
            .iter()
            .map(|r| r.height.clamp(MIN_ROW_HEIGHT, MAX_ROW_HEIGHT))
            .collect();

        if rows.is_empty() {
            PlaceholderWidget::dark_gray("empty dashboard, press <e> to edit").render(
                area,
                frame.buffer_mut(),
                &palette,
            );
        } else {
            let content_size = Size::new(area.width.saturating_sub(2), rows.iter().sum());

            let mut scroll_view = ScrollView::new(content_size)
                .horizontal_scrollbar_visibility(ScrollbarVisibility::Never)
                .vertical_scrollbar_symbols(DEFAULT_SCROLLBAR_SET)
                .vertical_scrollbar_style(Style::new().muted(&palette));

            let v = Layout::vertical(Constraint::from_lengths(rows)).split(Rect::new(
                0,
                0,
                content_size.width,
                content_size.height,
            ));

            for (i, row) in state.dashboard_layout.rows.iter().enumerate() {
                match &row.columns {
                    DashboardLayoutColumns::C111(c1, c2, c3) => {
                        let [a1, a2, a3] = Layout::horizontal(Constraint::from_fills([1, 1, 1])).areas(v[i]);
                        render_widget(c1.widget, state, &mut scroll_view, a1, &palette);
                        render_widget(c2.widget, state, &mut scroll_view, a2, &palette);
                        render_widget(c3.widget, state, &mut scroll_view, a3, &palette);
                    }
                    DashboardLayoutColumns::C12(c1, c2) => {
                        let [a1, a2] = Layout::horizontal(Constraint::from_fills([1, 2])).areas(v[i]);
                        render_widget(c1.widget, state, &mut scroll_view, a1, &palette);
                        render_widget(c2.widget, state, &mut scroll_view, a2, &palette);
                    }
                    DashboardLayoutColumns::C21(c1, c2) => {
                        let [a1, a2] = Layout::horizontal(Constraint::from_fills([2, 1])).areas(v[i]);
                        render_widget(c1.widget, state, &mut scroll_view, a1, &palette);
                        render_widget(c2.widget, state, &mut scroll_view, a2, &palette);
                    }
                    DashboardLayoutColumns::C3(c1) => {
                        render_widget(c1.widget, state, &mut scroll_view, v[i], &palette);
                    }
                }
            }

            let content_block = Block::new();
            let mut content_block_area = content_block.inner(area);
            content_block.render(area, frame.buffer_mut());

            scroll_view.render(content_block_area, frame.buffer_mut(), &mut self.scroll_view_state);

            if self.editor_state.is_some() {
                dim_area(&mut content_block_area, frame.buffer_mut());
            }
        }

        if let Some(editor_state) = self.editor_state.as_mut() {
            DashboardEditorWidget.render(area, frame.buffer_mut(), editor_state, &palette);
        }
    }
}

fn render_widget(widget: DashboardWidget, state: &State, scroll_view: &mut ScrollView, area: Rect, palette: &Palette) {
    match widget {
        DashboardWidget::Clock => scroll_view.render_widget(Themed::new(ClockWidget, palette), area),
        DashboardWidget::DeviceMetricsGraph => {
            scroll_view.render_widget(Themed::new(DeviceMetricsGraphWidget::new(state.into()), palette), area)
        }
        DashboardWidget::EnvironmentMetrics => {
            scroll_view.render_widget(Themed::new(EnvironmentMetricsWidget::new(state.into()), palette), area)
        }
        DashboardWidget::Empty => scroll_view.render_widget(
            Themed::new(
                PlaceholderWidget::new(Paragraph::new("<empty>").muted(palette).dim().centered()),
                palette,
            ),
            area,
        ),
        DashboardWidget::FarthestNode => {
            let data: NodeDistanceWidgetData = state.into();
            scroll_view.render_widget(
                Themed::new(
                    NodeDistanceWidget::new(NodeDistanceWidgetMode::Farthest, &data),
                    palette,
                ),
                area,
            );
        }
        DashboardWidget::HardwareDistribution => {
            let mut widget_state = HardwareDistributionWidgetState::default();
            scroll_view.render_stateful_widget(
                Themed::new(HardwareDistributionWidget::new(state.into()), palette),
                area,
                &mut widget_state,
            );
        }
        DashboardWidget::HopsDistribution => {
            let mut widget_state = HopsDistributionWidgetState::default();
            scroll_view.render_stateful_widget(
                Themed::new(HopsDistributionWidget::new(state.into()), palette),
                area,
                &mut widget_state,
            );
        }
        DashboardWidget::MyNode => {
            scroll_view.render_widget(Themed::new(MyNodeWidget::new(state.into()), palette), area)
        }
        DashboardWidget::NearestNode => {
            let data: NodeDistanceWidgetData = state.into();
            scroll_view.render_widget(
                Themed::new(NodeDistanceWidget::new(NodeDistanceWidgetMode::Nearest, &data), palette),
                area,
            );
        }
        DashboardWidget::OnlineNodes => {
            scroll_view.render_widget(Themed::new(OnlineNodesWidget::new(state.into()), palette), area)
        }
        DashboardWidget::RoleDistribution => {
            let mut widget_state = RoleDistributionWidgetState::default();
            scroll_view.render_stateful_widget(
                Themed::new(RoleDistributionWidget::new(state.into()), palette),
                area,
                &mut widget_state,
            )
        }
        DashboardWidget::Uptime => {
            scroll_view.render_widget(Themed::new(UptimeWidget::new(state.into()), palette), area)
        }
    }
}
