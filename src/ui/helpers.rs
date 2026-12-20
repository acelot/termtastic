use base64::{DecodeError, Engine, prelude::BASE64_STANDARD};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, MouseEvent, MouseEventKind};
use emojis::Emoji;
use itertools::Itertools;
use jiff::{SignedDuration, Timestamp, Zoned, tz::TimeZone};
use meshtastic::protobufs::config;
use ordermap::OrderMap;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Modifier, Style, Stylize},
    symbols::scrollbar::Set as ScrollbarSet,
    text::{Line, Span},
    widgets::{Clear, Scrollbar, ScrollbarOrientation, Widget},
};
use ratatui_textarea::TextArea;
use regex::{Regex, RegexBuilder};
use std::ops::Add;
use std::sync::LazyLock;
use tui_widget_list::ListState;

use crate::ui::theme::{Palette, ThemedStylize};
use crate::{state::State, types::DeliveryState};
use crate::{
    types::{ChannelRole, Chat, HopsSnrRssiAware, Message, Node},
    ui::image::replace_images,
};

static NEWLINE_REGEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\r?\n|\r").unwrap());

static LINK_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    RegexBuilder::new(r"[^:/?#\s]+://[^\s]+(?:[\s,.!?;:)\]}>]|$)")
        .multi_line(true)
        .unicode(true)
        .build()
        .unwrap()
});

pub const DEFAULT_SCROLLBAR_SET: ScrollbarSet = ScrollbarSet {
    begin: "┬",
    thumb: "█",
    track: "│",
    end: "┴",
};

pub trait BatteryLevelStyleExt {
    fn battery_level_to_style(&self, palette: &Palette) -> Style;
}

impl BatteryLevelStyleExt for u32 {
    fn battery_level_to_style(&self, palette: &Palette) -> Style {
        match self {
            ..20 => Style::new().error(palette),
            20..50 => Style::new().warning(palette),
            50.. => Style::new().success(palette),
        }
    }
}

pub trait SnrStyleExt {
    fn snr_to_style(&self, palette: &Palette) -> Style;
}

impl SnrStyleExt for f32 {
    fn snr_to_style(&self, palette: &Palette) -> Style {
        match self {
            ..=-10.0 => Style::new().error(palette),
            -10.0..=-7.0 => Style::new().warning(palette),
            -7.0.. => Style::new().success(palette),
            _ => Style::new().muted(palette),
        }
    }
}

pub trait RssiStyleExt {
    fn rssi_to_style(&self, palette: &Palette) -> Style;
}

impl RssiStyleExt for i32 {
    fn rssi_to_style(&self, palette: &Palette) -> Style {
        match self {
            ..-100 => Style::new().error(palette),
            -100..-85 => Style::new().warning(palette),
            -85.. => Style::new().success(palette),
        }
    }
}

pub trait PskLenStyleExt {
    fn psk_len_to_style(&self, palette: &Palette) -> Style;
}

impl PskLenStyleExt for usize {
    fn psk_len_to_style(&self, palette: &Palette) -> Style {
        match self {
            0 => Style::new().error(palette),
            1 => Style::new().warning(palette),
            _ => Style::new().success(palette),
        }
    }
}

pub trait Base64EncoderExt {
    fn base64_encode(&self) -> String;
}

impl Base64EncoderExt for Vec<u8> {
    fn base64_encode(&self) -> String {
        BASE64_STANDARD.encode(self)
    }
}

#[allow(unused)]
pub trait Base64DecoderExt {
    fn base64_decode(&self) -> Result<Vec<u8>, DecodeError>;
}

impl Base64DecoderExt for &str {
    fn base64_decode(&self) -> Result<Vec<u8>, DecodeError> {
        BASE64_STANDARD.decode(self)
    }
}

impl Base64DecoderExt for String {
    fn base64_decode(&self) -> Result<Vec<u8>, DecodeError> {
        BASE64_STANDARD.decode(self)
    }
}

pub trait ModemPresetExt {
    fn as_channel_name(&self) -> String;
}

impl ModemPresetExt for config::lo_ra_config::ModemPreset {
    fn as_channel_name(&self) -> String {
        self.as_str_name()
            .to_lowercase()
            .split('_')
            .map(|w| {
                let mut chars = w.chars();

                match chars.next() {
                    None => String::new(),
                    Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                }
            })
            .join("")
    }
}

pub trait StringExt {
    fn to_hyperlinked_lines(&self, palette: &Palette) -> Vec<Line<'static>>;
    fn strip_images(&self) -> String;
}

impl StringExt for String {
    fn to_hyperlinked_lines(&self, palette: &Palette) -> Vec<Line<'static>> {
        let mut result = Vec::new();

