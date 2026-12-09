mod buttons;
mod console;
mod header;
mod memory;
mod players;
mod preferences;
mod stats;
mod theme;

use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use eframe::egui::{self, ColorImage, Frame, IconData, Margin, TextureHandle, TextureOptions, ViewportBuilder, ViewportCommand};

use console::Console;
use header::Action;
use players::Players;
use preferences::Store;
use super::settings::GuiSettings;
use stats::Stats;
use theme::Theme;
use super::Link;
use crate::messages::{Event, EventSender};

const MARK_TEXTURE: &str = "mark";

pub fn run(settings: GuiSettings, link: Arc<Link>, events: EventSender) {
    let pixels = settings.icon_pixels;
    let rgba = settings.mark.rgba(pixels);
    let viewport = ViewportBuilder::default()
        .with_title(settings.title.clone())
        .with_inner_size([settings.width, settings.height])
        .with_min_inner_size([settings.min_width, settings.min_height])
        .with_icon(Arc::new(IconData { rgba: rgba.clone(), width: pixels, height: pixels }));
    let options = eframe::NativeOptions { viewport, centered: true, event_loop_builder: Some(Box::new(any_thread)), ..Default::default() };
    let title = settings.title.clone();
    let result = eframe::run_native(
        &title,
        options,
        Box::new(move |creation| {
            let context = &creation.egui_ctx;
            let theme = Theme::new(&settings.colours, &settings.layout, &settings.icons);
            theme.install(context, &settings);
            let side = pixels as usize;
            let mark = context.load_texture(MARK_TEXTURE, ColorImage::from_rgba_unmultiplied([side, side], &rgba), TextureOptions::LINEAR);
            let preferences = Store::load(&settings);
            context.set_zoom_factor(preferences.current().zoom);
            let repainted = context.clone();
            link.repaint_with(move || repainted.request_repaint());
            Ok(Box::new(Window::new(settings, theme, mark, preferences, link, events)))
        }),
    );
    if let Err(error) = result {
        crate::log::error(&format!("Couldn't build server GUI: {error}"));
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn any_thread(builder: &mut eframe::EventLoopBuilder<eframe::UserEvent>) {
    use winit::platform::x11::EventLoopBuilderExtX11;
    builder.with_any_thread(true);
}

#[cfg(windows)]
fn any_thread(builder: &mut eframe::EventLoopBuilder<eframe::UserEvent>) {
    use winit::platform::windows::EventLoopBuilderExtWindows;
    builder.with_any_thread(true);
}

#[cfg(target_os = "macos")]
fn any_thread(_builder: &mut eframe::EventLoopBuilder<eframe::UserEvent>) {}

struct Window {
    settings: GuiSettings,
    theme: Theme,
    mark: TextureHandle,
    preferences: Store,
    link: Arc<Link>,
    events: EventSender,
    stats: Stats,
    players: Players,
    console: Console,
    closing: bool,
    copied: bool,
}

impl Window {
    fn new(settings: GuiSettings, theme: Theme, mark: TextureHandle, preferences: Store, link: Arc<Link>, events: EventSender) -> Window {
        let stats = Stats::new(&settings.stats);
        let console = Console::new(settings.log_lines, settings.command_history);
        Window { settings, theme, mark, preferences, link, events, stats, players: Players::default(), console, closing: false, copied: false }
    }

    fn stop(&mut self, context: &egui::Context) {
        if !self.closing {
            self.closing = true;
            context.send_viewport_cmd(ViewportCommand::Title(self.settings.closing_title.clone()));
            let _ = self.events.send(Event::Stop);
        }
    }

    fn open_folder(&self) {
        let opener = if cfg!(windows) {
            &self.settings.folder_opener_windows
        } else if cfg!(target_os = "macos") {
            &self.settings.folder_opener_macos
        } else {
            &self.settings.folder_opener_unix
        };
        let opened = std::env::current_dir().and_then(|folder| Command::new(opener).arg(folder).spawn());
        if let Err(error) = opened {
            crate::log::warn(&format!("Couldn't open the server folder with {opener}: {error}"));
        }
    }
}

impl eframe::App for Window {
    fn logic(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        for chunk in crate::log::take_gui_lines() {
            self.console.add(&chunk);
        }
        self.stats.sample(&self.link);
        if self.link.is_stopped() {
            context.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if context.input(|input| input.viewport().close_requested()) {
            context.send_viewport_cmd(ViewportCommand::CancelClose);
            self.stop(context);
        }
        context.request_repaint_after(Duration::from_millis(self.settings.stats.interval_millis));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let layout = self.theme.layout.clone();
        let context = ui.ctx().clone();
        let state = header::State {
            mark: &self.mark,
            address: self.link.address(),
            closing: self.closing,
            confirm: self.preferences.current().confirm,
            settings_open: self.preferences.is_open(),
        };
        let mut action = None;
        let header = Frame::NONE
            .fill(self.theme.header_bg)
            .inner_margin(Margin::symmetric(layout.padding + 2, 0));
        let header_resp = egui::Panel::top("header")
            .exact_size(layout.header_height)
            .show_separator_line(false)
            .frame(header)
            .show(ui, |ui| {
                action = header::show(ui, &self.theme, &self.settings.texts, &state, &mut self.copied);
            });
        let bottom = header_resp.response.rect.bottom();
        let left = header_resp.response.rect.left();
        let right = header_resp.response.rect.right();
        ui.painter().line_segment(
            [egui::pos2(left, bottom - 0.5), egui::pos2(right, bottom - 0.5)],
            egui::Stroke::new(1.0, self.theme.border),
        );
        match action {
            Some(Action::Settings) => self.preferences.toggle(),
            Some(Action::Folder) => self.open_folder(),
            Some(Action::Stop) => self.stop(&context),
            None => {}
        }
        let side = Frame::NONE.fill(self.theme.ground).inner_margin(Margin { left: layout.gap, right: 0, top: layout.gap, bottom: layout.gap });
        let entries = self.link.players();
        egui::Panel::left("side").resizable(false).exact_size(layout.side_width).show_separator_line(false).frame(side).show(ui, |ui| {
            self.stats.show(ui, &self.theme, &self.settings.texts);
            self.players.show(ui, &self.theme, &self.settings, self.preferences.current(), &entries, &self.events);
        });
        let main = Frame::NONE.fill(self.theme.ground).inner_margin(Margin::same(layout.gap));
        egui::CentralPanel::default().frame(main).show(ui, |ui| {
            self.theme.card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height(ui.available_height());
                self.console.show(ui, &self.theme, &self.settings, &self.link, &self.events);
            });
        });
        if self.preferences.show(&context, &self.theme, &self.settings) {
            context.set_zoom_factor(self.preferences.current().zoom);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, mpsc};

    use eframe::egui::{self, ColorImage, Pos2, RawInput, Rect, TextureOptions, Vec2};

    use super::*;
    use crate::config::Config;
    use crate::gui::{Completion, PlayerEntry};
    use crate::wake::Wake;

    #[test]
    fn renders_full_dashboard_and_popover_across_states() {
        let config = Config::load().expect("built-in server.toml is valid");
        let settings = config.gui;
        let ctx = egui::Context::default();
        let theme = Theme::new(&settings.colours, &settings.layout, &settings.icons);
        theme.install(&ctx, &settings);

        let pixels = settings.icon_pixels as usize;
        let rgba = settings.mark.rgba(settings.icon_pixels);
        let mark = ctx.load_texture(
            MARK_TEXTURE,
            ColorImage::from_rgba_unmultiplied([pixels, pixels], &rgba),
            TextureOptions::LINEAR,
        );
        let preferences = Store::load(&settings);
        let link = Arc::new(Link::new(settings.stats.player_list_ticks));
        let (tx, _rx) = mpsc::channel();
        let events = EventSender::new(tx, Wake::default());

        let mut window = Window::new(settings.clone(), theme, mark, preferences, Arc::clone(&link), events);

        // Frame 1: Empty / starting state at minimum window dimensions
        let min_input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(settings.min_width, settings.min_height))),
            ..Default::default()
        };
        let mut out1 = ctx.run_ui(min_input, |ui| {
            window.stats.sample(&window.link);
            egui::CentralPanel::default().show(ui, |ui| {
                window.console.show(ui, &window.theme, &window.settings, &window.link, &window.events);
            });
        });
        assert!(!out1.shapes.is_empty(), "empty state produced shapes");
        out1.textures_delta.clear();

        // Frame 2: Running state with players, logs, completions, and open Settings popover
        link.set_running("192.168.1.10", 25565);
        link.set_average_tick(4_200_000);
        link.set_players(vec![
            PlayerEntry { name: "Alex".to_owned(), operator: true },
            PlayerEntry { name: "Steve".to_owned(), operator: false },
        ]);
        link.set_completion(Completion {
            command: "gamemode ".to_owned(),
            start: 9,
            options: vec!["survival".to_owned(), "creative".to_owned(), "spectator".to_owned()],
        });
        window.console.add("[12:30:01] [Server thread/INFO]: Starting minecraft server version 26.3\n");
        window.console.add("[12:30:02] [Server thread/WARN]: Can't keep up! Is the server overloaded?\n");
        window.console.add("[12:30:03] [Server thread/ERROR]: Sample error line for layout check\n");
        window.preferences.toggle();

        let full_input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(settings.width, settings.height))),
            ..Default::default()
        };
        let mut out2 = ctx.run_ui(full_input, |ui| {
            let layout = window.theme.layout.clone();
            let context = ui.ctx().clone();
            let state = header::State {
                mark: &window.mark,
                address: window.link.address(),
                closing: window.closing,
                confirm: window.preferences.current().confirm,
                settings_open: window.preferences.is_open(),
            };
            let mut action = None;
            let header_frame = Frame::NONE.fill(window.theme.header_bg).inner_margin(Margin::symmetric(layout.padding + 2, 0));
            egui::Panel::top("header").exact_size(layout.header_height).show_separator_line(false).frame(header_frame).show(ui, |ui| {
                action = header::show(ui, &window.theme, &window.settings.texts, &state, &mut window.copied);
            });
            let _ = action;
            let entries = window.link.players();
            let side = Frame::NONE.fill(window.theme.ground).inner_margin(Margin { left: layout.gap, right: 0, top: layout.gap, bottom: layout.gap });
            egui::Panel::left("side").resizable(false).exact_size(layout.side_width).show_separator_line(false).frame(side).show(ui, |ui| {
                window.stats.show(ui, &window.theme, &window.settings.texts);
                window.players.show(ui, &window.theme, &window.settings, window.preferences.current(), &entries, &window.events);
            });
            let main = Frame::NONE.fill(window.theme.ground).inner_margin(Margin::same(layout.gap));
            egui::CentralPanel::default().frame(main).show(ui, |ui| {
                window.theme.card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(ui.available_height());
                    window.console.show(ui, &window.theme, &window.settings, &window.link, &window.events);
                });
            });
            let _ = window.preferences.show(&context, &window.theme, &window.settings);
        });
        assert!(out2.shapes.len() > 20, "dashboard rendered full shape tree");
        out2.textures_delta.clear();
    }
}
