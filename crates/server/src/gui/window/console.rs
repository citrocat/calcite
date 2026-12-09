use std::collections::VecDeque;

use eframe::egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Frame, Key, Label, Layout, Margin, RichText,
    ScrollArea, Sense, Stroke, TextEdit, TextStyle,
};

use super::buttons::{self, Tone};
use super::theme::{Theme, lighten, tint};
use crate::gui::settings::GuiSettings;
use crate::gui::{Completion, Link};
use crate::messages::{Event, EventSender};

const STAMP_END: &str = "]: ";
const WARN: &str = "WARN";
const ERROR: &str = "ERROR";
const ECHO_PREFIX: &str = "> ";
const SEARCH_WIDTH: f32 = 210.0;
const INPUT_ID: &str = "command";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Info,
    Warn,
    Error,
    Command,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Filter {
    #[default]
    All,
    Warn,
    Error,
}

struct Line {
    time: String,
    badge: &'static str,
    text: String,
    lower: String,
    level: Level,
}

struct Cycle {
    completion: Completion,
    index: usize,
    applied: String,
}

pub struct Console {
    lines: VecDeque<Line>,
    max_lines: usize,
    filter: Filter,
    search: String,
    input: String,
    requested: String,
    cycle: Option<Cycle>,
    sent: VecDeque<String>,
    max_sent: usize,
    recalled: Option<usize>,
}

impl Console {
    pub fn new(max_lines: usize, max_sent: usize) -> Console {
        Console {
            lines: VecDeque::new(),
            max_lines,
            filter: Filter::All,
            search: String::new(),
            input: String::new(),
            requested: String::new(),
            cycle: None,
            sent: VecDeque::new(),
            max_sent,
            recalled: None,
        }
    }

    pub fn add(&mut self, chunk: &str) {
        let mut level = Level::Info;
        let mut time = String::new();
        for (index, part) in chunk.trim_end_matches('\n').split('\n').enumerate() {
            let (stamp, text) = match part.find(STAMP_END).filter(|_| index == 0 && part.starts_with('[')) {
                Some(end) => part.split_at(end + STAMP_END.len()),
                None => ("", part),
            };
            if !stamp.is_empty() {
                level = level_of(stamp);
                time = extract_time(stamp);
            }
            let badge = match level {
                Level::Info => "INFO ",
                Level::Warn => "WARN ",
                Level::Error => "ERR  ",
                Level::Command => "CMD  ",
            };
            self.push_line(Line {
                time: if stamp.is_empty() { String::new() } else { time.clone() },
                badge: if stamp.is_empty() { "     " } else { badge },
                text: text.to_owned(),
                lower: part.to_lowercase(),
                level,
            });
        }
    }

