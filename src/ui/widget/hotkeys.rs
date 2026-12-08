use ratatui::{
    prelude::*,
    widgets::{Paragraph, Widget, Wrap},
};

use crate::types::Hotkey;

pub struct HotkeysWidget<'a> {
    paragraph: Paragraph<'a>,
}

impl<'a> HotkeysWidget<'a> {
    pub fn new<I>(items: I) -> Self
    where
        I: IntoIterator<Item = Hotkey>,
    {
        let spans: Vec<Span> = items
            .into_iter()
            .flat_map(|Hotkey { key, alt, label }| {
                [
                    Some(Span::from(key.clone())),
                    alt.is_some().then_some(Span::from("/").dark_gray()),
                    alt.map(Span::from),
                    Some(Span::from("\u{00A0}")),
                    Some(Span::from(label.clone()).dark_gray()),
                    Some(Span::from("\u{00A0} ")),
                ]
                .into_iter()
                .flatten()
            })
            .collect();

        let paragraph = Paragraph::new(Line::from(spans)).wrap(Wrap { trim: false });

        Self { paragraph }
    }

    pub fn height(&self, area: Rect) -> usize {
        self.paragraph.line_count(area.width)
    }
}

impl<'a> Widget for HotkeysWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer)
    where
        Self: Sized,
    {
        self.paragraph.render(area, buf);
    }
}
