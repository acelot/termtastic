use crate::ui::theme::{Palette, ThemedStylize};
use crate::ui::theme::{Themed, ThemedStatefulWidget, ThemedWidget};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, MouseEvent, MouseEventKind};
use image::{DynamicImage, RgbaImage};
use ratatui::{
    layout::*,
    prelude::*,
    widgets::{Block, BorderType, Borders, Padding, Paragraph, Widget, Wrap},
};
use ratatui_image::{
    Resize,
    sliced::{SignedPosition, SlicedImage, SlicedProtocol},
};
use tracing_unwrap::OptionExt;
use tui_scrollview::{ScrollView, ScrollViewState, ScrollbarVisibility};
use tui_widget_list::{ListBuilder, ListState, ListView};
use uuid::Uuid;

use crate::{
    state::State,
    types::{Message, Node, UNKNOWN_NODE},
    ui::helpers::{
        DEFAULT_SCROLLBAR_SET, StringExt, delivery_state_to_span, hops_to_spans, humanize_datetime, short_name_to_span,
        to_local,
    },
};

#[derive(Default)]
pub struct MessageInfoWidgetState {
    scroll_view_state: ScrollViewState,
    reactions_list_state: ListState,
    images: Option<MessageImagesState>,
}

#[derive(Default)]
struct MessageImagesState {
    message_id: Uuid,
    images: Vec<MessageImageState>,
}

struct MessageImageState {
    image: RgbaImage,
    sliced: Option<(Size, SlicedProtocol)>,
}

const IMAGE_MAX_WIDTH: u16 = 30;
const IMAGE_MAX_HEIGHT: u16 = 15;

impl MessageInfoWidgetState {
    fn ensure_images(&mut self, message_id: Uuid, text: &str, max_size: Size) -> Vec<Size> {
        if max_size.width == 0 || max_size.height == 0 {
            return Vec::new();
        }

        let Some(picker) = crate::ui::image::picker() else {
            return Vec::new();
        };

        if self.images.as_ref().is_none_or(|state| state.message_id != message_id) {
            self.images = Some(MessageImagesState {
                message_id,
                images: crate::ui::image::decode_images(text)
                    .into_iter()
                    .map(|image| MessageImageState { image, sliced: None })
                    .collect(),
            });
        }

        let Some(state) = self.images.as_mut() else {
            return Vec::new();
        };

        state.images.retain_mut(|image_state| {
            if image_state.sliced.as_ref().is_none_or(|(size, _)| *size != max_size) {
                let resize = Resize::Scale(None);
                let image = DynamicImage::ImageRgba8(image_state.image.clone());
                let fitted = resize.size_for(&image, picker.font_size(), max_size);

                if fitted.width == 0 || fitted.height == 0 {
                    return false;
                }

                let image = resize.resize(&image, picker.font_size(), fitted, None);

                match SlicedProtocol::new_with_resize(picker, image, fitted, Resize::Fit(None)) {
                    Ok(sliced) => image_state.sliced = Some((max_size, sliced)),
                    Err(error) => {
                        tracing::warn!("failed to prepare MCOimg image: {error}");
                        return false;
                    }
                }
            }

            true
        });

        state
            .images
            .iter()
            .filter_map(|image_state| image_state.sliced.as_ref().map(|(_, sliced)| sliced.size()))
            .collect()
    }

    fn image_sliced(&self) -> impl Iterator<Item = &SlicedProtocol> + '_ {
        self.images
            .iter()
            .flat_map(|state| state.images.iter())
            .filter_map(|image_state| image_state.sliced.as_ref().map(|(_, sliced)| sliced))
    }

    pub fn handle_event(&mut self, event: Event) -> MessageInfoWidgetEvent {
        match event {
            Event::Key(KeyEvent {
                code,
                kind: KeyEventKind::Press,
                modifiers,
                ..
            }) => match code {
                KeyCode::Up if modifiers.is_empty() => {
                    self.scroll_view_state.scroll_up();
                    return MessageInfoWidgetEvent::Consumed;
                }
                KeyCode::Down if modifiers.is_empty() => {
                    self.scroll_view_state.scroll_down();
                    return MessageInfoWidgetEvent::Consumed;
                }
                KeyCode::Esc if modifiers.is_empty() => {
                    self.scroll_view_state.scroll_to_top();

                    return MessageInfoWidgetEvent::CloseRequested;
                }
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Esc | KeyCode::F(12) => {
                    // capture these events to prevent handling
                    return MessageInfoWidgetEvent::Unhandled;
                }
                _ => {}
            },
            Event::Mouse(MouseEvent { kind, .. }) => match kind {
                MouseEventKind::ScrollUp => {
                    self.scroll_view_state.scroll_up();
                    return MessageInfoWidgetEvent::Consumed;
                }
                MouseEventKind::ScrollDown => {
                    self.scroll_view_state.scroll_down();
                    return MessageInfoWidgetEvent::Consumed;
                }
                _ => {}
            },
            _ => {}
        }

        MessageInfoWidgetEvent::Consumed
    }
}

