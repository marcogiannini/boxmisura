//! Aspetto grafico di BoxMisura (lo stesso di BoxSentry): colori di Marco's Box, caratteri e componenti riutilizzabili.

use crate::icons::Icon;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Margin, Pos2, Rect, RichText, Sense, Stroke, TextStyle, Ui, Vec2,
};

/// Colori di un tema.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub card_border: Color32,
    pub raised: Color32,
    pub on_accent: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub ok: Color32,
    pub info: Color32,
    pub warn: Color32,
    pub crit: Color32,
}

pub const ORANGE: Color32 = Color32::from_rgb(0xff, 0x8a, 0x1f);
pub const ORANGE_DARK: Color32 = Color32::from_rgb(0xc2, 0x41, 0x0c);

pub const DARK: Palette = Palette {
    bg: Color32::from_rgb(0x13, 0x15, 0x19),
    sidebar: Color32::from_rgb(0x0d, 0x0f, 0x12),
    card: Color32::from_rgb(0x1c, 0x1f, 0x25),
    card_border: Color32::from_rgb(0x2c, 0x31, 0x39),
    raised: Color32::from_rgb(0x27, 0x2b, 0x33),
    on_accent: Color32::from_rgb(0x1a, 0x0e, 0x02),
    text: Color32::from_rgb(0xec, 0xee, 0xf1),
    weak: Color32::from_rgb(0xa9, 0xb0, 0xb9),
    accent: ORANGE,
    accent_soft: Color32::from_rgb(0x3a, 0x26, 0x12),
    ok: Color32::from_rgb(0x3f, 0xc1, 0x5e),
    info: Color32::from_rgb(0x5a, 0x9c, 0xff),
    warn: Color32::from_rgb(0xf5, 0xa5, 0x24),
    crit: Color32::from_rgb(0xf2, 0x55, 0x4f),
};

pub const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(0xf4, 0xf5, 0xf7),
    sidebar: Color32::from_rgb(0xff, 0xff, 0xff),
    card: Color32::from_rgb(0xff, 0xff, 0xff),
    card_border: Color32::from_rgb(0xe1, 0xe4, 0xe8),
    raised: Color32::from_rgb(0xec, 0xee, 0xf2),
    on_accent: Color32::WHITE,
    text: Color32::from_rgb(0x1b, 0x1f, 0x24),
    weak: Color32::from_rgb(0x55, 0x5e, 0x69),
    accent: ORANGE_DARK,
    accent_soft: Color32::from_rgb(0xff, 0xec, 0xdb),
    ok: Color32::from_rgb(0x1a, 0x7f, 0x37),
    info: Color32::from_rgb(0x1f, 0x6f, 0xd6),
    warn: Color32::from_rgb(0xb3, 0x5c, 0x00),
    crit: Color32::from_rgb(0xc9, 0x25, 0x1d),
};

pub fn pal(ui: &Ui) -> Palette {
    if ui.visuals().dark_mode { DARK } else { LIGHT }
}

/// Imposta caratteri più grandi e i colori di Marco's Box per entrambi i temi.
pub fn install(ctx: &egui::Context) {
    for (theme, p) in [(egui::Theme::Dark, DARK), (egui::Theme::Light, LIGHT)] {
        ctx.style_mut_of(theme, |style| {
            style.text_styles = [
                (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
                (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
                (TextStyle::Button, FontId::new(15.0, FontFamily::Proportional)),
                (TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional)),
                (TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace)),
            ]
            .into();
            style.spacing.item_spacing = Vec2::new(8.0, 7.0);
            style.spacing.button_padding = Vec2::new(12.0, 6.0);
            style.spacing.interact_size.y = 30.0;
            // Suggerimenti al passaggio del mouse anche se il puntatore si muove un poco
            // (touchpad), e con un'attesa breve.
            style.interaction.show_tooltips_only_when_still = false;
            style.interaction.tooltip_delay = 0.15;
            let v = &mut style.visuals;
            v.panel_fill = p.bg;
            v.window_fill = p.card;
            v.window_stroke = Stroke::new(1.0, p.card_border);
            v.window_corner_radius = CornerRadius::same(14);
            // Sfondo dei campi di testo: diverso da quello delle schede, così si vedono.
            v.extreme_bg_color = if theme == egui::Theme::Dark { Color32::from_rgb(0x0f, 0x11, 0x14) } else { Color32::from_rgb(0xf6, 0xf7, 0xf9) };
            v.faint_bg_color = p.card;
            v.override_text_color = Some(p.text);
            v.weak_text_color = Some(p.weak);
            v.hyperlink_color = p.info;
            v.selection.bg_fill = p.accent_soft;
            v.selection.stroke = Stroke::new(1.5, p.accent);
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.card_border);
            v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
            for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = CornerRadius::same(8);
                w.fg_stroke = Stroke::new(1.0, p.text);
            }
            v.widgets.inactive.weak_bg_fill =
                if theme == egui::Theme::Dark { Color32::from_rgb(0x2a, 0x2f, 0x37) } else { Color32::from_rgb(0xec, 0xee, 0xf1) };
            v.widgets.inactive.bg_fill = v.widgets.inactive.weak_bg_fill;
            // Bordo visibile per campi di testo e caselle di spunta.
            v.widgets.inactive.bg_stroke =
                Stroke::new(1.0, if theme == egui::Theme::Dark { Color32::from_rgb(0x3a, 0x40, 0x4a) } else { Color32::from_rgb(0xc4, 0xc9, 0xd0) });
            v.widgets.hovered.weak_bg_fill = p.accent_soft;
            v.widgets.hovered.bg_fill = p.accent_soft;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
            v.widgets.active.weak_bg_fill = p.accent.gamma_multiply(0.5);
            v.widgets.active.bg_fill = v.widgets.active.weak_bg_fill;
        });
    }
}

