use crate::ui::helpers::clear_area;
use crate::ui::theme::{Palette, ThemedStylize};
use crate::ui::theme::{Themed, ThemedStatefulWidget, ThemedWidget};

use std::sync::LazyLock;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Padding, Paragraph, StatefulWidget},
};
use tui_widget_list::{ListBuilder, ListState, ListView};

use crate::{
    types::{
        DashboardLayout, DashboardLayoutCell, DashboardLayoutColumns, DashboardLayoutRow, DashboardWidget,
        FormEnumVariant, FormValue, Hotkey,
    },
    ui::{
        helpers::default_scrollbar,
        widget::{PlaceholderWidget, PopupDropdownState, PopupDropdownWidget},
    },
};
use strum::IntoEnumIterator;

pub const MIN_ROW_HEIGHT: u16 = 6;
pub const MAX_ROW_HEIGHT: u16 = 14;

static DASHBOARD_WIDGET_VARIANTS: LazyLock<Vec<FormEnumVariant>> = LazyLock::new(|| {
    DashboardWidget::iter()
        .enumerate()
        .map(|(index, widget)| FormEnumVariant::new(widget.to_string(), FormValue::UnsignedInt32(index as u32)))
        .collect()
});

#[derive(Debug, Clone)]
pub enum DashboardEditorAction {
    Consumed,
    Save(DashboardLayout),
    Close,
}

pub struct DashboardEditorState {
    layout: DashboardLayout,
    original: DashboardLayout,
    selected_row: usize,
    selected_cell: usize,
    list_state: ListState,
    widget_dropdown: Option<PopupDropdownState<'static>>,
}

impl DashboardEditorState {
    pub fn new(layout: DashboardLayout) -> Self {
        Self {
            original: layout.clone(),
            layout,
            selected_row: 0,
            selected_cell: 0,
            list_state: ListState::default(),
            widget_dropdown: None,
        }
    }

    pub fn is_changed(&self) -> bool {
        self.layout != self.original
    }

    pub fn has_rows(&self) -> bool {
        !self.layout.rows.is_empty()
    }

