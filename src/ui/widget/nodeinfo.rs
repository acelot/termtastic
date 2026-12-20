use crate::ui::theme::{Palette, ThemedStylize};
use crate::ui::theme::{Themed, ThemedStatefulWidget, ThemedWidget};

use std::collections::HashMap;
use std::iter;

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, MouseEvent, MouseEventKind};
use itertools::Itertools;
use ratatui::{
    prelude::*,
    text::ToSpan,
    widgets::{Block, BorderType, Padding},
};
use strum::{Display, EnumCount, EnumIter, FromRepr, IntoEnumIterator};
use tui_widget_list::{ListBuilder, ListState, ListView};

use crate::ui::{
    helpers::{
        Base64EncoderExt, ListStateExt, default_scrollbar, hops_to_spans, humanize_uptime, last_heard_to_spans,
        node_labels, short_name_to_span,
    },
    widget::{
        ColumnsWidget, InfoWidget, PlaceholderWidget, PopupConfirmWidget, PositionPopupWidget,
        PositionPopupWidgetState, PositionWidget, TabsWidget, TelemetryItemWidget, TraceroutePopupWidget,
        TraceroutePopupWidgetState, TracerouteWidget,
    },
};
use crate::{
    state::State,
    types::{Hotkey, Node, NodePosition, TelemetryItem, Traceroute, TracerouteItem, TracerouteState, UNKNOWN_NODE},
};

#[derive(Debug, Default, Clone, Copy, PartialEq, FromRepr, Display, EnumIter, EnumCount)]
enum NodeInfoTab {
    #[default]
    #[strum(to_string = "info")]
    Info,
    #[strum(to_string = "traceroutes")]
    Traceroutes,
    #[strum(to_string = "position")]
    Position,
    #[strum(to_string = "telemetry")]
    Telemetry,
}

impl NodeInfoTab {
    pub fn prev(self) -> Self {
        let current_index: usize = self as usize;
        let (previous_index, overflowed) = current_index.overflowing_sub(1);

        Self::from_repr(if overflowed {
            NodeInfoTab::COUNT - 1
        } else {
            previous_index
        })
        .unwrap_or(self)
    }

    pub fn next(self) -> Self {
        let current_index = self as usize;
        let next_index = current_index.saturating_add(1);

        Self::from_repr(if next_index > NodeInfoTab::COUNT - 1 {
            0
        } else {
            next_index
        })
        .unwrap_or(self)
    }
}

#[allow(clippy::enum_variant_names)]
pub enum NodeInfoWidgetAction {
    Close,
    ClipboardCopy(String),
    RequestNodeInfo,
    RequestPosition,
    RequestTelemetry,
    DirectChat,
    NodeDelete,
    NodeToggleFavorite,
    NodeToggleIgnored,
    NodeToggleMuted,
    Traceroute,
    Consumed,
    Unhandled,
}

#[derive(Debug, Clone)]
pub struct NodeInfoContext<'a> {
    pub node_key: u32,
    pub my_node_key: u32,
    pub nodes: &'a HashMap<u32, Node>,
    pub traceroutes: Vec<&'a Traceroute>,
    pub position: &'a Vec<NodePosition>,
    pub telemetry: &'a Vec<TelemetryItem>,
    pub uptime: Option<u32>,
}

impl<'a> NodeInfoContext<'a> {
    pub fn is_my_node(&self) -> bool {
        self.node_key == self.my_node_key
    }
}

impl<'a> From<(u32, &'a State)> for NodeInfoContext<'a> {
    fn from((node_key, state): (u32, &'a State)) -> Self {
        Self {
            node_key,
            my_node_key: state.my_node_key.expect("should be Some"),
            nodes: &state.nodes,
            traceroutes: state
                .nodes_traceroutes
                .get(&node_key)
                .map(|ids| {
                    ids.iter()
                        .filter_map(|id| state.traceroutes.get(id))
                        .sorted_by(|t1, t2| t1.cmp(t2))
                        .collect()
                })
                .unwrap_or_default(),
            position: &state.nodeinfo_position,
            telemetry: &state.nodeinfo_telemetry,
            uptime: state
                .nodes_last_telemetry
                .get(&node_key)
                .and_then(|t| t.device_metrics.as_ref())
                .and_then(|m| m.data.uptime_seconds),
        }
    }
}

