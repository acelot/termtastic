use crate::ui::helpers::clear_area;
use crate::ui::theme::ThemedStatefulWidget;
use crate::ui::theme::{Palette, ThemedStylize};

use std::marker::PhantomData;

use crossterm::event::Event;
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Padding, StatefulWidget, Widget},
};
use tui_widget_list::{ListBuilder, ListState, ListView};

use crate::ui::helpers::ListStateExt;
use crate::{
    types::{FormEnumVariant, FormValue},
    ui::helpers::default_scrollbar,
};

const MAX_VISIBLE_DROPDOWN_ITEMS: usize = 8;

pub struct PopupDropdownState<'a> {
    title: &'a str,
    variants: &'a Vec<FormEnumVariant>,
    selected_variant: Option<FormValue>,
    list_state: ListState,
}

impl<'a> PopupDropdownState<'a> {
    pub fn new(title: &'a str, variants: &'a Vec<FormEnumVariant>, selected_variant: Option<FormValue>) -> Self {
        Self {
            title,
            variants,
            selected_variant,
            list_state: ListState::default(),
        }
    }

    pub fn get_value(&self) -> Option<&FormValue> {
        if let Some(index) = self.list_state.selected {
            return Some(&self.variants[index].value);
        }

        None
    }

    pub fn handle_event(&mut self, event: Event) -> bool {
        self.list_state
            .handle_navigation_events(&event, Some(self.variants.len()))
    }
}

pub struct PopupDropdownWidget<'a> {
    width: u16,
    _marker: PhantomData<&'a ()>,
}

impl<'a> PopupDropdownWidget<'a> {
    pub fn new(width: u16) -> Self {
        Self {
            width,
            _marker: PhantomData,
        }
    }
}

impl<'a> ThemedStatefulWidget for PopupDropdownWidget<'a> {
    type State = PopupDropdownState<'a>;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State, palette: &Palette) {
        let height = state.variants.len().min(MAX_VISIBLE_DROPDOWN_ITEMS) as u16 + 2;
        let popup_area = area.centered(Constraint::Length(self.width), Constraint::Length(height));

        let popup_block = Block::bordered()
            .border_type(BorderType::Thick)
            .padding(Padding::symmetric(1, 0))
            .title(format!(" {} ", state.title.trim()));

        let popup_block_area = popup_block.inner(popup_area);

        clear_area(popup_area.outer(Margin::new(1, 0)), buf, palette);
        popup_block.render(popup_area, buf);

        if state.list_state.selected.is_none() && !state.variants.is_empty() {
            state.list_state.select(Some(
                state
                    .selected_variant
                    .as_ref()
                    .and_then(|s| state.variants.iter().position(|v| &v.value == s))
                    .unwrap_or(0),
            ));
        }

        let list_builder = ListBuilder::new(|context| {
            let variant = state.variants.get(context.index).unwrap();

            let item = Line::from(Span::from(variant.title.clone())).patch_style(if context.is_selected {
                Style::new().selection(palette)
            } else {
                Style::new()
            });

            (item, 1)
        });

        let list = ListView::new(list_builder, state.variants.len())
            .infinite_scrolling(false)
            .scrollbar(default_scrollbar(palette));

        list.render(popup_block_area, buf, &mut state.list_state);
    }
}
