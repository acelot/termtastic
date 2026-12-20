use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style, Styled},
    text::{Line, Span, Text},
    widgets::{Block, Paragraph, StatefulWidget, Widget},
};
use serde::{Deserialize, Serialize};
use strum::{Display, EnumIter, EnumString};

include!(concat!(env!("OUT_DIR"), "/themes.rs"));

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    bg: Color,
    fg: Color,
    muted: Color,
    accent: Color,
    primary: Color,
    info: Color,
    success: Color,
    warning: Color,
    error: Color,
    error_fg: Color,
    changed: Color,
    selection_fg: Color,
    selection_bg: Color,
    selection_changed_fg: Color,
    selection_changed_bg: Color,
    border: Color,
    border_focused: Color,
}

impl Palette {
    pub fn base_style(&self) -> Style {
        Style::new().fg(self.fg).bg(self.bg)
    }

    pub fn contrast(&self, bg: Color) -> Color {
        contrast_fg(bg, self.bg, self.fg)
    }
}

const fn contrast_fg(bg: Color, palette_bg: Color, palette_fg: Color) -> Color {
    let bg_luminance = luminance(bg);
    let bg_diff = luminance(palette_bg).abs_diff(bg_luminance);
    let fg_diff = luminance(palette_fg).abs_diff(bg_luminance);

    if fg_diff > bg_diff {
        palette_fg
    } else {
        palette_bg
    }
}

const fn luminance(color: Color) -> u32 {
    match color {
        Color::Rgb(r, g, b) => 299 * r as u32 + 587 * g as u32 + 114 * b as u32,
        Color::Reset => 128_000,
        Color::Black => 0,
        Color::Red => 299 * 255,
        Color::Green => 587 * 255,
        Color::Yellow => 886 * 255,
        Color::Blue => 114 * 255,
        Color::Magenta => 413 * 255,
        Color::Cyan => 701 * 255,
        Color::Gray => 128_000,
        Color::DarkGray => 64_000,
        Color::LightRed => 299 * 255 + 587 * 128 + 114 * 128,
        Color::LightGreen => 299 * 128 + 587 * 255 + 114 * 128,
        Color::LightYellow => 299 * 255 + 587 * 255 + 114 * 128,
        Color::LightBlue => 299 * 128 + 587 * 128 + 114 * 255,
        Color::LightMagenta => 299 * 255 + 587 * 128 + 114 * 255,
        Color::LightCyan => 299 * 128 + 587 * 255 + 114 * 255,
        Color::White => 255_000,
        _ => 0,
    }
}

impl Theme {
    pub fn palette(self) -> Palette {
        theme_palette(self)
    }
}

pub fn apply_theme_colors(area: Rect, buf: &mut Buffer, palette: &Palette) {
    if palette.fg == Color::Reset && palette.bg == Color::Reset {
        return;
    }

    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                if cell.fg == Color::Reset {
                    cell.fg = palette.fg;
                }
                if cell.bg == Color::Reset {
                    cell.bg = palette.bg;
                }
            }
        }
    }
}

pub trait ThemedStylize: Sized {
    type Output;

    fn with_style<F: FnOnce(Style) -> Style>(self, f: F) -> Self::Output;

    fn foreground(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.fg))
    }

    fn background(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.bg(palette.bg))
    }

    fn border(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.border))
    }

    fn border_focused(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.border_focused))
    }

    fn muted(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.muted))
    }

    fn accent(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.accent))
    }

    fn primary(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.primary))
    }

    fn info(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.info))
    }

    fn success(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.success))
    }

    fn warning(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.warning))
    }

    fn error(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.error))
    }

    fn error_background(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.bg(palette.error))
    }

    fn changed(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.changed))
    }

    fn selection(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.selection_fg).bg(palette.selection_bg))
    }

    fn selection_changed(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.selection_changed_fg).bg(palette.selection_changed_bg))
    }

    fn error_badge(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.error_fg).bg(palette.error))
    }

    fn badge_primary(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.contrast(palette.primary)).bg(palette.primary))
    }

    fn badge_accent(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.contrast(palette.accent)).bg(palette.accent))
    }

    fn badge_success(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.contrast(palette.success)).bg(palette.success))
    }

    fn badge_warning(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.contrast(palette.warning)).bg(palette.warning))
    }

    fn badge_error(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.contrast(palette.error)).bg(palette.error))
    }

    fn badge_muted(self, palette: &Palette) -> Self::Output {
        self.with_style(|s| s.fg(palette.contrast(palette.muted)).bg(palette.muted))
    }
}

impl ThemedStylize for Style {
    type Output = Style;

    fn with_style<F: FnOnce(Style) -> Style>(self, f: F) -> Self::Output {
        f(self)
    }
}

macro_rules! impl_themed_stylize {
    ($ty:ident) => {
        impl<'a> ThemedStylize for $ty<'a> {
            type Output = $ty<'a>;

            fn with_style<F: FnOnce(Style) -> Style>(self, f: F) -> Self::Output {
                let style = f(Styled::style(&self));
                Styled::set_style(self, style)
            }
        }
    };
}

impl_themed_stylize!(Span);
impl_themed_stylize!(Line);
impl_themed_stylize!(Text);
impl_themed_stylize!(Paragraph);
impl_themed_stylize!(Block);

impl<'a> ThemedStylize for &'a str {
    type Output = Span<'a>;

    fn with_style<F: FnOnce(Style) -> Style>(self, f: F) -> Self::Output {
        let style = f(Styled::style(&self));
        Styled::set_style(self, style)
    }
}

impl ThemedStylize for String {
    type Output = Span<'static>;

    fn with_style<F: FnOnce(Style) -> Style>(self, f: F) -> Self::Output {
        let style = f(Styled::style(&self));
        Styled::set_style(self, style)
    }
}

pub trait ThemedWidget {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette);
}

pub trait ThemedStatefulWidget {
    type State;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State, palette: &Palette);
}

pub struct Themed<W> {
    widget: W,
    palette: Palette,
}

impl<W> Themed<W> {
    pub fn new(widget: W, palette: &Palette) -> Self {
        Self {
            widget,
            palette: *palette,
        }
    }
}

impl<W: ThemedWidget> Widget for Themed<W> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.widget.render(area, buf, &self.palette);
    }
}

impl<W: ThemedStatefulWidget> StatefulWidget for Themed<W> {
    type State = W::State;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        self.widget.render(area, buf, state, &self.palette);
    }
}