pub struct MessageInfoWidget<'a> {
    data: MessageInfoWidgetData<'a>,
}

impl<'a> MessageInfoWidget<'a> {
    pub fn new(data: MessageInfoWidgetData<'a>) -> Self {
        Self { data }
    }
}

impl ThemedStatefulWidget for MessageInfoWidget<'_> {
    type State = MessageInfoWidgetState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State, palette: &Palette) {
        let block = Block::bordered()
            .borders(Borders::ALL)
            .border_type(BorderType::Thick)
            .padding(Padding::new(2, 2, 1, 0))
            .title(" expanded view ");

        let block_area = block.inner(area);
        block.render(area, buf);

        let replying_message_paragraph = self.data.replying_message.map(|m| {
            Paragraph::new(
                Line::from(vec![Span::from("“"), Span::from(m.text_oneline()), Span::from("”")]).accent(palette),
            )
            .wrap(Wrap { trim: false })
        });

        let replying_message_paragraph_height = replying_message_paragraph
            .as_ref()
            .map(|p| p.line_count(block_area.width - 2) as u16)
            .unwrap_or(0);

        let message_paragraph =
            Paragraph::new(self.data.message.text.to_hyperlinked_lines(palette)).wrap(Wrap { trim: false });

        let message_paragraph_height = message_paragraph.as_ref().line_count(block_area.width - 2) as u16;

        let image_sizes = state.ensure_images(
            self.data.message.id,
            &self.data.message.text,
            Size::new(
                block_area.width.saturating_sub(2).min(IMAGE_MAX_WIDTH),
                IMAGE_MAX_HEIGHT,
            ),
        );

        let images_height: u16 = image_sizes.iter().map(|size| 2 + size.height).sum();
        let has_reactions = !self.data.reactions.is_empty();

        let content_size = Size::new(
            block_area.width - 2,
            [
                if self.data.replying_node.is_some() {
                    1 + replying_message_paragraph_height + 1 // header + replying message + gap
                } else {
                    0
                },
                1,                        // message header
                message_paragraph_height, // message
                images_height,            // gap + header + image for every image
                if has_reactions {
                    1 + 1 + self.data.reactions.len() as u16 // gap + header + reactions
                } else {
                    0
                },
                1, // gap
                1, // line
                1, // meta header
                1, // meta
                1, // gap
            ]
            .iter()
            .sum(),
        );

        let mut scroll_view = ScrollView::new(content_size)
            .horizontal_scrollbar_visibility(ScrollbarVisibility::Never)
            .vertical_scrollbar_symbols(DEFAULT_SCROLLBAR_SET)
            .vertical_scrollbar_style(Style::new().muted(palette));

        let [
            replying_header_area,
            replying_message_area,
            _,
            message_header_area,
            message_area,
            images_area,
            _,
            reactions_header_area,
            reactions_area,
            _,
            line_area,
            meta_uuid_area,
            meta_packet_id_area,
            _,
        ] = Layout::vertical([
            Constraint::Length(if replying_message_paragraph_height > 0 { 1 } else { 0 }), // replying message header
            Constraint::Length(replying_message_paragraph_height),                         // replying message
            Constraint::Length(if replying_message_paragraph_height > 0 { 1 } else { 0 }), // gap
            Constraint::Length(1),                                                         // message header
            Constraint::Length(message_paragraph_height),                                  // message
            Constraint::Length(images_height),                                             // images
            Constraint::Length(if has_reactions { 1 } else { 0 }),                         // gap
            Constraint::Length(if has_reactions { 1 } else { 0 }),                         // reactions header
            Constraint::Length(self.data.reactions.len() as u16),                          // reactions
            Constraint::Length(1),                                                         // gap
            Constraint::Length(1),                                                         // line
            Constraint::Length(1),                                                         // meta UUID
            Constraint::Length(1),                                                         // meta packet ID
            Constraint::Length(1),                                                         // gap
        ])
        .areas(Rect::new(0, 0, content_size.width, content_size.height));

        // replying node
        if let Some(replying_node) = self.data.replying_node {
            let replying_header_area_h =
                Layout::horizontal([Constraint::Fill(3), Constraint::Fill(1)]).split(replying_header_area);

            scroll_view.render_widget(
                Line::from(vec![
                    Span::from("IN REPLY TO ").accent(palette),
                    short_name_to_span(replying_node, false, palette).badge_accent(palette),
                    Span::from(format!(" {}", replying_node.long_name())),
                ]),
                replying_header_area_h[0],
            );

            if let Some(replying_message) = self.data.replying_message {
                scroll_view.render_widget(
                    Line::from(Span::from(humanize_datetime(to_local(replying_message.datetime))).muted(palette))
                        .right_aligned(),
                    replying_header_area_h[1],
                );
            }
        }

        // replying message
        if self.data.replying_message.is_some() {
            scroll_view.render_widget(replying_message_paragraph, replying_message_area);
        }

        // message
        let message_header_area_h =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(16), Constraint::Length(17)])
                .split(message_header_area);

        scroll_view.render_widget(
            Line::from(vec![
                Span::from("FROM ").accent(palette),
                short_name_to_span(self.data.node, self.data.is_my_node, palette),
                Span::from(format!(" {}", self.data.node.long_name())),
            ]),
            message_header_area_h[0],
        );

        scroll_view.render_widget(
            Line::from(if self.data.is_my_node {
                vec![delivery_state_to_span(
                    self.data.message.delivery_state.as_ref(),
                    palette,
                )]
            } else {
                hops_to_spans(self.data.message, self.data.is_my_node, palette)
            }),
            message_header_area_h[1],
        );

        scroll_view.render_widget(
            Line::from(Span::from(humanize_datetime(to_local(self.data.message.datetime))).muted(palette))
                .right_aligned(),
            message_header_area_h[2],
        );

        scroll_view.render_widget(message_paragraph, message_area);

        // images
        let image_areas = Layout::vertical(image_sizes.iter().flat_map(|size| {
            [
                Constraint::Length(1),           // gap
                Constraint::Length(1),           // image header
                Constraint::Length(size.height), // image
            ]
        }))
        .split(images_area);

        let image_count = image_sizes.len();

        for index in 0..image_count {
            let header = if image_count > 1 {
                format!("IM3 DECODED IMAGE {}/{}", index + 1, image_count)
            } else {
                "IM3 DECODED IMAGE".to_owned()
            };

            scroll_view.render_widget(Span::from(header).accent(palette), image_areas[index * 3 + 1]);
        }

        // reactions
        if has_reactions {
            scroll_view.render_widget(Span::from("REACTIONS ").accent(palette), reactions_header_area);

            let reactions_list_builder = ListBuilder::new(|context| {
                let item = ReactionWidget {
                    item: self.data.reactions.get(context.index).unwrap(),
                };

                (Themed::new(item, palette), 1)
            });

            let reactions_list = ListView::new(reactions_list_builder, self.data.reactions.len());

            scroll_view.render_stateful_widget(reactions_list, reactions_area, &mut state.reactions_list_state);
        }

        // meta
        scroll_view.render_widget(
            Span::from("─".repeat(line_area.width as usize)).muted(palette).dim(),
            line_area,
        );

        let meta_uuid_area_h = Layout::horizontal([Constraint::Length(12), Constraint::Fill(1)]).split(meta_uuid_area);
        let meta_packet_id_area_h =
            Layout::horizontal([Constraint::Length(12), Constraint::Fill(1)]).split(meta_packet_id_area);

        scroll_view.render_widget(Span::from("uuid").info(palette), meta_uuid_area_h[0]);
        scroll_view.render_widget(
            Span::from(self.data.message.id.to_string()).muted(palette),
            meta_uuid_area_h[1],
        );

        scroll_view.render_widget(Span::from("packet id").info(palette), meta_packet_id_area_h[0]);
        scroll_view.render_widget(
            Span::from(self.data.message.packet_id.to_string()).muted(palette),
            meta_packet_id_area_h[1],
        );

        // final render
        scroll_view.render(block_area, buf, &mut state.scroll_view_state);

        // images render
        let offset = state.scroll_view_state.offset();
        let viewport = Rect {
            width: content_size.width,
            ..block_area
        };

        for (index, sliced) in state.image_sliced().enumerate() {
            let image_area = image_areas[index * 3 + 2];

            let position = SignedPosition {
                x: (i32::from(image_area.x) - i32::from(offset.x)).clamp(i16::MIN.into(), i16::MAX.into()) as i16,
                y: (i32::from(image_area.y) - i32::from(offset.y)).clamp(i16::MIN.into(), i16::MAX.into()) as i16,
            };

            SlicedImage::new(sliced, position).render(viewport, buf);
        }
    }
}