        for line in self.split('\n') {
            let mut spans = Vec::new();
            let mut last_end = 0;

            for mat in LINK_REGEX.find_iter(line) {
                let start = mat.start();
                let end = mat.end();

                if start > last_end {
                    spans.push(Span::raw(line[last_end..start].to_owned()).style(Style::new()));
                }

                spans.push(Span::from(line[start..end].to_owned()).underlined().primary(palette));
                last_end = end;
            }

            if last_end < line.len() {
                spans.push(Span::from(line[last_end..].to_owned()));
            }

            result.push(Line::from(spans));
        }

        result
    }

    fn strip_images(&self) -> String {
        replace_images(self.as_str(), "im3:🖼️")
    }
}

pub trait DateTimeExt {
    fn timestamp_to_datetime(self) -> Option<Timestamp>;
}

impl DateTimeExt for Option<u32> {
    fn timestamp_to_datetime(self) -> Option<Timestamp> {
        crate::types::timestamp_to_datetime(self)
    }
}

pub trait TextAreaExt {
    fn insert_as_lines(&mut self, text: &str);

    fn trimmed_lines(&self) -> Vec<String>;

    fn trimmed_len(&self) -> usize;

    fn get_single_emoji(&self) -> Option<&'static Emoji>;
}

impl TextAreaExt for TextArea<'_> {
    fn insert_as_lines(&mut self, text: &str) {
        for line in trim_lines(NEWLINE_REGEX.split(text)).into_iter() {
            self.insert_str(line);
            self.insert_newline();
        }

        self.delete_newline();
    }

    fn trimmed_lines(&self) -> Vec<String> {
        trim_lines(self.lines().iter())
    }

    fn trimmed_len(&self) -> usize {
        let trimmed = self.trimmed_lines();

        trimmed
            .iter()
            .map(|s| s.len())
            .sum::<usize>()
            .add(trimmed.len())
            .saturating_sub(1)
    }

    fn get_single_emoji(&self) -> Option<&'static Emoji> {
        if self.lines().len() != 1 {
            return None;
        }

        emojis::get(&self.lines()[0])
    }
}

pub fn chat_to_spans<'a>(chat: &'a Chat, state: &'a State, palette: &Palette) -> Vec<Span<'a>> {
    match chat {
        Chat::Channel(channel_key) => {
            let radio_preset_name = state
                .device_config
                .lora
                .as_ref()
                .and_then(|lora| config::lo_ra_config::ModemPreset::try_from(lora.modem_preset).ok())
                .map(|preset| preset.as_channel_name());

            let Some(channel) = state.channels.get(channel_key) else {
                return vec![Span::from(format!("!{:x}", channel_key))];
            };

            match channel.role {
                ChannelRole::Primary => vec![
                    Span::from(format!("#{}", channel.key)).muted(palette),
                    Span::from(" "),
                    Span::from(if !channel.name.is_empty() {
                        channel.name.clone()
                    } else if let Some(preset_name) = radio_preset_name {
                        preset_name.clone()
                    } else {
                        "Primary".to_owned()
                    })
                    .style(channel.psk.len().psk_len_to_style(palette)),
                ],
                ChannelRole::Secondary => vec![
                    Span::from(format!("#{}", channel.key)).muted(palette),
                    Span::from(" "),
                    Span::from(if !channel.name.is_empty() {
                        &channel.name
                    } else {
                        "Secondary"
                    })
                    .style(channel.psk.len().psk_len_to_style(palette)),
                ],
                ChannelRole::Disabled => {
                    vec![
                        Span::from(format!("#{}", channel.key)).muted(palette),
                        Span::from(" "),
                        Span::from("Secondary Disabled")
                            .muted(palette)
                            .add_modifier(Modifier::CROSSED_OUT),
                    ]
                }
            }
        }
        Chat::Direct(node_key) => {
            let node = state.nodes.get(node_key);

            match node {
                Some(node) => {
                    vec![
                        short_name_to_span(node, state.is_my_node(node.key), palette),
                        Span::from(" "),
                        Span::from(node.long_name()),
                    ]
                }
                None => {
                    vec![Span::from(format!("!{:x}", node_key))]
                }
            }
        }
    }
}

pub fn clear_area(area: Rect, buf: &mut Buffer, palette: &Palette) {
    Clear.render(area, buf);
    buf.set_style(area, palette.base_style());
}

pub fn default_scrollbar(palette: &Palette) -> Scrollbar<'static> {
    Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .symbols(DEFAULT_SCROLLBAR_SET)
        .style(Style::new().muted(palette))
}

pub fn pad_center(s: &str, width: usize) -> String {
    let w = unicode_width::UnicodeWidthStr::width(s);
    if w >= width {
        return s.to_string();
    }

    let padding = width - w;
    let left = padding / 2;
    let right = padding - left;

    format!("{}{}{}", "\u{A0}".repeat(left), s, "\u{A0}".repeat(right))
}

