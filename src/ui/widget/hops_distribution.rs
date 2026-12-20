use crate::ui::theme::{Palette, ThemedStylize};
use crate::ui::theme::{Themed, ThemedStatefulWidget, ThemedWidget};

use std::{collections::HashMap, ops::Deref};

use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Borders, Padding},
};
use tui_widget_list::{ListBuilder, ListState, ListView};

use crate::state::State;

pub struct HopsDistributionWidget {
    data: HopsDistributionWidgetData,
}

#[derive(Default)]
pub struct HopsDistributionWidgetState {
    list_state: ListState,
}

impl HopsDistributionWidget {
    pub fn new(data: HopsDistributionWidgetData) -> Self {
        Self { data }
    }
}

impl ThemedStatefulWidget for HopsDistributionWidget {
    type State = HopsDistributionWidgetState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State, palette: &Palette) {
        let block = Block::new()
            .borders(Borders::all())
            .border_type(BorderType::Rounded)
            .border_style(Style::new().muted(palette))
            .padding(Padding::symmetric(1, 0))
            .title_top(" nodes per hop ");

        let block_area = block.inner(area);
        block.render(area, buf);

        let (hop_max_online, hop_max_total) =
            self.data
                .iter()
                .fold((0u32, 0u32), |(mut mo, mut mt), (_, (online, total))| {
                    if *online > mo {
                        mo = *online;
                    }

                    if *total > mt {
                        mt = *total;
                    }

                    (mo, mt)
                });

        let list_builder = ListBuilder::new(|context| {
            let (online, total) = self.data.get(&(context.index as u32)).unwrap();

            let item = ListItemWidget {
                index: context.index,
                online: *online,
                total: *total,
                hop_max_online,
                hop_max_total,
            };

            (Themed::new(item, palette), 1)
        });

        let list = ListView::new(list_builder, self.data.len());

        list.render(block_area, buf, &mut state.list_state);
    }
}

struct ListItemWidget {
    pub index: usize,
    pub online: u32,
    pub total: u32,
    pub hop_max_online: u32,
    pub hop_max_total: u32,
}

impl ThemedWidget for ListItemWidget {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let max_online_digits = self.hop_max_online.checked_ilog10().unwrap_or(0) as u16 + 1;
        let max_total_digits = self.hop_max_total.checked_ilog10().unwrap_or(0) as u16 + 1;

        let [hop_area, gauge_area, _, online_area, _, total_area] = Layout::horizontal([
            Constraint::Length(3),
            Constraint::Fill(1),
            Constraint::Length(2),
            Constraint::Length(max_online_digits),
            Constraint::Length(1),
            Constraint::Length(max_total_digits),
        ])
        .areas(area);

        Span::from(if self.index > 0 {
            self.index.to_string()
        } else {
            "*".to_owned()
        })
        .render(hop_area, buf);

        let online_percent = self.online as f32 * 100.0 / self.hop_max_total as f32;
        let total_percent = self.total as f32 * 100.0 / self.hop_max_total as f32;
        let online_width: usize = (gauge_area.width as f32 * online_percent / 100.0).round() as usize;
        let total_width: usize = (gauge_area.width as f32 * total_percent / 100.0).round() as usize;

        Line::from(vec![
            Span::from("■".repeat(online_width)).success(palette),
            Span::from("■".repeat(total_width.saturating_sub(online_width)))
                .muted(palette)
                .dim(),
        ])
        .render(gauge_area, buf);

        Line::from(Span::from(self.online.to_string()).success(palette))
            .right_aligned()
            .render(online_area, buf);

        Line::from(Span::from(self.total.to_string()).muted(palette))
            .right_aligned()
            .render(total_area, buf);
    }
}

pub struct HopsDistributionWidgetData(HashMap<u32, (u32, u32)>);

impl Deref for HopsDistributionWidgetData {
    type Target = HashMap<u32, (u32, u32)>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<&State> for HopsDistributionWidgetData {
    fn from(value: &State) -> Self {
        Self(value.nodes.iter().fold(
            HashMap::from([
                (0, (0, 0)),
                (1, (0, 0)),
                (2, (0, 0)),
                (3, (0, 0)),
                (4, (0, 0)),
                (5, (0, 0)),
                (6, (0, 0)),
                (7, (0, 0)),
            ]),
            |mut acc, (_, node)| {
                if let Some(hops) = node.hops {
                    acc.entry(hops).and_modify(|(online, total)| {
                        if node.is_online() {
                            *online += 1;
                        }

                        *total += 1;
                    });
                }

                acc
            },
        ))
    }
}