    fn push_line(&mut self, line: Line) {
        if self.lines.len() == self.max_lines {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        settings: &GuiSettings,
        link: &Link,
        events: &EventSender,
    ) {
        let texts = &settings.texts;
        let gap = f32::from(theme.layout.gap);

        let warn_count = self.lines.iter().filter(|l| l.level == Level::Warn).count();
        let err_count = self.lines.iter().filter(|l| l.level == Level::Error).count();

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new(&texts.console).font(theme.small_bold()).color(theme.dim));
            theme.pill(theme.elevated, theme.border, 7, 2).show(ui, |ui| {
                ui.label(RichText::new(self.lines.len().to_string()).font(theme.small()).color(theme.dim));
            });

            ui.add_space(4.0);
            filter_chip(ui, theme, "All", None, theme.accent, self.filter == Filter::All, || {
                self.filter = Filter::All;
            });
            filter_chip(ui, theme, "Warn", Some(warn_count), theme.warn, self.filter == Filter::Warn, || {
                self.filter = if self.filter == Filter::Warn { Filter::All } else { Filter::Warn };
            });
            filter_chip(ui, theme, "Error", Some(err_count), theme.error, self.filter == Filter::Error, || {
                self.filter = if self.filter == Filter::Error { Filter::All } else { Filter::Error };
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                theme.search(ui, "log search", &mut self.search, &texts.search_log, SEARCH_WIDTH);
                if !self.lines.is_empty()
                    && buttons::styled_button(ui, theme, None, "Clear", Tone::Ghost).clicked()
                {
                    self.lines.clear();
                }
            });
        });

        ui.add_space(gap * 0.65);
        let font = FontId::monospace(theme.layout.log_size);
        let row = ui.text_style_height(&TextStyle::Monospace) + 4.0;
        let completion = self.shown_completion(link);
        let hints_h = if completion.is_some() { row + 12.0 } else { 0.0 };
        let input_h = row + 24.0 + hints_h;
        let log_height = (ui.available_height() - input_h).max(row * 2.0);

        let query = self.search.trim().to_lowercase();
        let shown: Vec<&Line> = self
            .lines
            .iter()
            .filter(|line| match self.filter {
                Filter::All => true,
                Filter::Warn => line.level == Level::Warn,
                Filter::Error => line.level == Level::Error,
            })
            .filter(|line| query.is_empty() || line.lower.contains(&query))
            .collect();

        theme.well().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height((log_height - 16.0).max(row));
            ScrollArea::both()
                .id_salt("log")
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show_rows(ui, row, shown.len(), |ui, rows| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for line in &shown[rows] {
                        render_log_row(ui, line, theme, &font);
                    }
                });
        });

        if let Some((comp, selected)) = &completion {
            ui.add_space(6.0);
            if let Some(chosen) = self.hints(ui, theme, settings.suggestions_shown, comp, *selected, &font) {
                self.apply_option(comp, chosen);
                ui.ctx().memory_mut(|mem| mem.request_focus(ui.make_persistent_id(INPUT_ID)));
            }
        }

        ui.add_space(6.0);
        self.input(ui, theme, &texts.command_hint, font, link, events);
    }

    fn shown_completion(&self, link: &Link) -> Option<(Completion, Option<usize>)> {
        if let Some(cycle) = self.cycle.as_ref().filter(|cycle| cycle.applied == self.input) {
            return Some((cycle.completion.clone(), Some(cycle.index)));
        }
        link.completion_for(&self.input)
            .filter(|completion| !completion.options.is_empty() && !self.input.is_empty())
            .map(|completion| (completion, None))
    }

    fn hints(
        &self,
        ui: &mut egui::Ui,
        theme: &Theme,
        limit: usize,
        completion: &Completion,
        selected: Option<usize>,
        font: &FontId,
    ) -> Option<usize> {
        let mut clicked = None;
        let first = selected.map_or(0, |index| (index + 1).saturating_sub(limit));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("Tab").font(theme.small()).color(theme.muted));
            for (index, option) in completion.options.iter().enumerate().skip(first).take(limit) {
                let active = Some(index) == selected;
                let fill = if active { tint(theme.accent, 36) } else { theme.elevated };
                let stroke = if active { tint(theme.accent, 120) } else { theme.border };
                let ink = if active { theme.accent } else { theme.text };
                let chip = Frame::NONE
                    .fill(fill)
                    .stroke(Stroke::new(1.0, stroke))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.add(Label::new(RichText::new(option).font(font.clone()).color(ink)).sense(Sense::click()))
                    });
                if chip.inner.clicked() {
                    clicked = Some(index);
                }
            }
        });
        clicked
    }

    fn apply_option(&mut self, completion: &Completion, index: usize) {
        if let Some(choice) = completion.options.get(index) {
            let kept = completion.command.get(..completion.start).unwrap_or(&completion.command);
            self.input = format!("{kept}{choice}");
            self.cycle = Some(Cycle {
                completion: completion.clone(),
                index,
                applied: self.input.clone(),
            });
        }
    }

    fn input(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        hint: &str,
        font: FontId,
        link: &Link,
        events: &EventSender,
    ) {
        let id = ui.make_persistent_id(INPUT_ID);
        let focused = ui.ctx().memory(|mem| mem.has_focus(id));
        let border = if focused { tint(theme.accent, 155) } else { theme.border };
        let frame = Frame::NONE
            .fill(theme.well)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(10, 7));

        frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (chev, _) = ui.allocate_exact_size(egui::Vec2::new(10.0, 14.0), Sense::hover());
                let chev_col = if focused { theme.accent } else { theme.dim };
                let c = chev.center();
                let stroke = Stroke::new(1.6, chev_col);
                ui.painter().line_segment([egui::pos2(c.x - 2.2, c.y - 3.8), egui::pos2(c.x + 2.2, c.y)], stroke);
                ui.painter().line_segment([egui::pos2(c.x + 2.2, c.y), egui::pos2(c.x - 2.2, c.y + 3.8)], stroke);
                let has_cmd = !self.input.trim().is_empty();
                let trail_reserve = if has_cmd { 56.0 } else { 52.0 };
                let edit_w = (ui.available_width() - trail_reserve).max(80.0);
                let edit = TextEdit::singleline(&mut self.input)
                    .id(id)
                    .frame(Frame::NONE)
                    .font(font)
                    .lock_focus(true)
                    .hint_text(RichText::new(hint).color(theme.muted))
                    .desired_width(edit_w);
                let response = ui.add(edit);

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if has_cmd {
                        let send_chip = theme
                            .pill(tint(theme.accent, 34), tint(theme.accent, 110), 9, 2)
                            .show(ui, |ui| {
                                ui.add(
                                    Label::new(RichText::new("Run").font(theme.small_bold()).color(theme.accent))
                                        .sense(Sense::click()),
                                )
                            });
                        if send_chip.inner.clicked() {
                            self.send(events);
                            response.request_focus();
                        }
                    } else {
                        theme.pill(theme.card, theme.border, 7, 2).show(ui, |ui| {
                            ui.label(RichText::new("Enter").font(theme.small()).color(theme.muted));
                        });
                    }
                });

                if response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                    self.send(events);
                    response.request_focus();
                } else if response.has_focus() {
                    let (up, down, tab) = ui.input(|input| {
                        (
                            input.key_pressed(Key::ArrowUp),
                            input.key_pressed(Key::ArrowDown),
                            input.key_pressed(Key::Tab),
                        )
                    });
                    let moved = if tab { self.complete(link) } else { (up || down) && self.recall(up) };
                    if moved {
                        let mut state = TextEditState::load(ui.ctx(), response.id).unwrap_or_default();
                        state
                            .cursor
                            .set_char_range(Some(CCursorRange::one(CCursor::end_of_str(&self.input))));
                        state.store(ui.ctx(), response.id);
                    }
                }
            });
        });

        if self.input != self.requested {
            self.requested = self.input.clone();
            if !self.input.trim().is_empty() {
                let _ = events.send(Event::ConsoleSuggestions(self.input.clone()));
            }
        }
    }

    fn complete(&mut self, link: &Link) -> bool {
        let (completion, index) = match self.cycle.take().filter(|cycle| cycle.applied == self.input) {
            Some(cycle) => {
                let next = (cycle.index + 1) % cycle.completion.options.len();
                (cycle.completion, next)
            }
            None => match link.completion_for(&self.input).filter(|completion| !completion.options.is_empty()) {
                Some(completion) => (completion, 0),
                None => return false,
            },
        };
        self.apply_option(&completion, index);
        true
    }

    fn send(&mut self, events: &EventSender) {
        let text = self.input.trim().to_owned();
        self.input.clear();
        self.recalled = None;
        self.cycle = None;
        if text.is_empty() {
            return;
        }
        let now = now_hms();
        self.push_line(Line {
            time: now,
            badge: "CMD  ",
            text: format!("{ECHO_PREFIX}{text}"),
            lower: text.to_lowercase(),
            level: Level::Command,
        });
        if self.sent.back() != Some(&text) {
            if self.sent.len() == self.max_sent {
                self.sent.pop_front();
            }
            self.sent.push_back(text.clone());
        }
        let _ = events.send(Event::Console(text));
    }

    fn recall(&mut self, older: bool) -> bool {
        let next = match (self.recalled, older) {
            (None, true) => self.sent.len().checked_sub(1),
            (None, false) => return false,
            (Some(index), true) => Some(index.saturating_sub(1)),
            (Some(index), false) => Some(index + 1).filter(|&next| next < self.sent.len()),
        };
        self.recalled = next;
        self.input = next.and_then(|index| self.sent.get(index)).cloned().unwrap_or_default();
        true
    }
}

