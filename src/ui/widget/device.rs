use crate::ui::theme::{Palette, ThemedStylize, ThemedWidget};

use itertools::Itertools;
use ratatui::prelude::*;

use crate::types::Device;

pub struct DeviceWidget<'a> {
    device: &'a Device,
    is_selected: bool,
    centered: bool,
}

impl<'a> DeviceWidget<'a> {
    pub fn new(device: &'a Device, is_selected: bool, centered: bool) -> Self {
        Self {
            device,
            is_selected,
            centered,
        }
    }
}

impl ThemedWidget for DeviceWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let modifier = if self.is_selected {
            Modifier::REVERSED
        } else {
            Modifier::empty()
        };

        let spans = match self.device {
            Device::Ble { name, address, id } => vec![
                Span::from(" BLE ").badge_primary(palette),
                Span::from(format!(
                    " {} ",
                    [name, id, &Some(address.to_string())].into_iter().flatten().join(" – ")
                ))
                .add_modifier(modifier),
            ],
            Device::Tcp { name, address } => vec![
                Span::from(" TCP ").badge_success(palette),
                Span::from(format!(
                    " {} ",
                    [name, &Some(address.to_string())].into_iter().flatten().join(" – ")
                ))
                .add_modifier(modifier),
            ],
            Device::Serial { name, address } => vec![
                Span::from(" COM ").badge_accent(palette),
                Span::from(format!(
                    " {} ",
                    [name, &Some(address.to_string())].into_iter().flatten().join(" – ")
                ))
                .add_modifier(modifier),
            ],
        };

        let mut line = Line::from(spans);

        if self.centered {
            line = line.centered();
        }

        line.render(area, buf);
    }
}
