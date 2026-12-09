use std::sync::Arc;

use eframe::egui::epaint::Shadow;
use eframe::egui::{
    self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextStyle, Vec2, pos2,
};

use crate::gui::settings::{Colours, GuiSettings, Icons, Layout as GuiLayout};

const TEXT_FONT: &str = "text";
const BOLD_FONT: &str = "bold";
const LOG_FONT: &str = "log";

pub struct Theme {
    pub ground: Color32,
    pub header_bg: Color32,
    pub card: Color32,
    pub elevated: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub well: Color32,
    pub well_border: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub warn: Color32,
    pub error: Color32,
    pub info: Color32,
    pub layout: GuiLayout,
    pub icons: Icons,
}

impl Theme {
    pub fn new(colours: &Colours, layout: &GuiLayout, icons: &Icons) -> Theme {
        let ground = rgb(colours.ground);
        let card = rgb(colours.card);
        let border = rgb(colours.border);
        let well = rgb(colours.well);
        let text = rgb(colours.text);
        let dim = rgb(colours.dim);
        Theme {
            ground,
            header_bg: blend(ground, card, 0.65),
            card,
            elevated: lighten(card, 10),
            border,
            border_strong: lighten(border, 20),
            well,
            well_border: blend(well, border, 0.78),
            text,
            dim,
            muted: tint(dim, 165),
            accent: rgb(colours.accent),
            warn: rgb(colours.warn),
            error: rgb(colours.error),
            info: Color32::from_rgb(96, 158, 230),
            layout: layout.clone(),
            icons: icons.clone(),
        }
    }

    pub fn card(&self) -> Frame {
        Frame::NONE
            .fill(self.card)
            .stroke(Stroke::new(1.0, self.border))
            .corner_radius(CornerRadius::same(self.layout.corner))
            .inner_margin(Margin::same(self.layout.padding))
    }

    pub fn well(&self) -> Frame {
        Frame::NONE
            .fill(self.well)
            .stroke(Stroke::new(1.0, self.well_border))
            .corner_radius(CornerRadius::same(self.layout.corner.saturating_sub(3)))
            .inner_margin(Margin::symmetric(10, 8))
    }

    pub fn popover(&self) -> Frame {
        let margin = self.layout.padding.saturating_add(2);
        Frame::NONE
            .fill(self.elevated)
            .stroke(Stroke::new(1.0, self.border_strong))
            .corner_radius(CornerRadius::same(self.layout.corner.saturating_add(2)))
            .shadow(Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_black_alpha(155),
            })
            .inner_margin(Margin::same(margin))
    }

    pub fn pill(&self, fill: Color32, border: Color32, pad_x: i8, pad_y: i8) -> Frame {
        Frame::NONE
            .fill(fill)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(CornerRadius::same(99))
            .inner_margin(Margin::symmetric(pad_x, pad_y))
    }

    pub fn bold(&self, size: f32) -> FontId {
        FontId::new(size, FontFamily::Name(BOLD_FONT.into()))
    }

    pub fn small(&self) -> FontId {
        FontId::proportional(self.layout.small_size)
    }

    pub fn small_bold(&self) -> FontId {
        FontId::new(self.layout.small_size, FontFamily::Name(BOLD_FONT.into()))
    }

    pub fn mono(&self, size: f32) -> FontId {
        FontId::monospace(size)
    }

    pub fn search(&self, ui: &mut egui::Ui, salt: &str, text: &mut String, hint: &str, width: f32) {
        let id = ui.make_persistent_id(salt);
        let focused = ui.ctx().memory(|mem| mem.has_focus(id));
        let stroke_color = if focused {
            tint(self.accent, 150)
        } else if !text.is_empty() {
            self.border_strong
        } else {
            self.well_border
        };
        let frame = Frame::NONE
            .fill(self.well)
            .stroke(Stroke::new(1.0, stroke_color))
            .corner_radius(CornerRadius::same(7))
            .inner_margin(Margin::symmetric(9, 5));
        frame.show(ui, |ui| {
            if width.is_finite() {
                ui.set_max_width(width);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                paint_search_icon(ui, if focused { self.accent } else { self.dim });
                let has_text = !text.is_empty();
                let clear_reserve = if has_text { 18.0 } else { 0.0 };
                let edit_width = (ui.available_width() - clear_reserve).max(40.0);
                ui.add(
                    egui::TextEdit::singleline(text)
                        .id(id)
                        .frame(Frame::NONE)
                        .hint_text(RichText::new(hint).color(self.muted).size(self.layout.small_size + 0.5))
                        .desired_width(edit_width),
                );
                if has_text {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
                        let ink = if resp.hovered() { self.text } else { self.dim };
                        if resp.hovered() {
                            ui.painter().circle_filled(rect.center(), 7.0, self.border);
                        }
                        let d = 3.0;
                        let c = rect.center();
                        ui.painter().line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], Stroke::new(1.3, ink));
                        ui.painter().line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], Stroke::new(1.3, ink));
                        if resp.clicked() {
                            text.clear();
                        }
                    });
                }
            });
        });
    }

    pub fn install(&self, context: &egui::Context, settings: &GuiSettings) {
        install_fonts(context, settings);
        let layout = &self.layout;
        context.all_styles_mut(|style| {
            style.spacing.item_spacing = Vec2::new(8.0, 6.0);
            style.spacing.button_padding = Vec2::new(10.0, 5.5);
            style.spacing.icon_spacing = 6.0;
            style.spacing.interact_size = Vec2::new(36.0, 28.0);
            style.spacing.scroll.bar_width = 6.0;
            style.spacing.scroll.floating = true;

            style.text_styles.insert(TextStyle::Body, FontId::proportional(layout.text_size));
            style.text_styles.insert(TextStyle::Button, FontId::proportional(layout.text_size - 0.5));
            style.text_styles.insert(TextStyle::Small, FontId::proportional(layout.small_size));
            style.text_styles.insert(TextStyle::Monospace, FontId::monospace(layout.log_size));
            style.text_styles.insert(TextStyle::Heading, self.bold(layout.brand_size));

            let visuals = &mut style.visuals;
            visuals.dark_mode = true;
            visuals.panel_fill = self.ground;
            visuals.window_fill = self.elevated;
            visuals.window_stroke = Stroke::new(1.0, self.border_strong);
            visuals.extreme_bg_color = self.well;
            visuals.faint_bg_color = self.card;
            visuals.text_edit_bg_color = Some(self.well);
            visuals.hyperlink_color = self.accent;
            visuals.warn_fg_color = self.warn;
            visuals.error_fg_color = self.error;
            visuals.selection.bg_fill = tint(self.accent, 64);
            visuals.selection.stroke = Stroke::new(1.0, self.accent);
            visuals.text_cursor.stroke = Stroke::new(1.5, self.accent);

            let radius = CornerRadius::same(7);
            let widgets = &mut visuals.widgets;

            widgets.noninteractive.bg_fill = self.card;
            widgets.noninteractive.weak_bg_fill = self.card;
            widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.border);
            widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.text);
            widgets.noninteractive.corner_radius = radius;

            widgets.inactive.bg_fill = self.elevated;
            widgets.inactive.weak_bg_fill = self.elevated;
            widgets.inactive.bg_stroke = Stroke::new(1.0, self.border);
            widgets.inactive.fg_stroke = Stroke::new(1.0, self.text);
            widgets.inactive.corner_radius = radius;

            let hover_fill = lighten(self.elevated, 10);
            widgets.hovered.bg_fill = hover_fill;
            widgets.hovered.weak_bg_fill = hover_fill;
            widgets.hovered.bg_stroke = Stroke::new(1.0, self.border_strong);
            widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
            widgets.hovered.corner_radius = radius;
            widgets.hovered.expansion = 0.0;

            let active_fill = lighten(self.elevated, 16);
            widgets.active.bg_fill = active_fill;
            widgets.active.weak_bg_fill = active_fill;
            widgets.active.bg_stroke = Stroke::new(1.0, tint(self.accent, 140));
            widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
            widgets.active.corner_radius = radius;
            widgets.active.expansion = 0.0;

            widgets.open = widgets.active;
        });
    }
}

