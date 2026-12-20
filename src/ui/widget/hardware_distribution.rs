use crate::ui::theme::{Palette, ThemedStylize};
use crate::ui::theme::{Themed, ThemedStatefulWidget, ThemedWidget};

use ordermap::OrderMap;
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Borders, Padding},
};
use tui_widget_list::{ListBuilder, ListState, ListView};

use crate::{state::State, ui::widget::PlaceholderWidget};

pub struct HardwareDistributionWidget {
    data: HardwareDistributionWidgetData,
}

#[derive(Default)]
pub struct HardwareDistributionWidgetState {
    list_state: ListState,
}

impl HardwareDistributionWidget {
    pub fn new(data: HardwareDistributionWidgetData) -> Self {
        Self { data }
    }
}

impl ThemedStatefulWidget for HardwareDistributionWidget {
    type State = HardwareDistributionWidgetState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State, palette: &Palette) {
        let block = Block::new()
            .borders(Borders::all())
            .border_type(BorderType::Rounded)
            .border_style(Style::new().muted(palette))
            .padding(Padding::symmetric(1, 0))
            .title_top(" top HW models ");

        let block_area = block.inner(area);
        block.render(area, buf);

        if self.data.stat.is_empty() {
            PlaceholderWidget::dark_gray("no data").render(block_area, buf, palette);
            return;
        };

        let online_length = self.data.max_online.checked_ilog10().unwrap_or(0) as u16 + 1;
        let total_length = self.data.max_total.checked_ilog10().unwrap_or(0) as u16 + 1;

        let list_builder = ListBuilder::new(|context| {
            let (hw, (online, total)) = self.data.stat.get_index(context.index).unwrap();

            let item = ListItemWidget {
                index: context.index,
                hw,
                online: *online,
                total: *total,
                online_length,
                total_length,
            };

            (Themed::new(item, palette), 1)
        });

        let list = ListView::new(list_builder, self.data.stat.len());

        list.render(block_area, buf, &mut state.list_state);
    }
}

struct ListItemWidget<'a> {
    pub index: usize,
    pub hw: &'a String,
    pub online: u32,
    pub total: u32,
    pub online_length: u16,
    pub total_length: u16,
}

impl<'a> ThemedWidget for ListItemWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let h = Layout::horizontal([
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(2),
            Constraint::Length(self.online_length),
            Constraint::Length(1),
            Constraint::Length(self.total_length),
        ])
        .split(area);

        Span::from((self.index + 1).to_string())
            .muted(palette)
            .dim()
            .render(h[0], buf);

        Span::from(self.hw).accent(palette).render(h[2], buf);

        Line::from(Span::from(self.online.to_string()).success(palette))
            .right_aligned()
            .render(h[4], buf);

        Line::from(Span::from(self.total.to_string()).muted(palette))
            .right_aligned()
            .render(h[6], buf);
    }
}

pub struct HardwareDistributionWidgetData {
    stat: OrderMap<String, (u32, u32)>,
    max_online: u32,
    max_total: u32,
}

impl From<&State> for HardwareDistributionWidgetData {
    fn from(value: &State) -> Self {
        let mut stat: OrderMap<String, (u32, u32)> = OrderMap::new();

        for node in value.nodes.values() {
            let (online, total) = stat.entry(node.hw_model()).or_default();

            *total += 1;

            if node.is_online() {
                *online += 1;
            }
        }

        stat.sort_by(|_, (_, t1), _, (_, t2)| t1.cmp(t2).reverse());

        let max_online = stat.values().map(|(online, _)| *online).max().unwrap_or(0);
        let max_total = stat.values().map(|(_, total)| *total).max().unwrap_or(0);

        Self {
            stat,
            max_online,
            max_total,
        }
    }
}