pub fn pad_left(s: &str, width: usize) -> String {
    let w = unicode_width::UnicodeWidthStr::width(s);
    if w >= width {
        return s.to_string();
    }

    let padding = width - w;

    format!("{}{}", "\u{A0}".repeat(padding), s,)
}

fn trim_lines<I, S>(lines: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut trimmed: Vec<String> = lines.into_iter().map(|s| s.as_ref().trim_end().to_string()).collect();

    while matches!(trimmed.last(), Some(s) if s.is_empty()) {
        trimmed.pop();
    }

    trimmed
}

static LOCAL_TIME_ZONE: LazyLock<TimeZone> = LazyLock::new(TimeZone::system);

pub fn to_local(datetime: Timestamp) -> Zoned {
    datetime.to_zoned(LOCAL_TIME_ZONE.clone())
}

pub fn humanize_datetime(datetime: Zoned) -> String {
    let now = Zoned::now();

    let format = if datetime.date() == now.date() {
        "%H:%M:%S"
    } else if datetime.year() == now.year() {
        "%d %b %H:%M"
    } else {
        "%d.%m.%Y %H:%M"
    };

    datetime.strftime(format).to_string()
}

pub fn humanize_time_delta<'a>(delta: SignedDuration, palette: &Palette) -> Vec<Span<'a>> {
    if delta.as_secs() < 60 {
        return vec![Span::from("now").success(palette)];
    }

    if delta.as_mins() < 60 {
        return vec![
            Span::from(format!("{}m", delta.as_mins())).warning(palette),
            Span::from(" ago").dim(),
        ];
    }

    if delta.as_hours() < 48 {
        return vec![Span::from(format!("{}h", delta.as_hours())), Span::from(" ago").dim()];
    }

    if delta.as_hours() / 24 < 7 {
        return vec![
            Span::from(format!("{}d", delta.as_hours() / 24)).dim(),
            Span::from(" ago").dim(),
        ];
    }

    let now = Timestamp::now().to_zoned(TimeZone::UTC);
    let datetime = (Timestamp::now() - delta).to_zoned(TimeZone::UTC);

    vec![
        Span::from(
            datetime
                .strftime(if now.year() != datetime.year() {
                    "%d.%m.%Y"
                } else {
                    "%d %b"
                })
                .to_string(),
        )
        .muted(palette),
    ]
}

pub fn humanize_uptime(secs: u32) -> String {
    match secs {
        0..60 => format!("{}s", secs),
        60..3600 => format!("{}m", secs / 60),
        3600..86400 => format!("{}h {}m", secs / 3600, secs % 3600 / 60),
        _ => format!("{}d {}h", secs / 86400, secs % 86400 / 3600),
    }
}

pub fn hops_to_spans<'a>(provider: &impl HopsSnrRssiAware, my: bool, palette: &Palette) -> Vec<Span<'a>> {
    if my {
        return vec![Span::from("my node").primary(palette)];
    }

    if provider.is_mqtt() {
        return vec![Span::from("MQTT").warning(palette)];
    }

    match (provider.hops(), provider.rssi()) {
        (Some(0), None) => {
            vec![Span::from(format!("{:.2}dB", provider.snr())).style(provider.snr().snr_to_style(palette))]
        }
        (Some(0), Some(rssi)) => vec![
            Span::from(format!("{:.2}dB", provider.snr())).style(provider.snr().snr_to_style(palette)),
            Span::from("/").dim(),
            Span::from(format!("{}dbm", rssi)).style(rssi.rssi_to_style(palette)),
        ],
        (Some(h), _) => (1..=7)
            .map(|i| match (h, i <= h) {
                (1..=3, true) => Span::from("❱").success(palette),
                (1..=3, false) => Span::from("❱").success(palette).dim(),
                (4..=5, true) => Span::from("❱").warning(palette),
                (4..=5, false) => Span::from("❱").warning(palette).dim(),
                (6..=7, true) => Span::from("❱").error(palette),
                (6..=7, false) => Span::from("❱").error(palette).dim(),
                _ => unreachable!(),
            })
            .chain([Span::from(" "), Span::from(h.to_string()).dim()])
            .collect(),
        _ => vec![Span::from("unknown").muted(palette)],
    }
}

pub fn short_name_to_span<'a>(node: &'a Node, my: bool, palette: &Palette) -> Span<'a> {
    let span = Span::from(pad_center(&node.short_name(), 6));

    if my {
        span.badge_primary(palette)
    } else if node.user.is_none() {
        span.badge_warning(palette)
    } else if node.id() == "?" {
        span.badge_error(palette)
    } else if node.is_ignored || node.is_muted {
        span.badge_muted(palette)
    } else {
        span.badge_success(palette)
    }
}

