use crate::ui::theme::{Palette, ThemedStylize, ThemedWidget};

use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Padding},
};

use crate::{
    types::Node,
    ui::helpers::{hops_to_spans, last_heard_to_spans, node_labels, short_name_to_span},
};

pub struct NodeWidget<'a> {
    pub node: &'a Node,
    pub is_my_node: bool,
    pub is_selected: bool,
}

impl<'a> NodeWidget<'a> {
    pub fn height(&self) -> u16 {
        2
    }
}

impl<'a> ThemedWidget for NodeWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let area = Rect {
            x: area.x,
            y: area.y,
            width: area.width - 2,
            height: self.height(),
        };

        let block = Block::bordered()
            .borders(Borders::LEFT)
            .border_set(if self.is_selected {
                symbols::border::THICK
            } else {
                symbols::border::PLAIN
            })
            .border_style(if self.is_selected {
                Style::new().border_focused(palette)
            } else {
                Style::new().border(palette)
            })
            .padding(Padding::symmetric(1, 0));

        let block_area = block.inner(area);
        block.render(area, buf);

        let [first_row_area, second_row_area] =
            Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(block_area);

        let [node_name_area, hops_area, last_heard_area] =
            Layout::horizontal([Constraint::Fill(2), Constraint::Fill(1), Constraint::Fill(1)]).areas(first_row_area);

        let [hw_area, role_area, node_id_area] =
            Layout::horizontal([Constraint::Fill(2), Constraint::Fill(1), Constraint::Fill(1)]).areas(second_row_area);

        // first line
        Line::from(
            [
                Some(short_name_to_span(self.node, self.is_my_node, palette)),
                Some(Span::from(" ")),
                Some(Span::from(self.node.long_name())),
            ]
            .into_iter()
            .flatten()
            .chain(node_labels(self.node, palette))
            .collect::<Vec<Span<'_>>>(),
        )
        .render(node_name_area, buf);

        Line::from(hops_to_spans(self.node, self.is_my_node, palette)).render(hops_area, buf);

        Line::from(last_heard_to_spans(self.node, self.is_my_node, palette))
            .right_aligned()
            .render(last_heard_area, buf);

        // second line
        Line::from(vec![Span::from(self.node.hw_model()).accent(palette)]).render(hw_area, buf);

        Line::from(vec![Span::from(self.node.role()).muted(palette)]).render(role_area, buf);

        Line::from(vec![Span::from(self.node.id()).muted(palette)])
            .right_aligned()
            .render(node_id_area, buf);
    }
}