/// Scheda con sfondo, bordo e, se indicato, una striscia colorata a sinistra.
pub fn card<R>(ui: &mut Ui, stripe: Option<Color32>, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui);
    let left = if stripe.is_some() { 20 } else { 16 };
    let resp = egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.card_border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin { left, right: 16, top: 14, bottom: 14 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Allineamento a sinistra (non giustificato), anche dentro le colonne.
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), add).inner
        });
    if let Some(c) = stripe {
        let r = resp.response.rect;
        let bar = Rect::from_min_max(Pos2::new(r.left(), r.top()), Pos2::new(r.left() + 5.0, r.bottom()));
        ui.painter().rect_filled(bar, CornerRadius { nw: 12, sw: 12, ne: 0, se: 0 }, c);
    }
    resp.inner
}

/// Pulsante principale (arancione).
pub fn primary_button(ui: &mut Ui, text: &str, enabled: bool, width: f32) -> egui::Response {
    let p = pal(ui);
    let b = egui::Button::new(RichText::new(text).strong().size(15.5).color(p.on_accent)).fill(p.accent).stroke(Stroke::NONE).corner_radius(CornerRadius::same(12));
    let w = ui.available_width().min(width);
    ui.add_enabled_ui(enabled, |ui| ui.add_sized([w, 44.0], b)).inner
}

/// Testo secondario (grigio) che va a capo.
pub fn weak(ui: &mut Ui, text: impl Into<String>) {
    let p = pal(ui);
    ui.add(egui::Label::new(RichText::new(text.into()).color(p.weak)).wrap());
}

/// Disegna un'icona dentro `rect`.
pub fn paint_icon(painter: &egui::Painter, icon: Icon, rect: Rect, color: Color32) {
    let k = rect.width() / 24.0;
    let s = Stroke::new((1.8 * k).max(1.2), color);
    for l in icon {
        let pts: Vec<Pos2> = l.iter().map(|p| rect.min + Vec2::new(p[0], p[1]) * k).collect();
        // I tratti lunghissimi un centesimo sono puntini.
        if pts.len() == 2 && pts[0].distance(pts[1]) < 0.5 {
            painter.circle_filled(pts[0], 1.35 * k, color);
        } else {
            painter.add(egui::Shape::line(pts, s));
        }
    }
}

/// Linea di quota, come nelle tavole di un progetto: è il segno di BoxMisura.
pub fn quota(painter: &egui::Painter, a: Pos2, b: Pos2, color: Color32, bold: bool, ends: [bool; 2]) {
    painter.line_segment([a, b], Stroke::new(if bold { 3.0 } else { 1.5 }, color));
    for p in [a, b].iter().zip(ends).filter(|x| x.1).map(|x| *x.0) {
        painter.line_segment([p + Vec2::new(-4.5, 4.5), p + Vec2::new(4.5, -4.5)], Stroke::new(2.0, color));
    }
}

fn hand(ui: &mut Ui, size: Vec2, enabled: bool, label: &str) -> (Rect, egui::Response) {
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if resp.has_focus() {
        ui.painter().rect_stroke(rect, CornerRadius::same(10), Stroke::new(2.0, pal(ui).accent), egui::StrokeKind::Inside);
    }
    (rect, if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp })
}