pub fn short_name_to_span_compact<'a>(node: &'a Node, my: bool, palette: &Palette) -> Span<'a> {
    let span = Span::from(pad_left(&node.short_name(), 4));

    if my {
        span.primary(palette)
    } else if node.user.is_none() {
        span.warning(palette)
    } else if node.id() == "?" {
        span.error(palette)
    } else if node.is_ignored || node.is_muted {
        span.muted(palette)
    } else {
        span.success(palette)
    }
}

pub fn node_labels(node: &Node) -> Vec<Span<'_>> {
    [
        node.is_favorite.then_some(Span::from(" ⭐")),
        node.is_ignored.then_some(Span::from(" IGN").dim()),
        node.is_muted.then_some(Span::from(" MUT").dim()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn last_heard_to_spans<'a>(node: &'a Node, my: bool, palette: &Palette) -> Vec<Span<'a>> {
    match node.last_heard {
        Some(_) if my => vec![Span::from("now").primary(palette)],
        Some(dt) => humanize_time_delta(Timestamp::now().duration_since(dt), palette),
        None => vec![Span::from("?").dim()],
    }
}

pub fn delivery_state_to_span<'a>(state: Option<&DeliveryState>, palette: &Palette) -> Span<'a> {
    match state {
        Some(DeliveryState::Sending) => Span::from("sending...").muted(palette),
        Some(DeliveryState::DeliveredToRecipient) => Span::from("delivered").success(palette),
        Some(DeliveryState::DeliveredToRecipientProven) => Span::from("proven ✔").bold().success(palette),
        Some(DeliveryState::DeliveryProofFailed) => Span::from("invalid proof ✘").bold().error(palette),
        Some(DeliveryState::DeliveredToMesh) => Span::from("ack").success(palette),
        Some(DeliveryState::RoutingError(e)) => Span::from(e.as_str_name()).error(palette),
        None => Span::default(),
    }
}

pub fn reactions_to_line<'a>(reactions: &Vec<&'a Message>) -> Line<'a> {
    let summary: OrderMap<&str, usize> =
        reactions
            .iter()
            .sorted_by_key(|r| r.datetime)
            .fold(OrderMap::new(), |mut acc, r| {
                *acc.entry(&r.text).or_insert(0usize) += 1;
                acc
            });

    let mut spans: Vec<Span<'_>> = Vec::with_capacity(summary.len());
    let mut is_first = true;

    for (emoji, count) in summary {
        if !is_first {
            spans.push(Span::raw(" "));
        }

        if count > 1 {
            spans.push(Span::raw(superscript_number(count)).dim());
        }

        spans.push(Span::raw(emoji));

        is_first = false;
    }

    Line::from(spans)
}

pub fn superscript_number(number: usize) -> String {
    const SUPERSCRIPT_DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];

    number
        .to_string()
        .chars()
        .map(|digit| SUPERSCRIPT_DIGITS[digit.to_digit(10).unwrap_or(0) as usize])
        .collect()
}

pub trait ListStateExt {
    fn handle_navigation_events(&mut self, event: &Event, items_count: Option<usize>) -> bool;

    fn fix_selection(&mut self, items_count: usize) -> bool;
}

impl ListStateExt for ListState {
    fn handle_navigation_events(&mut self, event: &Event, items_count: Option<usize>) -> bool {
        match event {
            Event::Key(KeyEvent {
                code,
                kind: KeyEventKind::Press,
                modifiers,
                ..
            }) if modifiers.is_empty() => match code {
                KeyCode::Home => {
                    if let Some(count) = items_count
                        && count > 0
                    {
                        self.select(Some(0));
                        return true;
                    }
                }
                KeyCode::End => {
                    if let Some(count) = items_count
                        && count > 0
                    {
                        self.select(Some(count - 1));
                        return true;
                    }
                }
                KeyCode::Up => {
                    self.previous();
                    return true;
                }
                KeyCode::Down => {
                    self.next();
                    return true;
                }
                _ => {}
            },
            Event::Mouse(MouseEvent { kind, .. }) => match kind {
                MouseEventKind::ScrollUp => {
                    self.previous();
                    return true;
                }
                MouseEventKind::ScrollDown => {
                    self.next();
                    return true;
                }
                _ => {}
            },
            _ => {}
        }

        false
    }

    fn fix_selection(&mut self, items_count: usize) -> bool {
        if self.selected.map(|i| i >= items_count).unwrap_or(false) {
            self.selected = None;
            return true;
        }

        if self.selected.is_none() && items_count > 0 {
            self.select(Some(0));
            return true;
        }

        false
    }
}

pub fn dim_area(area: &mut Rect, buf: &mut Buffer) {
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.modifier.insert(Modifier::DIM);
            }
        }
    }
}
