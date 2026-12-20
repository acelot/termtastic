use crate::ui::theme::{Palette, ThemedStylize, ThemedWidget};

use itertools::Itertools;
use jiff::Timestamp;
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Padding, Widget},
};

use crate::{
    types::{DeliveryState, Traceroute, TracerouteState},
    ui::helpers::{delivery_state_to_span, hops_to_spans, humanize_time_delta, humanize_uptime},
};

pub struct TracerouteWidget<'a> {
    pub item: &'a Traceroute,
    pub is_selected: bool,
}

impl ThemedWidget for TracerouteWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let area = Rect::new(area.x, area.y, area.width, 2);

        let block = Block::new()
            .padding(Padding::new(1, 3, 0, 0))
            .borders(Borders::LEFT)
            .border_type(if self.is_selected {
                BorderType::Thick
            } else {
                BorderType::Plain
            })
            .border_style(if self.is_selected {
                Style::new().border_focused(palette)
            } else {
                Style::new().border(palette)
            });

        let block_area = block.inner(area);
        block.render(area, buf);

        let v = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).split(block_area);
        let v0_h = Layout::horizontal([Constraint::Fill(4), Constraint::Length(1), Constraint::Fill(1)]).split(v[0]);
        let v1_h = Layout::horizontal([
            Constraint::Fill(2),
            Constraint::Length(1),
            Constraint::Fill(2),
            Constraint::Length(1),
            Constraint::Fill(1),
        ])
        .split(v[1]);

        // state
        (match &self.item.state {
            TracerouteState::Started => Span::from("pending...").warning(palette),
            TracerouteState::RoutingError => delivery_state_to_span(
                Some(&DeliveryState::RoutingError(
                    self.item.routing_error.expect("should be Some"),
                )),
                palette,
            ),
            TracerouteState::TimedOut => Span::from("timed out").muted(palette),
            TracerouteState::Finished => Span::from("finished").success(palette),
        })
        .add_modifier(if self.is_selected {
            Modifier::BOLD
        } else {
            Modifier::empty()
        })
        .render(v0_h[0], buf);

        // date
        Line::from(humanize_time_delta(
            Timestamp::now().duration_since(self.item.datetime),
            palette,
        ))
        .right_aligned()
        .render(v0_h[2], buf);

        // towards
        Line::from(
            vec![Span::from("twrd ").muted(palette)]
                .into_iter()
                .chain(if !self.item.route_towards.is_empty() {
                    hops_to_spans(&self.item.route_towards, false, palette)
                } else {
                    vec![Span::from("no data").muted(palette).dim()]
                })
                .collect_vec(),
        )
        .render(v1_h[0], buf);

        // back
        Line::from(
            vec![Span::from("back ").muted(palette)]
                .into_iter()
                .chain(if !self.item.route_back.is_empty() {
                    hops_to_spans(&self.item.route_back, false, palette)
                } else {
                    vec![Span::from("no data").muted(palette).dim()]
                })
                .collect_vec(),
        )
        .render(v1_h[2], buf);

        // time
        Line::from(vec![
            Span::from("rtt ").muted(palette),
            Span::from(humanize_uptime(if self.item.state == TracerouteState::Started {
                Timestamp::now().duration_since(self.item.datetime).as_secs().max(0) as u32
            } else {
                self.item.duration.as_secs() as u32
            })),
        ])
        .right_aligned()
        .render(v1_h[4], buf);
    }
}