pub struct MessageInfoWidgetData<'a> {
    node: &'a Node,
    message: &'a Message,
    reactions: Vec<ReactionItem<'a>>,
    replying_node: Option<&'a Node>,
    replying_message: Option<&'a Message>,
    is_my_node: bool,
}

impl<'a> MessageInfoWidgetData<'a> {
    pub fn new(message_id: Uuid, state: &'a State) -> Self {
        let message = state.messages.get(&message_id).expect_or_log("message should exist");

        let reactions: Vec<ReactionItem> = message
            .reactions
            .iter()
            .filter_map(|message_id| {
                let reaction = state.messages.get(message_id)?;
                let node = state.nodes.get(&reaction.from).unwrap_or(&UNKNOWN_NODE);

                Some(ReactionItem {
                    message: reaction,
                    node,
                    is_my_node: state.is_my_node(node.key),
                })
            })
            .collect();

        let replying_node = if !message.reply_id.is_nil() {
            state
                .messages
                .get(&message.reply_id)
                .map(|m| state.nodes.get(&m.from).unwrap_or(&UNKNOWN_NODE))
        } else {
            None
        };

        let replying_message = if !message.reply_id.is_nil() {
            state.messages.get(&message.reply_id)
        } else {
            None
        };

        let node = state.nodes.get(&message.from).unwrap_or(&UNKNOWN_NODE);

        Self {
            node,
            message,
            reactions,
            replying_node,
            replying_message,
            is_my_node: state.is_my_node(node.key),
        }
    }
}

