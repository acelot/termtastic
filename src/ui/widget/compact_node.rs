use crate::ui::theme::{Palette, ThemedStylize, ThemedWidget};

use ratatui::{prelude::*, widgets::Block};

use crate::{
    types::Node,
    ui::helpers::{hops_to_spans, last_heard_to_spans, node_labels, short_name_to_span},
};

pub struct CompactNodeWidget<'a> {
    pub node: &'a Node,
    pub is_my_node: bool,
    pub is_selected: bool,
}

impl<'a> CompactNodeWidget<'a> {
    pub fn height(&self) -> u16 {
        1
    }
}

impl<'a> ThemedWidget for CompactNodeWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let area = Rect {
            x: area.x,
            y: area.y,
            width: area.width - 2,
            height: self.height(),
        };

        let block = Block::new().add_modifier(if self.is_selected {
            Modifier::REVERSED
        } else {
            Modifier::empty()
        });

        let block_area = block.inner(area);
        block.render(area, buf);

        let screen_m = area.width >= 80;
        let screen_l = area.width >= 100;

        let [
            node_name_area,
            _,
            hw_area,
            _,
            role_area,
            _,
            hops_area,
            _,
            node_id_area,
            _,
            last_heard_area,
        ] = Layout::horizontal([
            Constraint::Fill(3), // node name
            Constraint::Length(2),
            Constraint::Fill(if screen_l { 2 } else { 0 }), // hw
            Constraint::Length(2),
            Constraint::Length(13), // role
            Constraint::Length(2),
            Constraint::Length(9), // hops
            Constraint::Length(2),
            Constraint::Length(if screen_m { 9 } else { 0 }), // node ID
            Constraint::Length(2),
            Constraint::Length(8), // last heard
        ])
        .areas(block_area);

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

        Line::from(vec![Span::from(self.node.hw_model()).accent(palette)]).render(hw_area, buf);
        Line::from(vec![Span::from(self.node.role()).muted(palette)]).render(role_area, buf);
        Line::from(hops_to_spans(self.node, self.is_my_node, palette)).render(hops_area, buf);

        Line::from(vec![Span::from(self.node.id()).muted(palette)]).render(node_id_area, buf);

        Line::from(last_heard_to_spans(self.node, self.is_my_node, palette))
            .right_aligned()
            .render(last_heard_area, buf);
    }
}
