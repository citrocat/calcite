use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke,
    Vec2, pos2,
};

use super::buttons::{self, Tone};
use super::theme::{Theme, lighten, tint};
use crate::gui::PlayerEntry;
use crate::gui::settings::{GuiSettings, Preferences};
use crate::messages::{Event, EventSender};

const NAME: &str = "{name}";
const AVATAR_PALETTE: [u32; 6] = [0x3bd16f, 0x4e9af1, 0xa371f7, 0xf5a623, 0x2ec4b6, 0xe86a92];

#[derive(Default)]
pub struct Players {
    search: String,
    selected: Option<String>,
}

impl Players {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        settings: &GuiSettings,
        preferences: &Preferences,
        entries: &[PlayerEntry],
        events: &EventSender,
    ) {
        let texts = &settings.texts;
        let gap = f32::from(theme.layout.gap);
        if !preferences.player_actions
            || self.selected.as_ref().is_some_and(|name| entries.iter().all(|entry| &entry.name != name))
        {
            self.selected = None;
        }
        theme.card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());
            ui.horizontal(|ui| {
                ui.label(RichText::new(&texts.players).font(theme.small_bold()).color(theme.dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let active = !entries.is_empty();
                    let fill = if active { tint(theme.accent, 28) } else { theme.elevated };
                    let stroke = if active { tint(theme.accent, 80) } else { theme.border };
                    let ink = if active { theme.accent } else { theme.dim };
                    theme.pill(fill, stroke, 8, 2).show(ui, |ui| {
                        ui.label(RichText::new(entries.len().to_string()).font(theme.small_bold()).color(ink));
                    });
                });
            });
            ui.add_space(gap * 0.65);

            if entries.is_empty() {
                empty_state(ui, theme, &texts.nobody);
                return;
            }

            theme.search(ui, "player search", &mut self.search, &texts.search_players, f32::INFINITY);
            ui.add_space(gap * 0.6);
            let query = self.search.trim().to_lowercase();
            ScrollArea::vertical()
                .id_salt("players")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    for entry in entries.iter().filter(|entry| entry.name.to_lowercase().contains(&query)) {
                        self.row(ui, theme, settings, preferences, entry, events);
                    }
                });
        });
    }

    fn row(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        settings: &GuiSettings,
        preferences: &Preferences,
        entry: &PlayerEntry,
        events: &EventSender,
    ) {
        let texts = &settings.texts;
        let selected = self.selected.as_ref() == Some(&entry.name);
        let fill = if selected { tint(theme.accent, 20) } else { theme.well };
        let border = if selected { tint(theme.accent, 95) } else { theme.well_border };
        let frame = Frame::NONE
            .fill(fill)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(9, 7));

        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let row_resp = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    paint_avatar(ui, theme, &entry.name);
                    let label_resp = ui.add(
                        egui::Label::new(
                            RichText::new(&entry.name)
                                .font(if selected { theme.bold(theme.layout.text_size) } else { egui::FontId::proportional(theme.layout.text_size) })
                                .color(theme.text),
                        )
                        .sense(Sense::click()),
                    );
                    if entry.operator {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            theme
                                .pill(tint(theme.accent, 26), tint(theme.accent, 75), 6, 1)
                                .show(ui, |ui| {
                                    ui.label(RichText::new(texts.operator.to_uppercase()).font(theme.small_bold()).color(theme.accent));
                                });
                        });
                    }
                    label_resp
                })
                .inner;

            if row_resp.clicked() && preferences.player_actions {
                self.selected = if selected { None } else { Some(entry.name.clone()) };
            }

            if !selected {
                return;
            }
            ui.add_space(6.0);
            let commands = &settings.commands;
            let send = |template: &str| {
                let _ = events.send(Event::Console(template.replace(NAME, &entry.name)));
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                let icons = &theme.icons;
                let (icon, label, command) = if entry.operator {
                    (&icons.deop, &texts.deop, &commands.deop)
                } else {
                    (&icons.op, &texts.op, &commands.op)
                };
                if buttons::styled_button(ui, theme, Some(icon), label, Tone::Subtle).clicked() {
                    send(command);
                }
                if buttons::styled_button(ui, theme, Some(&icons.copy), &texts.copy_name, Tone::Subtle).clicked() {
                    ui.ctx().copy_text(entry.name.clone());
                }
                if buttons::confirm_button(ui, theme, &icons.kick, &texts.kick, &texts.confirm, &entry.name, preferences.confirm) {
                    send(&commands.kick);
                }
                if buttons::confirm_button(ui, theme, &icons.ban, &texts.ban, &texts.confirm, &entry.name, preferences.confirm) {
                    send(&commands.ban);
                }
            });
        });
    }
}

fn empty_state(ui: &mut egui::Ui, theme: &Theme, label: &str) {
    let avail = ui.available_size();
    Frame::NONE
        .fill(theme.well)
        .stroke(Stroke::new(1.0, theme.well_border))
        .corner_radius(CornerRadius::same(8))
        .show(ui, |ui| {
            ui.set_min_size(avail);
            ui.vertical_centered(|ui| {
                let top_pad = ((avail.y - 86.0) * 0.45).max(16.0);
                ui.add_space(top_pad);
                let (badge, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                let c = badge.center();
                ui.painter().circle_filled(c, 19.0, theme.card);
                ui.painter().circle_stroke(c, 18.5, Stroke::new(1.0, theme.border));
                let stroke = Stroke::new(1.4, theme.dim);
                ui.painter().circle_stroke(pos2(c.x, c.y - 3.5), 3.6, stroke);
                ui.painter().line_segment([pos2(c.x - 6.2, c.y + 6.5), pos2(c.x - 4.2, c.y + 3.0)], stroke);
                ui.painter().line_segment([pos2(c.x - 4.2, c.y + 3.0), pos2(c.x + 4.2, c.y + 3.0)], stroke);
                ui.painter().line_segment([pos2(c.x + 4.2, c.y + 3.0), pos2(c.x + 6.2, c.y + 6.5)], stroke);
                ui.add_space(8.0);
                ui.label(RichText::new(label).color(theme.dim));
            });
        });
}

fn paint_avatar(ui: &mut egui::Ui, theme: &Theme, name: &str) {
    let hash = name.bytes().fold(0_usize, |acc, b| acc.wrapping_mul(31).wrapping_add(usize::from(b)));
    let raw = AVATAR_PALETTE[hash % AVATAR_PALETTE.len()];
    let [_, r, g, b] = raw.to_be_bytes();
    let base = Color32::from_rgb(r, g, b);
    let initial = name
        .chars()
        .next()
        .map(|ch| ch.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned());
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(6), tint(base, 42));
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0, tint(base, 110)),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        initial,
        theme.small_bold(),
        lighten(base, 24),
    );
}
