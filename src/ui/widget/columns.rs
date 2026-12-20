use crate::ui::theme::{Palette, ThemedWidget};

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
};

#[derive(Clone)]
pub struct ColumnsWidget<T, const N: usize> {
    pub cols: [Option<T>; N],
}

impl<T, const N: usize> ColumnsWidget<T, N> {
    pub fn new(cols: [Option<T>; N]) -> Self {
        Self { cols }
    }
}

impl<T: ThemedWidget, const N: usize> ThemedWidget for ColumnsWidget<T, N> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        if N == 0 {
            return;
        }

        let columns = Layout::horizontal([Constraint::Fill(1); N]).split(area);

        for (col, area) in self.cols.into_iter().zip(columns.iter()) {
            if let Some(widget) = col {
                widget.render(*area, buf, palette);
            }
        }
    }
}
