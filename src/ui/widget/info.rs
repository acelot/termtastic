use crate::ui::theme::{Palette, ThemedStylize, ThemedWidget};

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::{Paragraph, Widget},
};

#[derive(Clone)]
pub struct InfoWidget<'a> {
    pub title: &'a str,
    pub value: Line<'a>,
}

impl<'a> InfoWidget<'a> {
    pub fn new(title: &'a str, value: impl Into<Line<'a>>) -> Self {
        Self {
            title,
            value: value.into(),
        }
    }
}

impl ThemedWidget for InfoWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        Paragraph::new(vec![Line::from(Span::from(self.title).muted(palette)), self.value]).render(area, buf);
    }
}
