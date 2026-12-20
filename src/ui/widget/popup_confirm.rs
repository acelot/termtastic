use crate::ui::helpers::clear_area;
use crate::ui::theme::Palette;

use crate::ui::theme::ThemedWidget;
use crate::{types::Hotkey, ui::widget::HotkeysWidget};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Padding, Paragraph, Widget, Wrap},
};

pub struct PopupConfirmWidget {
    text: String,
    yes: String,
    no: String,
    width: u16,
    border_style: Style,
}

impl PopupConfirmWidget {
    pub fn new<S: Into<String>>(text: S, yes: S, no: S, width: u16, border_style: Style) -> Self {
        Self {
            text: text.into(),
            yes: yes.into(),
            no: no.into(),
            width,
            border_style,
        }
    }
}

impl ThemedWidget for PopupConfirmWidget {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let paragraph = Paragraph::new(self.text).wrap(Wrap { trim: false });
        let paragraph_height = paragraph.line_count(self.width - 8) as u16;
        let height = paragraph_height + 6;
        let popup_area = area.centered(Constraint::Length(self.width), Constraint::Length(height));

        let popup_block = Block::bordered()
            .border_type(BorderType::Thick)
            .border_style(self.border_style)
            .padding(Padding::symmetric(3, 1));

        let popup_block_area = popup_block.inner(popup_area);
        let v = Layout::vertical([
            Constraint::Length(paragraph_height),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(popup_block_area);

        clear_area(popup_area.outer(Margin::new(1, 0)), buf, palette);
        popup_block.render(popup_area, buf);

        paragraph.render(v[0], buf);

        HotkeysWidget::new([Hotkey::new("enter", &self.yes), Hotkey::new("esc", &self.no)]).render(v[2], buf, palette);
    }
}