struct ReactionWidget<'a> {
    pub item: &'a ReactionItem<'a>,
}

impl ThemedWidget for ReactionWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let [emoji_area, node_area, hops_area, date_area] = Layout::horizontal([
            Constraint::Length(5),
            Constraint::Fill(1),
            Constraint::Length(16),
            Constraint::Length(17),
        ])
        .areas(area);

        // emoji
        Line::from(Span::from(&self.item.message.text)).render(emoji_area, buf);

        // node
        Line::from(vec![
            short_name_to_span(self.item.node, self.item.is_my_node, palette),
            Span::from(" "),
            Span::from(self.item.node.long_name()),
        ])
        .render(node_area, buf);

        // hops, routing error
        Line::from(if self.item.is_my_node {
            vec![delivery_state_to_span(
                self.item.message.delivery_state.as_ref(),
                palette,
            )]
        } else {
            hops_to_spans(self.item.message, self.item.is_my_node, palette)
        })
        .render(hops_area, buf);

        // datetime
        Line::from(humanize_datetime(to_local(self.item.message.datetime)))
            .right_aligned()
            .muted(palette)
            .render(date_area, buf);
    }
}

pub enum MessageInfoWidgetEvent {
    CloseRequested,
    Consumed,
    Unhandled,
}

struct ReactionItem<'a> {
    pub message: &'a Message,
    pub node: &'a Node,
    pub is_my_node: bool,
}