    pub fn get_hotkeys(&self) -> Vec<Hotkey> {
        if self.widget_dropdown.is_some() {
            return [
                Some(Hotkey::new("↑↓", "scroll")),
                Some(Hotkey::new("enter", "select")),
                Some(Hotkey::new("esc", "cancel")),
            ]
            .into_iter()
            .flatten()
            .collect();
        }

        let has_rows = self.has_rows();

        [
            has_rows.then_some(Hotkey::new("↑↓", "navigate").alt("←→")),
            has_rows.then_some(Hotkey::new("enter", "widget")),
            Some(Hotkey::new("a", "row above")),
            Some(Hotkey::new("b", "row below")),
            has_rows.then_some(Hotkey::new("c", "columns")),
            has_rows.then_some(Hotkey::new("+", "height").alt("-")),
            has_rows.then_some(Hotkey::new("del", "delete row")),
            (!has_rows).then_some(Hotkey::new("d", "default")),
            self.is_changed().then_some(Hotkey::new("s", "save")),
            self.is_changed().then_some(Hotkey::new("r", "reset")),
            Some(Hotkey::new("esc", "close")),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub fn handle_event(&mut self, event: &Event) -> DashboardEditorAction {
        let Event::Key(KeyEvent {
            code,
            kind: KeyEventKind::Press,
            modifiers,
            ..
        }) = event
        else {
            return DashboardEditorAction::Consumed;
        };

        if !modifiers.difference(KeyModifiers::SHIFT).is_empty() {
            return DashboardEditorAction::Consumed;
        }

        if self.widget_dropdown.is_some() {
            self.handle_widget_dropdown_event(event);
            return DashboardEditorAction::Consumed;
        }

        match code {
            KeyCode::Esc => return DashboardEditorAction::Close,
            KeyCode::Up => {
                self.selected_row = self.selected_row.saturating_sub(1);
                self.clamp_selection();
            }
            KeyCode::Down => {
                if self.selected_row + 1 < self.layout.rows.len() {
                    self.selected_row += 1;
                }
                self.clamp_selection();
            }
            KeyCode::Home => {
                self.selected_row = 0;
                self.clamp_selection();
            }
            KeyCode::End => {
                self.selected_row = self.layout.rows.len().saturating_sub(1);
                self.clamp_selection();
            }
            KeyCode::Left => {
                self.selected_cell = self.selected_cell.saturating_sub(1);
            }
            KeyCode::Right => {
                if let Some(row) = self.layout.rows.get(self.selected_row) {
                    self.selected_cell = (self.selected_cell + 1).min(row.columns.cell_count() - 1);
                }
            }
            KeyCode::Enter => self.open_widget_dropdown(),
            KeyCode::Char('+') | KeyCode::Char('=') => self.change_height(1),
            KeyCode::Char('-') | KeyCode::Char('_') => self.change_height(-1),
            KeyCode::Char('c') => self.cycle_columns(),
            KeyCode::Char('a') => self.add_row(true),
            KeyCode::Char('b') => self.add_row(false),
            KeyCode::Delete | KeyCode::Backspace => self.delete_row(),
            KeyCode::Char('s') => {
                self.original = self.layout.clone();
                return DashboardEditorAction::Save(self.layout.clone());
            }
            KeyCode::Char('r') => self.reset(),
            KeyCode::Char('d') if !self.has_rows() => {
                self.layout = DashboardLayout::default();
            }
            _ => {}
        }

        DashboardEditorAction::Consumed
    }

    fn handle_widget_dropdown_event(&mut self, event: &Event) {
        let Event::Key(KeyEvent {
            code,
            kind: KeyEventKind::Press,
            modifiers,
            ..
        }) = event
        else {
            if let Some(dropdown) = self.widget_dropdown.as_mut() {
                dropdown.handle_event(event.clone());
            }

            return;
        };

        if !modifiers.difference(KeyModifiers::SHIFT).is_empty() {
            return;
        }

        match code {
            KeyCode::Esc => {
                self.widget_dropdown = None;
            }
            KeyCode::Enter => {
                let widget = self
                    .widget_dropdown
                    .as_ref()
                    .and_then(|dropdown| dropdown.get_value())
                    .and_then(|value| match value {
                        FormValue::UnsignedInt32(index) => DashboardWidget::iter().nth(*index as usize),
                        _ => None,
                    });

                if let Some(widget) = widget
                    && let Some(cell) = self
                        .layout
                        .rows
                        .get_mut(self.selected_row)
                        .and_then(|row| row.columns.cell_mut(self.selected_cell))
                {
                    cell.widget = widget;
                }

                self.widget_dropdown = None;
            }
            _ => {
                if let Some(dropdown) = self.widget_dropdown.as_mut() {
                    dropdown.handle_event(event.clone());
                }
            }
        }
    }

    fn open_widget_dropdown(&mut self) {
        let Some(cell) = self
            .layout
            .rows
            .get(self.selected_row)
            .and_then(|row| row.columns.cell(self.selected_cell))
        else {
            return;
        };

        let index = DashboardWidget::iter()
            .position(|widget| widget == cell.widget)
            .unwrap_or(0);

        self.widget_dropdown = Some(PopupDropdownState::new(
            "select widget",
            &DASHBOARD_WIDGET_VARIANTS,
            Some(FormValue::UnsignedInt32(index as u32)),
        ));
    }

    fn clamp_selection(&mut self) {
        if self.layout.rows.is_empty() {
            self.selected_row = 0;
            self.selected_cell = 0;
            return;
        }

        self.selected_row = self.selected_row.min(self.layout.rows.len() - 1);
        let cell_count = self.layout.rows[self.selected_row].columns.cell_count();
        self.selected_cell = self.selected_cell.min(cell_count.saturating_sub(1));
    }

    fn change_height(&mut self, delta: i16) {
        if let Some(row) = self.layout.rows.get_mut(self.selected_row) {
            row.height = (row.height as i16 + delta).clamp(MIN_ROW_HEIGHT as i16, MAX_ROW_HEIGHT as i16) as u16;
        }
    }

    fn cycle_columns(&mut self) {
        if let Some(row) = self.layout.rows.get_mut(self.selected_row) {
            row.columns = next_columns(&row.columns);
        }

        self.clamp_selection();
    }

    fn add_row(&mut self, above: bool) {
        let row = DashboardLayoutRow {
            height: MIN_ROW_HEIGHT,
            columns: DashboardLayoutColumns::C3(DashboardLayoutCell {
                widget: DashboardWidget::Empty,
            }),
        };

        let index = if self.layout.rows.is_empty() {
            0
        } else {
            (if above {
                self.selected_row
            } else {
                self.selected_row + 1
            })
            .min(self.layout.rows.len())
        };

        self.layout.rows.insert(index, row);
        self.selected_row = index;
        self.selected_cell = 0;
    }

    fn delete_row(&mut self) {
        if self.selected_row < self.layout.rows.len() {
            self.layout.rows.remove(self.selected_row);
        }

        self.clamp_selection();
    }

    fn reset(&mut self) {
        self.layout = self.original.clone();
        self.clamp_selection();
    }
}

fn next_columns(columns: &DashboardLayoutColumns) -> DashboardLayoutColumns {
    let cell = |index: usize| {
        columns.cell(index).cloned().unwrap_or(DashboardLayoutCell {
            widget: DashboardWidget::Empty,
        })
    };

    let empty = || DashboardLayoutCell {
        widget: DashboardWidget::Empty,
    };

    match columns {
        DashboardLayoutColumns::C111(..) => DashboardLayoutColumns::C12(cell(0), cell(1)),
        DashboardLayoutColumns::C12(..) => DashboardLayoutColumns::C21(cell(0), cell(1)),
        DashboardLayoutColumns::C21(..) => DashboardLayoutColumns::C3(cell(0)),
        DashboardLayoutColumns::C3(..) => DashboardLayoutColumns::C111(cell(0), empty(), empty()),
    }
}

pub struct DashboardEditorWidget;

impl ThemedStatefulWidget for DashboardEditorWidget {
    type State = DashboardEditorState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State, palette: &Palette) {
        let popup_area = area.centered(Constraint::Max(80), Constraint::Max(20));

        let popup_block = Block::bordered()
            .border_type(BorderType::Thick)
            .padding(Padding::symmetric(1, 0))
            .title(Line::from(
                [
                    Some(Span::from(" dashboard editor ")),
                    state
                        .is_changed()
                        .then_some(Span::from("* press <s> to save ").info(palette)),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<Span<'_>>>(),
            ));

        let popup_block_area = popup_block.inner(popup_area);

        clear_area(popup_area.outer(Margin::new(1, 0)), buf, palette);
        popup_block.render(popup_area, buf);

        let rows = &state.layout.rows;

        if rows.is_empty() {
            PlaceholderWidget::new(
                Paragraph::new(vec![
                    Line::from(" NO ROWS ").badge_muted(palette),
                    Line::from(""),
                    Line::from("press <a> to add a new one").muted(palette),
                    Line::from("OR").muted(palette).dim(),
                    Line::from("press <d> to reset to default").muted(palette),
                ])
                .centered(),
            )
            .render(area, buf, palette);

            return;
        }

        if state.list_state.selected != Some(state.selected_row) {
            state.list_state.select(Some(state.selected_row));
        }

        let selected_cell = state.selected_cell;

        let list_builder = ListBuilder::new(|context| {
            let widget = DashboardEditorRowWidget {
                row_number: context.index + 1,
                row: &rows[context.index],
                is_selected_row: context.is_selected,
                selected_cell,
            };

            (Themed::new(widget, palette), 3)
        });

        let list = ListView::new(list_builder, rows.len())
            .infinite_scrolling(false)
            .scrollbar(default_scrollbar(palette));

        list.render(popup_block_area, buf, &mut state.list_state);

        if let Some(dropdown) = state.widget_dropdown.as_mut() {
            PopupDropdownWidget::new(30).render(popup_block_area, buf, dropdown, palette);
        }
    }
}

struct DashboardEditorRowWidget<'a> {
    row_number: usize,
    row: &'a DashboardLayoutRow,
    is_selected_row: bool,
    selected_cell: usize,
}

impl ThemedWidget for DashboardEditorRowWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let [row_number_area, _, cells_area, _, height_area, _] = Layout::horizontal([
            Constraint::Length(4),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
            Constraint::Length(6),
            Constraint::Length(2),
        ])
        .areas(area);

