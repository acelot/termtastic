use crate::ui::theme::{Palette, ThemedStylize, ThemedWidget};

use ratatui::{
    prelude::*,
    widgets::{Paragraph, Wrap},
};

use crate::types::Hotkey;

pub struct HotkeysWidget {
    items: Vec<Hotkey>,
}

impl HotkeysWidget {
    pub fn new<I>(items: I) -> Self
    where
        I: IntoIterator<Item = Hotkey>,
    {
        Self {
            items: items.into_iter().collect(),
        }
    }

    fn paragraph(&self, palette: &Palette) -> Paragraph<'static> {
        let spans: Vec<Span<'static>> = self
            .items
            .iter()
            .flat_map(|Hotkey { key, alt, label }| {
                [
                    Some(Span::from(key.clone())),
                    alt.is_some().then_some(Span::from("/").muted(palette)),
                    alt.clone().map(Span::from),
                    Some(Span::from("\u{00A0}")),
                    Some(Span::from(label.clone()).muted(palette)),
                    Some(Span::from("\u{00A0} ")),
                ]
                .into_iter()
                .flatten()
            })
            .collect();

        Paragraph::new(Line::from(spans)).wrap(Wrap { trim: false })
    }

    pub fn height(&self, area: Rect, palette: &Palette) -> usize {
        self.paragraph(palette).line_count(area.width)
    }
}

impl ThemedWidget for HotkeysWidget {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        self.paragraph(palette).render(area, buf);
    }
}
