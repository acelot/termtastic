use crate::ui::theme::{Palette, ThemedStylize, ThemedWidget};

use ratatui::{
    prelude::*,
    widgets::{Paragraph, Wrap},
};

#[derive(Clone, Copy)]
enum PlaceholderRole {
    Default,
    Muted,
    Warning,
    Error,
}

pub struct PlaceholderWidget<'a> {
    text: Paragraph<'a>,
    role: PlaceholderRole,
}

impl<'a> PlaceholderWidget<'a> {
    pub fn new(text: Paragraph<'a>) -> Self {
        Self {
            text,
            role: PlaceholderRole::Default,
        }
    }

    pub fn dark_gray<T: Into<Text<'a>>>(text: T) -> Self {
        Self {
            text: Paragraph::new(text.into()).centered().wrap(Wrap { trim: false }),
            role: PlaceholderRole::Muted,
        }
    }

    pub fn yellow<T: Into<Text<'a>>>(text: T) -> Self {
        Self {
            text: Paragraph::new(text.into()).centered().wrap(Wrap { trim: false }),
            role: PlaceholderRole::Warning,
        }
    }

    pub fn red<T: Into<Text<'a>>>(text: T) -> Self {
        Self {
            text: Paragraph::new(text.into()).centered().wrap(Wrap { trim: false }),
            role: PlaceholderRole::Error,
        }
    }
}

impl ThemedWidget for PlaceholderWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let text = match self.role {
            PlaceholderRole::Default => self.text,
            PlaceholderRole::Muted => self.text.muted(palette),
            PlaceholderRole::Warning => self.text.warning(palette),
            PlaceholderRole::Error => self.text.error(palette),
        };

        let v = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Length(text.line_count(area.width) as u16),
            Constraint::Fill(1),
        ])
        .split(area);

        text.render(v[1], buf);
    }
}
