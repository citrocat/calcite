use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Mesh, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Vec2, pos2,
};

use super::memory;
use super::theme::{Theme, tint};
use crate::gui::Link;
use crate::gui::settings::{StatsSettings, Texts};

const NANOS_PER_MILLI: f32 = 1_000_000.0;
const MIB: f32 = 1024.0 * 1024.0;
const MIB_PER_GIB: f32 = 1024.0;
const PERCENT: f32 = 100.0;
const MILLIS_PER_SECOND: f32 = 1000.0;
const FILL_STRENGTH: u8 = 58;

pub struct Stats {
    settings: StatsSettings,
    memory: VecDeque<f32>,
    ticks: VecDeque<f32>,
    used_mib: f32,
    peak_mib: f32,
    total_mib: f32,
    millis: f32,
    next: Instant,
}

struct Metric<'a> {
    title: &'a str,
    badge: String,
    badge_colour: Color32,
    value: String,
    subvalue: String,
    colour: Color32,
    history: &'a VecDeque<f32>,
    floor: f32,
    ratio: Option<f32>,
    guide: Option<f32>,
}

impl Stats {
    pub fn new(settings: &StatsSettings) -> Stats {
        let samples = settings.samples;
        Stats {
            settings: settings.clone(),
            memory: VecDeque::with_capacity(samples),
            ticks: VecDeque::with_capacity(samples),
            used_mib: 0.0,
            peak_mib: 0.0,
            total_mib: 0.0,
            millis: 0.0,
            next: Instant::now(),
        }
    }

    pub fn sample(&mut self, link: &Link) {
        let now = Instant::now();
        if now < self.next {
            return;
        }
        self.next = now + Duration::from_millis(self.settings.interval_millis);
        let (used, total) = memory::read().map_or((0, 0), |memory| (memory.used, memory.total));
        self.used_mib = used as f32 / MIB;
        self.peak_mib = self.peak_mib.max(self.used_mib);
        self.total_mib = total as f32 / MIB;
        self.millis = link.average_tick_nanos() as f32 / NANOS_PER_MILLI;
        push(&mut self.memory, self.used_mib, self.settings.samples);
        push(&mut self.ticks, self.millis, self.settings.samples);
    }

    pub fn show(&self, ui: &mut egui::Ui, theme: &Theme, texts: &Texts) {
        let gap = f32::from(theme.layout.gap);
        let used = format!("{:.0}", self.used_mib);
        let (memory_badge, mem_ratio) = if self.total_mib > 0.0 {
            let ratio = (self.used_mib / self.total_mib).clamp(0.0, 1.0);
            let share = format!("{:.1}", ratio * PERCENT);
            let badge = texts
                .memory_detail
                .replace("{share}", &share)
                .replace("{total}", &format!("{:.0}", self.total_mib / MIB_PER_GIB));
            (badge, Some(ratio))
        } else {
            (String::new(), None)
        };
        let peak_text = if self.peak_mib > 0.0 {
            format!("peak {:.0} MB", self.peak_mib)
        } else {
            String::new()
        };
        let memory = Metric {
            title: &texts.memory,
            badge: memory_badge,
            badge_colour: theme.dim,
            value: texts.memory_value.replace("{used}", &used),
            subvalue: peak_text,
            colour: theme.info,
            history: &self.memory,
            floor: self.settings.memory_floor_mb,
            ratio: mem_ratio,
            guide: None,
        };
        self.metric(ui, theme, &memory);
        ui.add_space(gap);

        let tps = MILLIS_PER_SECOND / self.millis.max(self.settings.budget_millis);
        let tick_colour = self.tick_colour(theme);
        let tick_ratio = (self.millis / self.settings.budget_millis).clamp(0.0, 1.0);
        let tick = Metric {
            title: &texts.tick,
            badge: texts.tick_detail.replace("{tps}", &format!("{tps:.1}")),
            badge_colour: tick_colour,
            value: texts.tick_value.replace("{millis}", &format!("{:.2}", self.millis)),
            subvalue: format!("/ {:.0} ms", self.settings.budget_millis),
            colour: tick_colour,
            history: &self.ticks,
            floor: self.settings.tick_floor_millis,
            ratio: Some(tick_ratio),
            guide: Some(self.settings.warn_millis),
        };
        self.metric(ui, theme, &tick);
        ui.add_space(gap);
    }

    fn tick_colour(&self, theme: &Theme) -> Color32 {
        if self.millis >= self.settings.budget_millis {
            theme.error
        } else if self.millis >= self.settings.warn_millis {
            theme.warn
        } else {
            theme.accent
        }
    }