        let weights: Vec<u16> = match &self.row.columns {
            DashboardLayoutColumns::C111(..) => vec![1, 1, 1],
            DashboardLayoutColumns::C12(..) => vec![1, 2],
            DashboardLayoutColumns::C21(..) => vec![2, 1],
            DashboardLayoutColumns::C3(..) => vec![1],
        };

        let row_number_block = Block::new().padding(Padding::symmetric(0, 1));
        let row_number_block_area = row_number_block.inner(row_number_area);
        row_number_block.render(row_number_area, buf);

        Line::from(
            Span::from(format!(" {:02} ", self.row_number)).style(if self.is_selected_row {
                Style::new().badge_accent(palette)
            } else {
                Style::new().accent(palette)
            }),
        )
        .right_aligned()
        .render(row_number_block_area, buf);

        let cell_areas = Layout::horizontal(Constraint::from_fills(weights)).split(cells_area);
        let cell_count = self.row.columns.cell_count();

        for index in 0..cell_count {
            let Some(cell) = self.row.columns.cell(index) else {
                continue;
            };

            let is_selected_cell = self.is_selected_row && index == self.selected_cell;

            let border_style = match (cell.widget, is_selected_cell) {
                (DashboardWidget::Empty, false) => Style::new().muted(palette).dim(),
                (DashboardWidget::Empty, true) => Style::new().warning(palette),
                (_, true) => Style::new().warning(palette),
                (_, false) => Style::new().muted(palette),
            };

            let cell_block = Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(border_style);

            let cell_area = cell_areas[index];
            let cell_block_area = cell_block.inner(cell_area);

            cell_block.render(cell_area, buf);

            let text_style = match (cell.widget, is_selected_cell) {
                (DashboardWidget::Empty, false) => Style::new().muted(palette).dim(),
                (DashboardWidget::Empty, true) => Style::new().muted(palette),
                (_, true) => Style::new().warning(palette).bold(),
                (_, false) => Style::new(),
            };

            Line::from(cell.widget.to_string())
                .centered()
                .style(text_style)
                .render(cell_block_area, buf);
        }

        let height_block = Block::new().padding(Padding::symmetric(0, 1));
        let height_block_area = height_block.inner(height_area);
        height_block.render(height_area, buf);

        Line::from(
            Span::from(format!(" H:{:02} ", self.row.height)).style(if self.is_selected_row {
                Style::new().badge_success(palette)
            } else {
                Style::new().success(palette)
            }),
        )
        .render(height_block_area, buf);
    }
}
