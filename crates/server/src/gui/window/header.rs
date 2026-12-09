use calcite_data::VERSION_NAME;
use eframe::egui::load::SizedTexture;
use eframe::egui::{self, Align, CornerRadius, Frame, Image, Layout, Margin, RichText, Sense, Stroke, TextureHandle, Vec2};

use super::buttons::{self, Tone};
use super::theme::{Theme, tint};
use crate::gui::settings::Texts;

const STATUS_CORE: f32 = 3.5;
const STATUS_HALO: f32 = 6.5;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;

pub enum Action {
    Settings,
    Folder,
    Stop,
}

pub struct State<'a> {
    pub mark: &'a TextureHandle,
    pub address: Option<String>,
    pub closing: bool,
    pub confirm: bool,
    pub settings_open: bool,
}

pub fn show(ui: &mut egui::Ui, theme: &Theme, texts: &Texts, state: &State, copied: &mut bool) -> Option<Action> {
    let (status, colour) = match (&state.address, state.closing) {
        (_, true) => (&texts.stopping, theme.error),
        (Some(_), false) => (&texts.running, theme.accent),
        (None, false) => (&texts.starting, theme.warn),
    };
    let mut action = None;
    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let side = theme.layout.header_mark;
        ui.add(Image::new(SizedTexture::new(state.mark.id(), Vec2::splat(side))).corner_radius(CornerRadius::same(7)));
        ui.label(RichText::new(&texts.brand).font(theme.bold(theme.layout.brand_size)).color(theme.text));

        theme
            .pill(theme.elevated, theme.border, 8, 3)
            .show(ui, |ui| {
                ui.label(RichText::new(format!("MC {VERSION_NAME}")).font(theme.small()).color(theme.dim));
            });

        theme
            .pill(tint(colour, 30), tint(colour, 85), 10, 4)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let (dot, _) = ui.allocate_exact_size(Vec2::splat(STATUS_HALO * 2.0), Sense::hover());
                    ui.painter().circle_filled(dot.center(), STATUS_HALO, tint(colour, 52));
                    ui.painter().circle_filled(dot.center(), STATUS_CORE, colour);
                    ui.label(RichText::new(status).font(theme.small_bold()).color(colour));
                    if state.address.is_some() && !state.closing {
                        let (sep, _) = ui.allocate_exact_size(Vec2::new(3.0, 10.0), Sense::hover());
                        ui.painter().line_segment(
                            [egui::pos2(sep.center().x, sep.top() + 1.0), egui::pos2(sep.center().x, sep.bottom() - 1.0)],
                            Stroke::new(1.0, tint(colour, 95)),
                        );
                        ui.label(RichText::new(uptime(texts)).font(theme.small()).color(theme.text));
                    }
                });
            });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let icons = &theme.icons;
            if !state.closing
                && buttons::confirm_button(ui, theme, &icons.stop, &texts.stop, &texts.confirm, "header", state.confirm)
            {
                action = Some(Action::Stop);
            }
            let settings_tone = if state.settings_open { Tone::Active } else { Tone::Subtle };
            if buttons::styled_button(ui, theme, Some(&icons.settings), &texts.settings, settings_tone).clicked() {
                action = Some(Action::Settings);
            }
            if buttons::styled_button(ui, theme, Some(&icons.folder), &texts.open_folder, Tone::Subtle).clicked() {
                action = Some(Action::Folder);
            }

            let Some(address) = &state.address else {
                return;
            };
            ui.add_space(4.0);
            address_capsule(ui, theme, texts, address, copied);
        });
    });
    action
}

fn address_capsule(ui: &mut egui::Ui, theme: &Theme, texts: &Texts, address: &str, copied: &mut bool) {
    let border = if *copied { tint(theme.accent, 145) } else { theme.border };
    let fill = if *copied { tint(theme.accent, 18) } else { theme.well };
    let capsule = Frame::NONE
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin { left: 10, right: 5, top: 3, bottom: 3 });

    capsule.show(ui, |ui| {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            ui.label(RichText::new(&texts.join).font(theme.small()).color(theme.dim));
            let addr_resp = ui.add(
                egui::Label::new(
                    RichText::new(address)
                        .font(theme.mono(theme.layout.text_size - 0.5))
                        .color(if *copied { theme.accent } else { theme.text }),
                )
                .sense(Sense::click()),
            );
            let copy_tone = if *copied { Tone::Active } else { Tone::Ghost };
            let label = if *copied { &texts.copied } else { &texts.copy };
            let copy_btn = buttons::styled_button(ui, theme, Some(&theme.icons.copy), label, copy_tone);

            if copy_btn.clicked() || addr_resp.clicked() {
                ui.ctx().copy_text(address.to_owned());
                *copied = true;
            } else if !copy_btn.hovered() && !addr_resp.hovered() {
                *copied = false;
            }
        });
    });
}

fn uptime(texts: &Texts) -> String {
    let minutes = crate::system_info::uptime().as_secs() / SECONDS_PER_MINUTE;
    let (hours, minutes) = (minutes / MINUTES_PER_HOUR, minutes % MINUTES_PER_HOUR);
    let template = if hours > 0 { &texts.uptime_hours } else { &texts.uptime_minutes };
    template.replace("{hours}", &hours.to_string()).replace("{minutes}", &minutes.to_string())
}