    fn metric(&self, ui: &mut egui::Ui, theme: &Theme, metric: &Metric) {
        theme.card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(metric.title).font(theme.small_bold()).color(theme.dim));
                if !metric.badge.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let is_status = metric.badge_colour != theme.dim;
                        let fill = if is_status { tint(metric.badge_colour, 28) } else { theme.elevated };
                        let stroke = if is_status { tint(metric.badge_colour, 78) } else { theme.border };
                        let text_col = if is_status { metric.badge_colour } else { theme.dim };
                        theme.pill(fill, stroke, 7, 2).show(ui, |ui| {
                            ui.label(RichText::new(&metric.badge).font(theme.small()).color(text_col));
                        });
                    });
                }
            });

            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new(&metric.value).font(theme.bold(theme.layout.value_size)).color(theme.text));
                if !metric.subvalue.is_empty() {
                    ui.label(RichText::new(&metric.subvalue).font(theme.small()).color(theme.muted));
                }
            });

            if let Some(ratio) = metric.ratio {
                ui.add_space(4.0);
                let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
                let radius = CornerRadius::same(2);
                ui.painter().rect_filled(bar_rect, radius, theme.well);
                let fill_w = (bar_rect.width() * ratio).max(if ratio > 0.0 { 3.0 } else { 0.0 });
                let filled = Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
                ui.painter().rect_filled(filled, radius, metric.colour);
            }

            ui.add_space(6.0);
            self.graph(ui, theme, metric);
        });
    }

    fn graph(&self, ui: &mut egui::Ui, theme: &Theme, metric: &Metric) {
        let outer_h = theme.layout.graph_height + 10.0;
        let (outer, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), outer_h), Sense::hover());
        let painter = ui.painter_at(outer);
        let radius = CornerRadius::same(7);
        painter.rect_filled(outer, radius, theme.well);
        painter.rect_stroke(outer, radius, Stroke::new(1.0, theme.well_border), StrokeKind::Inside);

        let rect = outer.shrink2(Vec2::new(7.0, 6.0));
        let grid_stroke = Stroke::new(1.0, tint(theme.border, 120));
        for step in [0.33_f32, 0.66_f32] {
            let y = rect.top() + rect.height() * step;
            painter.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], grid_stroke);
        }

        let top = metric.history.iter().copied().fold(0.0, f32::max) * self.settings.headroom;
        let scale = top.max(metric.floor);

        if let Some(guide) = metric.guide
            && guide < scale
        {
            let y = rect.bottom() - (guide / scale).clamp(0.0, 1.0) * rect.height();
            painter.line_segment(
                [pos2(rect.left(), y), pos2(rect.right(), y)],
                Stroke::new(1.0, tint(theme.warn, 90)),
            );
        }

        if metric.history.is_empty() {
            return;
        }
        let step = rect.width() / (self.settings.samples.saturating_sub(1).max(1)) as f32;
        let skipped = self.settings.samples.saturating_sub(metric.history.len());
        let points: Vec<_> = metric
            .history
            .iter()
            .enumerate()
            .map(|(index, &value)| {
                let x = rect.left() + (skipped + index) as f32 * step;
                let y = rect.bottom() - (value / scale).clamp(0.0, 1.0) * rect.height();
                pos2(x, y)
            })
            .collect();

        if points.len() >= 2 {
            let mut mesh = Mesh::default();
            let top_fill = tint(metric.colour, FILL_STRENGTH);
            let bottom_fill = tint(metric.colour, 4);
            for (index, point) in points.iter().enumerate() {
                mesh.colored_vertex(*point, top_fill);
                mesh.colored_vertex(pos2(point.x, rect.bottom()), bottom_fill);
                if index > 0 {
                    let base = (index * 2) as u32;
                    mesh.add_triangle(base - 2, base - 1, base);
                    mesh.add_triangle(base - 1, base + 1, base);
                }
            }
            painter.add(Shape::mesh(mesh));
            painter.line(points.clone(), Stroke::new(theme.layout.graph_line, metric.colour));
        }

        if let Some(&last) = points.last() {
            painter.circle_filled(last, 4.5, tint(metric.colour, 55));
            painter.circle_filled(last, 2.2, metric.colour);
        }
    }
}

fn push(history: &mut VecDeque<f32>, value: f32, samples: usize) {
    if history.len() == samples {
        history.pop_front();
    }
    history.push_back(value);
}