pub fn tint(color: Color32, alpha: u8) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

pub fn lighten(color: Color32, delta: u8) -> Color32 {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r.saturating_add(delta), g.saturating_add(delta), b.saturating_add(delta), a)
}

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let [ar, ag, ab, _] = a.to_srgba_unmultiplied();
    let [br, bg, bb, _] = b.to_srgba_unmultiplied();
    let mix = |x: u8, y: u8| -> u8 { (f32::from(x) * (1.0 - t) + f32::from(y) * t).round() as u8 };
    Color32::from_rgb(mix(ar, br), mix(ag, bg), mix(ab, bb))
}

fn paint_search_icon(ui: &mut egui::Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
    let center: Pos2 = rect.min + Vec2::new(5.3, 5.3);
    let stroke = Stroke::new(1.35, color);
    ui.painter().circle_stroke(center, 3.8, stroke);
    ui.painter().line_segment([center + Vec2::splat(2.8), rect.min + Vec2::new(11.4, 11.4)], stroke);
    let _ = Rect::NOTHING;
    let _ = StrokeKind::Middle;
}

fn install_fonts(context: &egui::Context, settings: &GuiSettings) {
    let fonts = &settings.fonts;
    let loaded = [
        (TEXT_FONT, first_readable(&fonts.text)),
        (BOLD_FONT, first_readable(&fonts.bold)),
        (LOG_FONT, first_readable(&fonts.log)),
    ];
    let found: Vec<&str> = loaded.iter().filter(|(_, data)| data.is_some()).map(|(name, _)| *name).collect();
    if found.is_empty() {
        crate::log::error("Couldn't build server GUI: no font file found");
    }
    let mut definitions = FontDefinitions::default();
    for (name, data) in loaded {
        if let Some(data) = data {
            definitions.font_data.insert(name.to_owned(), Arc::new(FontData::from_owned(data)));
        }
    }
    let family = |first: &str| -> Vec<String> {
        let mut order: Vec<String> = found.iter().filter(|name| **name == first).map(|name| (*name).to_owned()).collect();
        order.extend(found.iter().filter(|name| **name != first).map(|name| (*name).to_owned()));
        order
    };
    definitions.families.insert(FontFamily::Proportional, family(TEXT_FONT));
    definitions.families.insert(FontFamily::Monospace, family(LOG_FONT));
    definitions.families.insert(FontFamily::Name(BOLD_FONT.into()), family(BOLD_FONT));
    context.set_fonts(definitions);
}

fn first_readable(paths: &[String]) -> Option<Vec<u8>> {
    paths.iter().find_map(|path| std::fs::read(path).ok())
}

fn rgb(colour: u32) -> Color32 {
    let [_, red, green, blue] = colour.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}
