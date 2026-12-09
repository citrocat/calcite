use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use eframe::egui::{self, Align, Align2, Layout, RichText, Slider, Stroke, Vec2, pos2};

use super::buttons::{self, Tone};
use super::theme::Theme;
use crate::gui::settings::{GuiSettings, Preferences};

const PERCENT: f64 = 100.0;
const POPOVER_WIDTH: f32 = 320.0;

pub struct Store {
    path: PathBuf,
    current: Preferences,
    open: bool,
}

impl Store {
    pub fn load(settings: &GuiSettings) -> Store {
        let path = PathBuf::from(&settings.preferences_file);
        let defaults = settings.preferences.clone();
        let current = match fs::read_to_string(&path) {
            Ok(text) => match toml::from_str::<Preferences>(&text)
                .map_err(|error| error.to_string())
                .and_then(|loaded| loaded.validate(settings).map(|()| loaded))
            {
                Ok(loaded) => loaded,
                Err(error) => {
                    crate::log::warn(&format!("Ignoring {}: {error}", path.display()));
                    defaults
                }
            },
            Err(error) if error.kind() == ErrorKind::NotFound => defaults,
            Err(error) => {
                crate::log::warn(&format!("Couldn't read {}: {error}", path.display()));
                defaults
            }
        };
        Store { path, current, open: false }
    }

    pub fn current(&self) -> &Preferences {
        &self.current
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn show(&mut self, context: &egui::Context, theme: &Theme, settings: &GuiSettings) -> bool {
        if !self.open {
            return false;
        }
        let texts = &settings.texts;
        let gap = f32::from(theme.layout.gap);
        let mut next = self.current.clone();
        let mut open = true;
        egui::Window::new(&texts.settings)
            .title_bar(false)
            .resizable(false)
            .fixed_size(Vec2::new(POPOVER_WIDTH, 0.0))
            .anchor(Align2::RIGHT_TOP, [-gap, theme.layout.header_height + 8.0])
            .frame(theme.popover())
            .show(context, |ui| {
                ui.set_width(POPOVER_WIDTH);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&texts.settings).font(theme.bold(theme.layout.text_size + 1.0)).color(theme.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if buttons::styled_button(ui, theme, Some(&theme.icons.close), "", Tone::Ghost)
                            .on_hover_text(&texts.close)
                            .clicked()
                        {
                            open = false;
                        }
                    });
                });

                ui.add_space(6.0);
                let line_y = ui.cursor().top();
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [pos2(rect.left(), line_y), pos2(rect.right(), line_y)],
                    Stroke::new(1.0, theme.border),
                );
                ui.add_space(10.0);

                ui.spacing_mut().item_spacing.y = 10.0;
                ui.checkbox(&mut next.player_actions, RichText::new(&texts.player_actions).color(theme.text));
                ui.checkbox(&mut next.confirm, RichText::new(&texts.confirm_actions).color(theme.text));

                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&texts.text_size).color(theme.dim));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        if buttons::styled_button(ui, theme, None, "+", Tone::Subtle).clicked() {
                            next.zoom = quantize((next.zoom + settings.zoom_step).min(settings.zoom_max), settings.zoom_step);
                        }
                        let pct = texts
                            .text_size_value
                            .replace("{percent}", &format!("{:.0}", f64::from(next.zoom) * PERCENT));
                        if buttons::styled_button(ui, theme, None, &pct, Tone::Ghost).clicked() {
                            next.zoom = settings.preferences.zoom;
                        }
                        if buttons::styled_button(ui, theme, None, "-", Tone::Subtle).clicked() {
                            next.zoom = quantize((next.zoom - settings.zoom_step).max(settings.zoom_min), settings.zoom_step);
                        }
                    });
                });

                let slider = Slider::new(&mut next.zoom, settings.zoom_min..=settings.zoom_max)
                    .step_by(f64::from(settings.zoom_step))
                    .show_value(false);
                ui.add_sized([POPOVER_WIDTH, 18.0], slider);
            });
        self.open = open;
        if next == self.current {
            return false;
        }
        self.current = next;
        self.save();
        true
    }

    fn save(&self) {
        let written = toml::to_string(&self.current)
            .map_err(|error| error.to_string())
            .and_then(|text| fs::write(&self.path, text).map_err(|error| error.to_string()));
        if let Err(error) = written {
            crate::log::warn(&format!("Couldn't save {}: {error}", self.path.display()));
        }
    }
}

fn quantize(value: f32, step: f32) -> f32 {
    ((value / step).round() * step * 100.0).round() / 100.0
}