fn filter_chip(
    ui: &mut egui::Ui,
    theme: &Theme,
    name: &str,
    count: Option<usize>,
    accent: Color32,
    active: bool,
    on_click: impl FnOnce(),
) {
    let text = match count {
        Some(n) if n > 0 => format!("{name} {n}"),
        _ => name.to_owned(),
    };
    let has_alert = count.is_some_and(|n| n > 0);
    let fill = if active {
        tint(accent, 36)
    } else if has_alert {
        tint(accent, 16)
    } else {
        Color32::TRANSPARENT
    };
    let border = if active {
        tint(accent, 115)
    } else if has_alert {
        tint(accent, 60)
    } else {
        theme.border
    };
    let ink = if active || has_alert { accent } else { theme.dim };
    let resp = theme.pill(fill, border, 8, 2).show(ui, |ui| {
        ui.add(Label::new(RichText::new(text).font(theme.small()).color(ink)).sense(Sense::click()))
    });
    if resp.inner.clicked() {
        on_click();
    }
}

fn render_log_row(ui: &mut egui::Ui, line: &Line, theme: &Theme, font: &FontId) {
    let row_tint = match line.level {
        Level::Warn => Some(tint(theme.warn, 14)),
        Level::Error => Some(tint(theme.error, 18)),
        Level::Command => Some(tint(theme.accent, 12)),
        Level::Info => None,
    };
    if let Some(bg) = row_tint {
        Frame::NONE
            .fill(bg)
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(4, 1))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.add(Label::new(job(line, theme, font)).extend());
            });
    } else {
        Frame::NONE.inner_margin(Margin::symmetric(4, 1)).show(ui, |ui| {
            ui.add(Label::new(job(line, theme, font)).extend());
        });
    }
}

