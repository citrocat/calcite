use eframe::egui::{
    self, Color32, CornerRadius, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    TextStyle, TextWrapMode, Vec2, WidgetText, pos2,
};

use super::theme::{Theme, lighten, tint};
use crate::gui::settings::IconShape;

#[derive(Clone, Copy)]
pub enum Tone {
    Subtle,
    Ghost,
    Active,
    Danger,
    DangerArmed,
}

pub fn icon_button(ui: &mut egui::Ui, theme: &Theme, icon: &[IconShape], label: &str, colour: Option<Color32>) -> Response {
    let tone = if colour == Some(theme.error) {
        Tone::DangerArmed
    } else if colour == Some(theme.accent) {
        Tone::Active
    } else {
        Tone::Subtle
    };
    styled_button(ui, theme, Some(icon), label, tone)
}

pub fn styled_button(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: Option<&[IconShape]>,
    label: &str,
    tone: Tone,
) -> Response {
    let text = egui::RichText::new(label);
    let galley = WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Extend), f32::INFINITY, TextStyle::Button);
    let padding = ui.spacing().button_padding;
    let side = theme.layout.icon_size;
    let has_label = !label.is_empty();
    let icon_space = match (icon.is_some(), has_label) {
        (true, true) => side + ui.spacing().icon_spacing,
        (true, false) => side,
        (false, _) => 0.0,
    };
    let width = padding.x * 2.0 + icon_space + if has_label { galley.size().x } else { 0.0 };
    let height = (padding.y * 2.0 + galley.size().y.max(side)).max(ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let pressed = response.is_pointer_button_down_on();
        let (fill, border, text_ink, icon_ink) = palette(theme, tone, hovered, pressed);
        let painter = ui.painter();
        let radius = CornerRadius::same(7);
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, radius, fill);
        }
        if border != Color32::TRANSPARENT {
            painter.rect_stroke(rect, radius, Stroke::new(1.0, border), StrokeKind::Inside);
        }
        let mut x = rect.left() + padding.x;
        if let Some(shapes) = icon {
            let icon_rect = Rect::from_min_size(pos2(x, rect.center().y - side / 2.0), Vec2::splat(side));
            paint(painter, theme, shapes, icon_rect, icon_ink);
            x = icon_rect.right() + ui.spacing().icon_spacing;
        }
        if has_label {
            painter.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, text_ink);
        }
    }
    response
}

pub fn confirm_button(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: &[IconShape],
    label: &str,
    confirm_label: &str,
    salt: &str,
    confirm: bool,
) -> bool {
    let id = ui.make_persistent_id((label, salt));
    let armed = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    let response = if armed {
        styled_button(ui, theme, Some(icon), confirm_label, Tone::DangerArmed)
    } else {
        styled_button(ui, theme, Some(icon), label, Tone::Danger)
    };
    if response.clicked() {
        if !confirm || armed {
            ui.data_mut(|data| data.remove::<bool>(id));
            return true;
        }
        ui.data_mut(|data| data.insert_temp(id, true));
    } else if armed && !response.hovered() {
        ui.data_mut(|data| data.remove::<bool>(id));
    }
    false
}

fn palette(theme: &Theme, tone: Tone, hovered: bool, pressed: bool) -> (Color32, Color32, Color32, Color32) {
    match tone {
        Tone::Subtle => {
            let fill = if pressed {
                lighten(theme.elevated, 16)
            } else if hovered {
                lighten(theme.elevated, 9)
            } else {
                theme.elevated
            };
            let border = if hovered { theme.border_strong } else { theme.border };
            let text = if hovered { Color32::WHITE } else { theme.text };
            let icon = if hovered { Color32::WHITE } else { theme.dim };
            (fill, border, text, icon)
        }
        Tone::Ghost => {
            let fill = if pressed {
                lighten(theme.card, 14)
            } else if hovered {
                theme.elevated
            } else {
                Color32::TRANSPARENT
            };
            let border = if hovered { theme.border } else { Color32::TRANSPARENT };
            let ink = if hovered { theme.text } else { theme.dim };
            (fill, border, ink, ink)
        }
        Tone::Active => {
            let fill = tint(theme.accent, if hovered { 52 } else { 38 });
            let border = tint(theme.accent, if hovered { 150 } else { 115 });
            (fill, border, theme.accent, theme.accent)
        }
        Tone::Danger => {
            let fill = tint(theme.error, if pressed { 56 } else if hovered { 42 } else { 26 });
            let border = tint(theme.error, if hovered { 135 } else { 88 });
            let ink = if hovered { lighten(theme.error, 24) } else { lighten(theme.error, 12) };
            (fill, border, ink, ink)
        }
        Tone::DangerArmed => {
            let fill = if hovered { lighten(theme.error, 14) } else { theme.error };
            let border = lighten(theme.error, 30);
            (fill, border, Color32::WHITE, Color32::WHITE)
        }
    }
}

pub fn paint(painter: &Painter, theme: &Theme, icon: &[IconShape], rect: Rect, colour: Color32) {
    let scale = rect.width() / theme.icons.grid;
    let at = |[x, y]: [f32; 2]| -> Pos2 { rect.min + Vec2::new(x, y) * scale };
    let outline = |width: Option<f32>| Stroke::new(width.unwrap_or(theme.icons.stroke) * scale, colour);
    for shape in icon {
        match shape {
            IconShape::Line { points, closed, width } => {
                let path: Vec<Pos2> = points.iter().copied().map(at).collect();
                if *closed {
                    painter.add(Shape::closed_line(path, outline(*width)));
                } else {
                    painter.line(path, outline(*width));
                }
            }
            IconShape::Circle { center, radius, fill } => {
                if *fill {
                    painter.circle_filled(at(*center), radius * scale, colour);
                } else {
                    painter.circle_stroke(at(*center), radius * scale, outline(None));
                }
            }
            IconShape::Rect { rect: [x, y, width, height], corner, fill } => {
                let shape_rect = Rect::from_min_size(at([*x, *y]), Vec2::new(*width, *height) * scale);
                let radius = CornerRadius::same((corner * scale).round() as u8);
                if *fill {
                    painter.rect_filled(shape_rect, radius, colour);
                } else {
                    painter.rect_stroke(shape_rect, radius, outline(None), StrokeKind::Middle);
                }
            }
        }
    }
}