/// Barra dei passi: una catena di quote, con il tratto corrente più marcato. Restituisce il passo scelto.
pub fn rail(ui: &mut Ui, steps: &[(&str, bool)], current: usize, width: f32) -> Option<usize> {
    let p = pal(ui);
    let mut pick = None;
    ui.spacing_mut().item_spacing.x = 0.0;
    for (i, (label, enabled)) in steps.iter().enumerate() {
        let (r, resp) = hand(ui, Vec2::new(width, 44.0), *enabled, label);
        let on = i == current;
        if resp.hovered() && *enabled && !on {
            ui.painter().rect_filled(r.shrink2(Vec2::new(6.0, 4.0)), CornerRadius::same(8), p.card);
        }
        let c = if i <= current { p.accent } else if *enabled { p.weak } else { p.card_border };
        let y = r.bottom() - 9.0;
        quota(ui.painter(), Pos2::new(r.left(), y), Pos2::new(r.right(), y), c, on, [i == 0, true]);
        let t = if on { p.text } else if *enabled { p.weak } else { p.weak.gamma_multiply(0.5) };
        let g = ui.painter().layout_no_wrap((*label).into(), FontId::proportional(15.0), t);
        let at = Pos2::new(r.center().x - g.size().x / 2.0, r.top() + 4.0);
        ui.painter().galley(at, g.clone(), t);
        if on {
            // egui non ha il grassetto: un secondo passaggio a mezzo punto rinforza il testo.
            ui.painter().galley(at + Vec2::new(0.5, 0.0), g, t);
        }
        if resp.clicked() {
            pick = Some(i);
        }
    }
    pick
}

/// Pulsante con la sola icona.
pub fn icon_only(ui: &mut Ui, icon: Icon, label: &str, enabled: bool) -> egui::Response {
    let p = pal(ui);
    let (r, resp) = hand(ui, Vec2::splat(36.0), enabled, label);
    if resp.hovered() && enabled {
        ui.painter().rect_filled(r, CornerRadius::same(10), p.card_border);
    }
    paint_icon(ui.painter(), icon, Rect::from_center_size(r.center(), Vec2::splat(21.0)), if enabled { p.text } else { p.weak.gamma_multiply(0.4) });
    resp.on_hover_text(label)
}

/// Pulsante largo con icona e testo.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str, primary: bool, enabled: bool, width: f32) -> egui::Response {
    let p = pal(ui);
    let (r, resp) = hand(ui, Vec2::new(width, 44.0), enabled, label);
    let (mut fill, ink) = if primary { (p.accent, p.on_accent) } else { (p.raised, p.accent) };
    if resp.hovered() && enabled {
        fill = if primary { p.accent.gamma_multiply(0.88) } else { p.card_border };
    }
    let k = if enabled { 1.0 } else { 0.4 };
    ui.painter().rect_filled(r, CornerRadius::same(12), fill.gamma_multiply(k));
    let ink = ink.gamma_multiply(k);
    let g = ui.painter().layout_no_wrap(label.into(), FontId::proportional(15.5), ink);
    let x = r.center().x - (g.size().x + 30.0) / 2.0;
    paint_icon(ui.painter(), icon, Rect::from_center_size(Pos2::new(x + 10.0, r.center().y), Vec2::splat(20.0)), ink);
    let at = Pos2::new(x + 30.0, r.center().y - g.size().y / 2.0);
    ui.painter().galley(at, g.clone(), ink);
    ui.painter().galley(at + Vec2::new(0.4, 0.0), g, ink);
    resp
}

/// Casella con l'icona sopra e il nome sotto: strumenti e azioni.
pub fn tile(ui: &mut Ui, icon: Icon, label: &str, color: Color32, on: bool, width: f32) -> egui::Response {
    let p = pal(ui);
    let (r, resp) = hand(ui, Vec2::new(width, 58.0), true, label);
    if on {
        ui.painter().rect(r, CornerRadius::same(11), color.gamma_multiply(0.22), Stroke::new(1.2, color), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(11), p.card_border);
    }
    let tint = if color == p.text && !on { p.weak } else { color };
    paint_icon(ui.painter(), icon, Rect::from_center_size(r.center() - Vec2::new(0.0, 9.0), Vec2::splat(22.0)), tint);
    ui.painter().text(Pos2::new(r.center().x, r.bottom() - 14.0), Align2::CENTER_CENTER, label, FontId::proportional(12.0), if on { p.text } else { p.weak });
    resp
}

/// Voce di menu con icona.
pub fn menu_item(ui: &mut Ui, icon: Icon, label: &str, hint: &str) -> bool {
    let p = pal(ui);
    let (r, resp) = hand(ui, Vec2::new(270.0, 38.0), true, label);
    if resp.hovered() {
        ui.painter().rect_filled(r, CornerRadius::same(9), p.accent_soft);
    }
    paint_icon(ui.painter(), icon, Rect::from_center_size(r.left_center() + Vec2::new(21.0, 0.0), Vec2::splat(20.0)), p.accent);
    ui.painter().text(r.left_center() + Vec2::new(44.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(15.0), p.text);
    ui.painter().text(r.right_center() - Vec2::new(10.0, 0.0), Align2::RIGHT_CENTER, hint, FontId::proportional(13.0), p.weak);
    let hit = resp.clicked();
    if hit {
        ui.close();
    }
    hit
}