fn extract_time(stamp: &str) -> String {
    if let Some(rest) = stamp.strip_prefix('[')
        && let Some(end) = rest.find(']')
    {
        return rest[..end].to_owned();
    }
    String::new()
}

fn now_hms() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let local = (secs + 8 * 3600) % 86_400;
    format!("{:02}:{:02}:{:02}", local / 3600, (local % 3600) / 60, local % 60)
}

fn level_of(stamp: &str) -> Level {
    let name = stamp
        .trim_end_matches(STAMP_END)
        .rsplit(['/', ' '])
        .next()
        .unwrap_or_default();
    match name {
        WARN => Level::Warn,
        ERROR => Level::Error,
        _ => Level::Info,
    }
}

fn job(line: &Line, theme: &Theme, font: &FontId) -> LayoutJob {
    let (badge_col, msg_col) = match line.level {
        Level::Info => (theme.info, theme.text),
        Level::Warn => (theme.warn, lighten(theme.warn, 22)),
        Level::Error => (theme.error, lighten(theme.error, 22)),
        Level::Command => (theme.accent, lighten(theme.accent, 25)),
    };
    let mut job = LayoutJob::default();
    if !line.time.is_empty() {
        job.append(&format!("{}  ", line.time), 0.0, TextFormat::simple(font.clone(), theme.muted));
    } else {
        job.append("          ", 0.0, TextFormat::simple(font.clone(), theme.muted));
    }
    job.append(&format!("{} ", line.badge), 0.0, TextFormat::simple(font.clone(), badge_col));
    job.append(&line.text, 0.0, TextFormat::simple(font.clone(), msg_col));
    job
}
