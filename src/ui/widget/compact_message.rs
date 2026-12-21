use crate::ui::theme::{Palette, ThemedStylize, ThemedWidget};

use jiff::Timestamp;
use ratatui::{
    layout::*,
    prelude::*,
    text::{Line, Span, ToSpan},
    widgets::{Paragraph, Widget, Wrap},
};
use tracing_unwrap::OptionExt;
use uuid::Uuid;

use crate::{
    state::State,
    types::{Message, Node, UNKNOWN_NODE},
    ui::helpers::{
        StringExt, delivery_state_to_span, hops_to_spans, humanize_datetime, reactions_to_line,
        short_name_to_span_compact, to_local,
    },
};

const HOPS_LINE_MIN_WIDTH: usize = 9;
const HOPS_LINE_MAX_WIDTH: usize = 16;

pub struct CompactMessageWidget<'a> {
    data: CompactMessageWidgetData<'a>,
    datetime_line: Line<'a>,
}

impl<'a> CompactMessageWidget<'a> {
    pub fn new(data: CompactMessageWidgetData<'a>) -> Self {
        let datetime_line = get_datetime_line(data.message.datetime);

        Self { data, datetime_line }
    }

    pub fn height(&self, width: u16, palette: &Palette) -> u16 {
        let message_paragraph = get_text_paragraph(
            self.data.message,
            self.data.replying_node,
            &self.data.reactions,
            self.data.is_selected,
            self.data.is_highlighted,
            palette,
        );
        let hops_line = get_hops_line(self.data.message, self.data.is_my_node, palette);

        message_paragraph.line_count(
            width
                .saturating_sub(4 + 1 + 1 + 3)
                .saturating_sub(hops_line.width().clamp(HOPS_LINE_MIN_WIDTH, HOPS_LINE_MAX_WIDTH) as u16)
                .saturating_sub(self.datetime_line.width() as u16),
        ) as u16
    }
}

impl<'a> ThemedWidget for CompactMessageWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let height = self.height(area.width, palette);
        let message_paragraph = get_text_paragraph(
            self.data.message,
            self.data.replying_node,
            &self.data.reactions,
            self.data.is_selected,
            self.data.is_highlighted,
            palette,
        );
        let hops_line = get_hops_line(self.data.message, self.data.is_my_node, palette);

        let area = Rect {
            x: area.x,
            y: area.y,
            width: area.width - 2,
            height,
        };

        let [node_area, _, message_area, _, hops_area, gap_area, datetime_area] = Layout::horizontal([
            Constraint::Length(4), // node
            Constraint::Length(1),
            Constraint::Fill(1), // message
            Constraint::Length(1),
            Constraint::Length(hops_line.width().clamp(HOPS_LINE_MIN_WIDTH, HOPS_LINE_MAX_WIDTH) as u16),
            Constraint::Length(3),
            Constraint::Length(self.datetime_line.width() as u16),
        ])
        .areas(area);

        short_name_to_span_compact(self.data.node, self.data.is_my_node, palette)
            .add_modifier(if self.data.is_selected {
                Modifier::REVERSED
            } else {
                Modifier::empty()
            })
            .render(node_area, buf);

        message_paragraph.render(message_area, buf);
        hops_line.render(hops_area, buf);
        Span::from(" · ").muted(palette).render(gap_area, buf);
        self.datetime_line.muted(palette).render(datetime_area, buf);
    }
}

pub struct CompactMessageWidgetData<'a> {
    node: &'a Node,
    message: &'a Message,
    reactions: Vec<&'a Message>,
    replying_node: Option<&'a Node>,
    is_my_node: bool,
    is_selected: bool,
    is_highlighted: bool,
}

impl<'a> CompactMessageWidgetData<'a> {
    pub fn new(message_id: Uuid, state: &'a State) -> Self {
        let message = state.messages.get(&message_id).expect_or_log("message should exist");

        let reactions: Vec<&Message> = message
            .reactions
            .iter()
            .filter_map(|message_id| state.messages.get(message_id))
            .collect();

        let replying_node = if !message.reply_id.is_nil() {
            state
                .messages
                .get(&message.reply_id)
                .map(|m| state.nodes.get(&m.from).unwrap_or(&UNKNOWN_NODE))
        } else {
            None
        };

        let node = state.nodes.get(&message.from).unwrap_or(&UNKNOWN_NODE);

        Self {
            node,
            message,
            reactions,
            replying_node,
            is_my_node: state.is_my_node(node.key),
            is_selected: false,
            is_highlighted: false,
        }
    }

    pub fn selected(mut self, value: bool) -> Self {
        self.is_selected = value;
        self
    }

    pub fn highlighted(mut self, value: bool) -> Self {
        self.is_highlighted = value;
        self
    }
}

fn get_text_paragraph<'a>(
    message: &'a Message,
    replying_node: Option<&'a Node>,
    reactions: &Vec<&'a Message>,
    is_selected: bool,
    is_highlighted: bool,
    palette: &Palette,
) -> Paragraph<'a> {
    let mut spans: Vec<Span<'_>> = Vec::new();

    if let Some(rep_node) = replying_node {
        let span = Span::from(format!("@{}", rep_node.short_name()));
        spans.push(if is_highlighted {
            span.selection_changed(palette)
        } else if is_selected {
            span.selection(palette)
        } else {
            span.accent(palette)
        });

        spans.push(" ".to_span());
    }

    let mut is_first = true;

    for line in message.text.strip_images().to_hyperlinked_lines(palette) {
        if !is_first {
            spans.push(Span::from("⏎").muted(palette));
        }

        is_first = false;

        spans.extend(line.spans);
    }

    let mut lines = vec![Line::from(spans)];

    if !reactions.is_empty() {
        lines.push(reactions_to_line(reactions, palette));
    }

    Paragraph::new(lines)
        .style(if is_highlighted {
            Style::new().selection_changed(palette)
        } else if is_selected {
            Style::new().selection(palette)
        } else {
            Style::default()
        })
        .wrap(Wrap { trim: false })
}

fn get_hops_line<'a>(message: &'a Message, is_my_node: bool, palette: &Palette) -> Line<'a> {
    if is_my_node {
        Line::from(delivery_state_to_span(message.delivery_state.as_ref(), palette))
    } else {
        Line::from(hops_to_spans(message, is_my_node, palette))
    }
}

fn get_datetime_line<'a>(datetime: Timestamp) -> Line<'a> {
    Line::from(humanize_datetime(to_local(datetime)))
}
