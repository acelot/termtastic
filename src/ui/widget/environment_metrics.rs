use crate::ui::theme::{Palette, ThemedStylize, ThemedWidget};

use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Borders, Padding},
};

use crate::{
    state::State,
    ui::widget::{FontWidget, PlaceholderWidget},
};

pub struct EnvironmentMetricsWidget {
    data: EnvironmentMetricsWidgetData,
}

impl EnvironmentMetricsWidget {
    pub fn new(data: EnvironmentMetricsWidgetData) -> Self {
        Self { data }
    }
}

impl ThemedWidget for EnvironmentMetricsWidget {
    fn render(self, area: Rect, buf: &mut Buffer, palette: &Palette) {
        let block = Block::new()
            .borders(Borders::all())
            .border_type(BorderType::Rounded)
            .border_style(Style::new().muted(palette))
            .padding(Padding::symmetric(1, 0))
            .title_top(" environment metrics ");

        let block_area = block.inner(area);
        block.render(area, buf);

        if self.data.is_empty() {
            PlaceholderWidget::dark_gray("no data").render(block_area, buf, palette);
            return;
        }

        let temperature_formatted = if let Some(temperature) = self.data.temperature {
            &format!("{:.0}", temperature)
        } else {
            "-"
        };

        let num_widget = if block_area.height > 8 {
            FontWidget::large_bold(temperature_formatted, 1)
        } else {
            FontWidget::medium_bold(temperature_formatted, 0)
        };

        let (num_widget_width, num_widget_height) = num_widget.size();

        let [top_area, _, middle_area, _, bottom_area] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(num_widget_height),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(block_area);

        let [top_left_area, top_right_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(top_area);

        let [bottom_left_area, bottom_right_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(bottom_area);

        let [_, temp_area, _] = Layout::horizontal([
            Constraint::Min(0),
            Constraint::Length(num_widget_width),
            Constraint::Min(0),
        ])
        .areas(middle_area);

        if let Some(pressure) = self.data.pressure {
            Line::from(vec![
                Span::from(format!("{:.1}", pressure)),
                Span::from(" hPa").muted(palette),
            ])
            .render(top_left_area, buf);
        }

        if let Some(humidity) = self.data.humidity {
            Line::from(vec![
                Span::from(format!("💧 {:.1}", humidity)),
                Span::from(" %").muted(palette),
            ])
            .right_aligned()
            .render(top_right_area, buf);
        }

        num_widget.render(temp_area, buf);

        Line::from(Span::from("°C").muted(palette)).render(bottom_left_area, buf);

        if let Some(iaq) = self.data.iaq {
            let iaq_span = match iaq {
                0..=100 => Span::from(iaq.to_string()).success(palette),
                101..=200 => Span::from(iaq.to_string()).warning(palette),
                201..=250 => Span::from(iaq.to_string()).error(palette),
                251..=350 => Span::from(iaq.to_string()).accent(palette),
                _ => Span::from(iaq.to_string()).foreground(palette),
            };
            let iaq_span = if iaq <= 350 {
                iaq_span.background(palette)
            } else {
                iaq_span.error_background(palette)
            };

            Line::from(vec![Span::from("🌿 "), iaq_span, Span::from(" VOC").muted(palette)])
                .right_aligned()
                .render(bottom_right_area, buf);
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct EnvironmentMetricsWidgetData {
    pressure: Option<f32>,
    temperature: Option<f32>,
    humidity: Option<f32>,
    iaq: Option<u32>,
}

impl EnvironmentMetricsWidgetData {
    fn is_empty(&self) -> bool {
        self.pressure.is_none() && self.temperature.is_none() && self.humidity.is_none()
    }
}

impl From<&State> for EnvironmentMetricsWidgetData {
    fn from(value: &State) -> Self {
        let Some(metrics) = value
            .my_node_key
            .and_then(|key| value.nodes_last_telemetry.get(&key))
            .and_then(|telemetry| telemetry.environment_metrics.as_ref())
            .map(|telemetry| &telemetry.data)
        else {
            return Self::default();
        };

        Self {
            pressure: metrics.barometric_pressure,
            temperature: metrics.temperature,
            humidity: metrics.relative_humidity,
            iaq: metrics.iaq,
        }
    }
}