#[derive(Debug, Clone)]
pub struct NodeInfoWidgetHotkeysContext {
    pub is_my_node: bool,
    pub is_favorite: bool,
    pub is_ignored: bool,
    pub is_muted: bool,
}

impl<'a> From<(u32, &'a State)> for NodeInfoWidgetHotkeysContext {
    fn from((node_key, state): (u32, &'a State)) -> Self {
        let node = state.nodes.get(&node_key);

        Self {
            is_my_node: state.is_my_node(node_key),
            is_favorite: node.map(|n| n.is_favorite).unwrap_or(false),
            is_ignored: node.map(|n| n.is_ignored).unwrap_or(false),
            is_muted: node.map(|n| n.is_muted).unwrap_or(false),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct NodeInfoWidgetState {
    active_tab: NodeInfoTab,
    traceroute_list_state: ListState,
    position_list_state: ListState,
    telemetry_list_state: ListState,
    traceroute_popup: Option<u32>,
    traceroute_popup_state: TraceroutePopupWidgetState,
    position_popup: Option<NodePosition>,
    position_popup_state: PositionPopupWidgetState,
    is_delete_node_popup_visible: bool,
}

impl NodeInfoWidgetState {
    pub fn handle_event(&mut self, context: NodeInfoContext, event: Event) -> NodeInfoWidgetAction {
        if self.is_delete_node_popup_visible {
            match event {
                Event::Key(KeyEvent {
                    code,
                    kind: KeyEventKind::Press,
                    modifiers,
                    ..
                }) if modifiers.is_empty() => match code {
                    KeyCode::Enter => {
                        self.is_delete_node_popup_visible = false;

                        return NodeInfoWidgetAction::NodeDelete;
                    }
                    KeyCode::Esc => {
                        self.is_delete_node_popup_visible = false;
                    }
                    _ => {}
                },
                _ => {}
            }

            return NodeInfoWidgetAction::Consumed;
        }

        if self.active_tab == NodeInfoTab::Traceroutes
            && self.traceroute_popup.is_none()
            && self.traceroute_list_state.handle_navigation_events(&event, None)
        {
            return NodeInfoWidgetAction::Consumed;
        }

        if self.active_tab == NodeInfoTab::Telemetry && self.telemetry_list_state.handle_navigation_events(&event, None)
        {
            return NodeInfoWidgetAction::Consumed;
        }

        if self.active_tab == NodeInfoTab::Position
            && self.position_popup.is_none()
            && self.position_list_state.handle_navigation_events(&event, None)
        {
            return NodeInfoWidgetAction::Consumed;
        }

        match event {
            Event::Key(KeyEvent {
                code,
                kind: KeyEventKind::Press,
                modifiers,
                ..
            }) => match (self.active_tab, code) {
                (_, KeyCode::Tab) if modifiers.is_empty() => {
                    self.active_tab = self.active_tab.next();
                    return NodeInfoWidgetAction::Consumed;
                }
                (_, KeyCode::BackTab) => {
                    self.active_tab = self.active_tab.prev();
                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Info, KeyCode::F(2)) if modifiers.is_empty() => {
                    return NodeInfoWidgetAction::DirectChat;
                }
                (NodeInfoTab::Info, KeyCode::Char('r')) if modifiers.is_empty() => {
                    return NodeInfoWidgetAction::RequestNodeInfo;
                }
                (NodeInfoTab::Info, KeyCode::Char('с')) if modifiers.is_empty() => {
                    if let Some(user) = context.nodes.get(&context.node_key).and_then(|n| n.user.as_ref()) {
                        return NodeInfoWidgetAction::ClipboardCopy(user.public_key.base64_encode());
                    }
                }
                (NodeInfoTab::Info, KeyCode::Char('f')) if modifiers.is_empty() => {
                    return NodeInfoWidgetAction::NodeToggleFavorite;
                }
                (NodeInfoTab::Info, KeyCode::Char('i')) if modifiers.is_empty() => {
                    return NodeInfoWidgetAction::NodeToggleIgnored;
                }
                (NodeInfoTab::Info, KeyCode::Char('m')) if modifiers.is_empty() => {
                    return NodeInfoWidgetAction::NodeToggleMuted;
                }
                (NodeInfoTab::Info, KeyCode::Delete | KeyCode::Backspace) if modifiers.is_empty() => {
                    self.is_delete_node_popup_visible = true;
                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Traceroutes, KeyCode::Enter) if modifiers.is_empty() => {
                    if let Some(traceroute) = self
                        .traceroute_list_state
                        .selected
                        .and_then(|i| context.traceroutes.get(i))
                    {
                        self.traceroute_popup = Some(traceroute.message_id);
                        self.traceroute_popup_state.scroll_to_top();
                    }

                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Traceroutes, KeyCode::Up) if modifiers.is_empty() && self.traceroute_popup.is_some() => {
                    self.traceroute_popup_state.scroll_up();
                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Traceroutes, KeyCode::Down)
                    if modifiers.is_empty() && self.traceroute_popup.is_some() =>
                {
                    self.traceroute_popup_state.scroll_down();
                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Traceroutes, KeyCode::Char('c'))
                    if modifiers.is_empty()
                        && let Some(message_id) = self.traceroute_popup =>
                {
                    if let Some(traceroute) = context
                        .traceroutes
                        .iter()
                        .find(|t| t.message_id == message_id && t.state == TracerouteState::Finished)
                    {
                        return NodeInfoWidgetAction::ClipboardCopy(traceroute_to_text(traceroute, &context));
                    }

                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Traceroutes, KeyCode::Esc) if modifiers.is_empty() && self.traceroute_popup.is_some() => {
                    self.traceroute_popup = None;
                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Traceroutes, KeyCode::Char('r')) if modifiers.is_empty() => {
                    return NodeInfoWidgetAction::Traceroute;
                }
                (NodeInfoTab::Position, KeyCode::Enter) if modifiers.is_empty() => {
                    if let Some(item) = self.position_list_state.selected.and_then(|i| context.position.get(i)) {
                        self.position_popup = Some(item.clone());
                        self.position_popup_state.scroll_to_top();
                    }

                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Position, KeyCode::Up) if modifiers.is_empty() && self.position_popup.is_some() => {
                    self.position_popup_state.scroll_up();
                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Position, KeyCode::Down) if modifiers.is_empty() && self.position_popup.is_some() => {
                    self.position_popup_state.scroll_down();
                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Position, KeyCode::Esc) if modifiers.is_empty() && self.position_popup.is_some() => {
                    self.position_popup = None;
                    return NodeInfoWidgetAction::Consumed;
                }
                (NodeInfoTab::Position, KeyCode::Char('r')) if modifiers.is_empty() => {
                    return NodeInfoWidgetAction::RequestPosition;
                }
                (NodeInfoTab::Position, KeyCode::Char('c'))
                    if modifiers.is_empty() && self.position_popup.is_none() =>
                {
                    if let Some(item) = self.position_list_state.selected.and_then(|i| context.position.get(i)) {
                        return NodeInfoWidgetAction::ClipboardCopy(item.coordinates_as_str());
                    }
                }
                (NodeInfoTab::Position, KeyCode::Char('c'))
                    if modifiers.is_empty() && self.position_popup.is_some() =>
                {
                    if let Some(item) = self.position_popup.as_ref() {
                        return NodeInfoWidgetAction::ClipboardCopy(
                            serde_json::to_string_pretty(item).unwrap_or("serialize failed".to_owned()),
                        );
                    }
                }
                (NodeInfoTab::Telemetry, KeyCode::Char('r')) if modifiers.is_empty() => {
                    return NodeInfoWidgetAction::RequestTelemetry;
                }
                (NodeInfoTab::Telemetry, KeyCode::Char('c')) if modifiers.is_empty() => {
                    if let Some(item) = self
                        .telemetry_list_state
                        .selected
                        .and_then(|i| context.telemetry.get(i))
                    {
                        match item {
                            TelemetryItem::Group { json, .. } => {
                                return NodeInfoWidgetAction::ClipboardCopy(json.to_owned());
                            }
                            TelemetryItem::Item { value: Some(v), .. } => {
                                return NodeInfoWidgetAction::ClipboardCopy(v.to_owned());
                            }
                            _ => {}
                        }

                        return NodeInfoWidgetAction::Consumed;
                    }
                }
                (_, KeyCode::Esc) if modifiers.is_empty() => {
                    return NodeInfoWidgetAction::Close;
                }
                _ => {}
            },
            Event::Mouse(MouseEvent { kind, .. }) => match kind {
                MouseEventKind::ScrollUp
                    if self.active_tab == NodeInfoTab::Traceroutes && self.traceroute_popup.is_some() =>
                {
                    self.traceroute_popup_state.scroll_up();
                    return NodeInfoWidgetAction::Consumed;
                }
                MouseEventKind::ScrollDown
                    if self.active_tab == NodeInfoTab::Traceroutes && self.traceroute_popup.is_some() =>
                {
                    self.traceroute_popup_state.scroll_down();
                    return NodeInfoWidgetAction::Consumed;
                }
                MouseEventKind::ScrollUp
                    if self.active_tab == NodeInfoTab::Position && self.position_popup.is_some() =>
                {
                    self.position_popup_state.scroll_up();
                    return NodeInfoWidgetAction::Consumed;
                }
                MouseEventKind::ScrollDown
                    if self.active_tab == NodeInfoTab::Position && self.position_popup.is_some() =>
                {
                    self.position_popup_state.scroll_down();
                    return NodeInfoWidgetAction::Consumed;
                }
                _ => {}
            },
            _ => {}
        }

        NodeInfoWidgetAction::Unhandled
    }

    pub fn get_hotkeys(&self, ctx: NodeInfoWidgetHotkeysContext) -> Vec<Hotkey> {
        match &self.active_tab {
            NodeInfoTab::Info => vec![
                (!ctx.is_my_node).then_some(Hotkey::new("F2", "direct")),
                Some(Hotkey::new("c", "copy public key")),
                (!ctx.is_my_node).then_some(Hotkey::new(
                    "f",
                    if ctx.is_favorite { "unfavorite" } else { "favorite" },
                )),
                (!ctx.is_my_node).then_some(Hotkey::new("i", if ctx.is_ignored { "unignore" } else { "ignore" })),
                (!ctx.is_my_node).then_some(Hotkey::new("m", if ctx.is_muted { "unmute" } else { "mute" })),
                (!ctx.is_my_node).then_some(Hotkey::new("r", "request info")),
                (!ctx.is_my_node).then_some(Hotkey::new("del", "remove")),
                Some(Hotkey::new("esc", "close")),
            ]
            .into_iter()
            .flatten()
            .collect(),
            NodeInfoTab::Traceroutes if self.traceroute_popup.is_none() => vec![
                Hotkey::new("enter", "expand"),
                Hotkey::new("r", "run traceroute"),
                Hotkey::new("esc", "close"),
            ],
            NodeInfoTab::Traceroutes if self.traceroute_popup.is_some() => {
                vec![Hotkey::new("c", "copy result"), Hotkey::new("esc", "close")]
            }
            NodeInfoTab::Position if self.position_popup.is_some() => {
                vec![Hotkey::new("c", "copy as JSON"), Hotkey::new("esc", "close")]
            }
            NodeInfoTab::Position => {
                let mut hotkeys = vec![Hotkey::new("enter", "expand"), Hotkey::new("c", "copy coordinates")];

                if !ctx.is_my_node {
                    hotkeys.push(Hotkey::new("r", "request position"));
                }

                hotkeys.push(Hotkey::new("esc", "close"));
                hotkeys
            }
            NodeInfoTab::Telemetry => {
                let mut hotkeys = vec![Hotkey::new("c", "copy value")];

                if !ctx.is_my_node {
                    hotkeys.push(Hotkey::new("r", "request telemetry"));
                }

                hotkeys.push(Hotkey::new("esc", "close"));
                hotkeys
            }
            _ => vec![],
        }
    }
}

pub struct NodeInfoWidget<'a> {
    context: NodeInfoContext<'a>,
}

impl<'a> NodeInfoWidget<'a> {
    pub fn new(context: NodeInfoContext<'a>) -> Self {
        Self { context }
    }

    fn render_info(
        &self,
        node: &Node,
        area: Rect,
        buf: &mut Buffer,
        state: &mut NodeInfoWidgetState,
        palette: &Palette,
    ) {
        let v = Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(2),
        ])
        .split(area);

        // first line
        ColumnsWidget::new([
            Some(InfoWidget::new("short name", node.short_name().to_span())),
            Some(InfoWidget::new("node number", node.key.to_span())),
            Some(InfoWidget::new("user ID", node.id().to_span())),
        ])
        .render(v[0], buf, palette);

        // second line
        ColumnsWidget::new([
            Some(InfoWidget::new(
                "last heard",
                last_heard_to_spans(node, self.context.is_my_node(), palette),
            )),
            Some(InfoWidget::new(
                "hops",
                hops_to_spans(node, self.context.is_my_node(), palette),
            )),
            Some(InfoWidget::new(
                "uptime",
                self.context
                    .uptime
                    .map(|s| Span::from(humanize_uptime(s)))
                    .unwrap_or(Span::from("no data").muted(palette).dim()),
            )),
        ])
        .render(v[1], buf, palette);

        // third line
        ColumnsWidget::new([
            Some(InfoWidget::new("device role", node.role().to_span())),
            Some(InfoWidget::new(
                "public key",
                if let Some(user) = node.user.as_ref() {
                    Span::from(format!("{}-byte", user.public_key.len())).success(palette)
                } else {
                    "none".to_span().error(palette)
                },
            )),
            Some(InfoWidget::new(
                "status",
                if node.user.is_none() {
                    Span::from("UNKNOWN").warning(palette)
                } else {
                    Span::from("KNOWN").success(palette)
                },
            )),
        ])
        .render(v[2], buf, palette);

        // fourth line
        InfoWidget::new("hardware", node.hw_model().to_span().accent(palette)).render(v[3], buf, palette);

        // delete popup
        if state.is_delete_node_popup_visible {
            PopupConfirmWidget::new(
                "This node will be removed from your list until your node receives data from it again.",
                "confirm",
                "cancel",
                40,
                Style::new().error(palette),
            )
            .render(area, buf, palette);
        }
    }

    fn render_traceroutes(
        &self,
        traceroutes: &[&Traceroute],
        area: Rect,
        buf: &mut Buffer,
        state: &mut NodeInfoWidgetState,
        palette: &Palette,
    ) {
        if self.context.is_my_node() {
            PlaceholderWidget::dark_gray("not available for node").render(area, buf, palette);
            return;
        }

        let dim_modifier = if state.traceroute_popup.is_some() {
            Modifier::DIM
        } else {
            Modifier::empty()
        };

        // list
        if traceroutes.is_empty() {
            PlaceholderWidget::dark_gray("press <r> to run traceroute").render(area, buf, palette);
            return;
        };

        state.traceroute_list_state.fix_selection(traceroutes.len());

        let list_builder = ListBuilder::new(|context| {
            let widget = TracerouteWidget {
                item: traceroutes[context.index],
                is_selected: context.is_selected,
            };

            (Themed::new(widget, palette), 2)
        });

        let list = ListView::new(list_builder, traceroutes.len())
            .gap_size(1)
            .infinite_scrolling(false)
            .scrollbar(default_scrollbar(palette))
            .add_modifier(dim_modifier);

        list.render(area, buf, &mut state.traceroute_list_state);

        // expanded view
        if let Some(traceroute) = state
            .traceroute_popup
            .and_then(|message_id| self.context.traceroutes.iter().find(|t| t.message_id == message_id))
        {
            TraceroutePopupWidget {
                traceroute,
                nodes: self.context.nodes,
                my_node_key: self.context.my_node_key,
            }
            .render(area, buf, &mut state.traceroute_popup_state, palette);
        }
    }

    fn render_position(
        &self,
        position: &[NodePosition],
        area: Rect,
        buf: &mut Buffer,
        state: &mut NodeInfoWidgetState,
        palette: &Palette,
    ) {
        if position.is_empty() {
            PlaceholderWidget::dark_gray("no position data collected yet").render(area, buf, palette);
            return;
        };

        let dim_modifier = if state.position_popup.is_some() {
            Modifier::DIM
        } else {
            Modifier::empty()
        };

        state.position_list_state.fix_selection(position.len());

        let list_builder = ListBuilder::new(|context| {
            let widget = PositionWidget {
                item: &position[context.index],
                is_selected: context.is_selected,
            };

            (Themed::new(widget, palette), 2)
        });

        let list = ListView::new(list_builder, position.len())
            .gap_size(1)
            .infinite_scrolling(false)
            .scrollbar(default_scrollbar(palette))
            .add_modifier(dim_modifier);

        list.render(area, buf, &mut state.position_list_state);

        // expanded view
        if let Some(position) = state.position_popup.as_ref() {
            PositionPopupWidget { position }.render(area, buf, &mut state.position_popup_state, palette);
        }
    }

    fn render_telemetry(
        &self,
        telemetry: &[TelemetryItem],
        area: Rect,
        buf: &mut Buffer,
        state: &mut NodeInfoWidgetState,
        palette: &Palette,
    ) {
        if telemetry.is_empty() {
            PlaceholderWidget::dark_gray("no telemetry collected yet").render(area, buf, palette);
            return;
        };

        state.telemetry_list_state.fix_selection(telemetry.len());

        let list_builder = ListBuilder::new(|context| {
            let widget = TelemetryItemWidget {
                item: &telemetry[context.index],
                is_selected: context.is_selected,
            };

            (Themed::new(widget, palette), 1)
        });

        let list = ListView::new(list_builder, telemetry.len())
            .infinite_scrolling(false)
            .scrollbar(default_scrollbar(palette));

        list.render(area, buf, &mut state.telemetry_list_state);
    }
}

impl ThemedStatefulWidget for NodeInfoWidget<'_> {
    type State = NodeInfoWidgetState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State, palette: &Palette) {
        let maybe_node = self.context.nodes.get(&self.context.node_key);

        let title = match maybe_node {
            Some(node) => Line::from(
                [
                    Span::from(" "),
                    short_name_to_span(node, self.context.is_my_node(), palette),
                    Span::from(" "),
                    Span::from(node.long_name()).bold(),
                ]
                .into_iter()
                .chain(node_labels(node))
                .chain(iter::once(Span::from(" ")))
                .collect_vec(),
            ),
            None => Line::from(Span::from(" Node not found ").muted(palette)),
        };

        let block = Block::bordered()
            .border_type(BorderType::Thick)
            .padding(Padding::symmetric(2, 1))
            .title(title);

        let block_area = block.inner(area);
        block.render(area, buf);

        let Some(node) = maybe_node else {
            PlaceholderWidget::dark_gray("node not found").render(block_area, buf, palette);
            return;
        };

        let v = Layout::vertical([Constraint::Length(1), Constraint::Length(1), Constraint::Fill(1)]).split(block_area);

        // tabs
        TabsWidget::new(
            NodeInfoTab::iter().map(|t| (t as usize, t.to_string())).collect(),
            state.active_tab as usize,
        )
        .render(v[0], buf, palette);

        match &state.active_tab {
            NodeInfoTab::Info => self.render_info(node, v[2], buf, state, palette),
            NodeInfoTab::Traceroutes => self.render_traceroutes(&self.context.traceroutes, v[2], buf, state, palette),
            NodeInfoTab::Position => self.render_position(self.context.position, v[2], buf, state, palette),
            NodeInfoTab::Telemetry => self.render_telemetry(self.context.telemetry, v[2], buf, state, palette),
        }
    }
}

fn traceroute_to_text(traceroute: &Traceroute, context: &NodeInfoContext) -> String {
    let item_mapper = |item: &TracerouteItem| match item {
        TracerouteItem::Node(node_key) => context.nodes.get(node_key).unwrap_or(&UNKNOWN_NODE).short_name(),
        TracerouteItem::Snr(snr) => format!("{:.2}dB", snr),
    };

    let towards = iter::once(&TracerouteItem::Node(context.my_node_key))
        .chain(traceroute.route_towards.iter())
        .chain(iter::once(&TracerouteItem::Node(context.node_key)))
        .map(item_mapper)
        .join(" \u{2192}\u{A0}");

    let back = iter::once(&TracerouteItem::Node(context.node_key))
        .chain(traceroute.route_back.iter())
        .chain(iter::once(&TracerouteItem::Node(context.my_node_key)))
        .map(item_mapper)
        .join(" \u{2192}\u{A0}");

    format!(
        "TOWARDS: {}\nBACK: {}\nRTT: {}",
        towards,
        back,
        humanize_uptime(traceroute.duration.as_secs() as u32)
    )
}
