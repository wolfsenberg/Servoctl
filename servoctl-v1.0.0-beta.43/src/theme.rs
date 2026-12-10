//! The design system: one palette per appearance, one type scale, one set of control sizes, and the
//! handful of widgets the interface is built from. Everything on screen goes through here so it
//! looks like one thing.
//!
//! Sizes (points, before the operator's text-size scale):
//!   control height 36 · small control 30 · corner radius 8 · card radius 12 · gutter 12 · section gap 16
//! Forms: a label column of `LABEL_W` so every control in a group starts on the same line.
//! Surfaces: flat, a hairline border, no glow; depth comes from the three surface steps only.
//! Type: Inter (regular / medium / semibold) for everything read, JetBrains Mono for numbers that change.
//! Colour: one accent (blue) for selection and primary actions; green = fine, orange = needs you,
//! red = stop and danger. Never colour alone: every state also has a word.

use egui::{
    Color32, FontFamily, FontId, Response, RichText, Rounding, Stroke, TextStyle, Ui, Vec2,
};

pub const CONTROL_H: f32 = 36.0;
pub const SMALL_H: f32 = 30.0;
pub const RADIUS: f32 = 8.0;
pub const CARD_RADIUS: f32 = 12.0;
pub const GUTTER: f32 = 12.0;
pub const SECTION_GAP: f32 = 16.0;
/// The label column of a form row.
pub const LABEL_W: f32 = 112.0;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub surface2: Color32,
    pub surface3: Color32,
    pub separator: Color32,
    pub text: Color32,
    pub text2: Color32,
    pub text3: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub green: Color32,
    pub orange: Color32,
    pub red: Color32,
    pub yellow: Color32,
    pub dark: bool,
}

pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: Color32::from_rgb(0x10, 0x11, 0x13),
            surface: Color32::from_rgb(0x18, 0x19, 0x1C),
            surface2: Color32::from_rgb(0x22, 0x23, 0x27),
            surface3: Color32::from_rgb(0x2D, 0x2E, 0x33),
            separator: Color32::from_rgb(0x29, 0x2A, 0x2F),
            text: Color32::from_rgb(0xED, 0xED, 0xF0),
            text2: Color32::from_rgb(0xA3, 0xA3, 0xAC),
            text3: Color32::from_rgb(0x6C, 0x6C, 0x75),
            accent: Color32::from_rgb(0x3B, 0x82, 0xF6),
            accent_soft: Color32::from_rgb(0x17, 0x2A, 0x47),
            green: Color32::from_rgb(0x22, 0xC5, 0x5E),
            orange: Color32::from_rgb(0xF5, 0x9E, 0x0B),
            red: Color32::from_rgb(0xEF, 0x44, 0x44),
            yellow: Color32::from_rgb(0xFA, 0xCC, 0x15),
            dark: true,
        }
    } else {
        Palette {
            bg: Color32::from_rgb(0xF4, 0xF4, 0xF6),
            surface: Color32::WHITE,
            surface2: Color32::from_rgb(0xEF, 0xEF, 0xF2),
            surface3: Color32::from_rgb(0xE3, 0xE3, 0xE8),
            separator: Color32::from_rgb(0xE0, 0xE0, 0xE6),
            text: Color32::from_rgb(0x18, 0x18, 0x1B),
            text2: Color32::from_rgb(0x5A, 0x5A, 0x65),
            text3: Color32::from_rgb(0x98, 0x98, 0xA2),
            accent: Color32::from_rgb(0x25, 0x63, 0xEB),
            accent_soft: Color32::from_rgb(0xDC, 0xE6, 0xFD),
            green: Color32::from_rgb(0x16, 0xA3, 0x4A),
            orange: Color32::from_rgb(0xD9, 0x77, 0x06),
            red: Color32::from_rgb(0xDC, 0x26, 0x26),
            yellow: Color32::from_rgb(0xCA, 0x8A, 0x04),
            dark: false,
        }
    }
}

/// Named text styles beyond egui's five.
pub fn title() -> TextStyle {
    TextStyle::Name("title".into())
}
pub fn hero() -> TextStyle {
    TextStyle::Name("hero".into())
}
pub fn caption() -> TextStyle {
    TextStyle::Name("caption".into())
}
pub fn strong() -> TextStyle {
    TextStyle::Name("strong".into())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".into(),
        egui::FontData::from_static(include_bytes!("../assets/Inter-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "inter-medium".into(),
        egui::FontData::from_static(include_bytes!("../assets/Inter-Medium.ttf")).into(),
    );
    fonts.font_data.insert(
        "inter-semibold".into(),
        egui::FontData::from_static(include_bytes!("../assets/Inter-SemiBold.ttf")).into(),
    );
    fonts.font_data.insert(
        "mono".into(),
        egui::FontData::from_static(include_bytes!("../assets/JetBrainsMono-Medium.ttf")).into(),
    );
    // Inter first; egui's own fonts stay behind it for symbols and emoji.
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".into());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "mono".into());
    fonts.families.insert(
        FontFamily::Name("medium".into()),
        vec!["inter-medium".into(), "inter".into()],
    );
    fonts.families.insert(
        FontFamily::Name("semibold".into()),
        vec!["inter-semibold".into(), "inter".into()],
    );
    ctx.set_fonts(fonts);
}

pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Apply the palette, spacing and type scale to the context.
pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = palette(dark);
    let mut v = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.extreme_bg_color = p.surface2;
    v.faint_bg_color = p.surface2;
    v.window_rounding = Rounding::same(CARD_RADIUS);
    v.window_stroke = Stroke::new(1.0_f32, p.separator);
    v.window_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 16.0),
        blur: 40.0,
        spread: 0.0,
        color: Color32::from_black_alpha(if dark { 140 } else { 36 }),
    };
    v.popup_shadow = v.window_shadow;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    v.hyperlink_color = p.accent;
    v.override_text_color = Some(p.text);
    v.widgets.noninteractive.bg_fill = p.surface;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.separator);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.noninteractive.rounding = Rounding::same(RADIUS);
    v.widgets.inactive.bg_fill = p.surface2;
    v.widgets.inactive.weak_bg_fill = p.surface2;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.rounding = Rounding::same(RADIUS);
    v.widgets.hovered.bg_fill = p.surface3;
    v.widgets.hovered.weak_bg_fill = p.surface3;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.hovered.rounding = Rounding::same(RADIUS);
    v.widgets.hovered.expansion = 0.0;
    v.widgets.active.bg_fill = p.accent_soft;
    v.widgets.active.weak_bg_fill = p.accent_soft;
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.active.rounding = Rounding::same(RADIUS);
    v.widgets.active.expansion = 0.0;
    v.widgets.open.bg_fill = p.surface3;
    v.widgets.open.weak_bg_fill = p.surface3;
    v.widgets.open.rounding = Rounding::same(RADIUS);
    v.widgets.open.bg_stroke = Stroke::NONE;
    v.striped = true;
    v.slider_trailing_fill = true;
    ctx.set_visuals(v);

    let mut s = (*ctx.style()).clone();
    s.spacing.item_spacing = Vec2::new(8.0, 8.0);
    s.spacing.button_padding = Vec2::new(14.0, 7.0);
    s.spacing.interact_size = Vec2::new(60.0, CONTROL_H);
    s.spacing.window_margin = egui::Margin::same(20.0);
    s.spacing.menu_margin = egui::Margin::same(8.0);
    s.spacing.indent = 18.0;
    s.spacing.combo_width = 160.0;
    s.spacing.icon_width = 18.0;
    s.spacing.icon_width_inner = 10.0;
    s.text_styles
        .insert(TextStyle::Body, FontId::new(15.0, FontFamily::Proportional));
    s.text_styles
        .insert(TextStyle::Button, FontId::new(15.0, medium()));
    s.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.5, FontFamily::Proportional),
    );
    s.text_styles
        .insert(TextStyle::Heading, FontId::new(17.0, semibold()));
    s.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(14.0, FontFamily::Monospace),
    );
    s.text_styles.insert(title(), FontId::new(20.0, semibold()));
    s.text_styles
        .insert(hero(), FontId::new(30.0, FontFamily::Monospace));
    s.text_styles
        .insert(caption(), FontId::new(13.0, FontFamily::Proportional));
    s.text_styles
        .insert(strong(), FontId::new(15.0, semibold()));
    s.visuals.button_frame = true;
    s.animation_time = 0.12;
    ctx.set_style(s);
}

// -- widgets ---------------------------------------------------------------------------

pub fn pal(ui: &Ui) -> Palette {
    palette(ui.visuals().dark_mode)
}

/// Text in the muted secondary colour.
pub fn secondary(ui: &Ui, text: impl Into<String>) -> RichText {
    RichText::new(text).color(pal(ui).text2)
}

pub fn caption_text(ui: &Ui, text: impl Into<String>) -> RichText {
    RichText::new(text)
        .text_style(caption())
        .color(pal(ui).text2)
}

/// A section header: a semibold title and an optional one-line explanation.
pub fn section(ui: &mut Ui, title_text: &str, subtitle: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(title_text).text_style(TextStyle::Heading));
    if !subtitle.is_empty() {
        ui.label(caption_text(ui, subtitle));
    }
    ui.add_space(6.0);
}

pub fn gap(ui: &mut Ui) {
    ui.add_space(SECTION_GAP);
}

fn sized_button(
    ui: &mut Ui,
    text: RichText,
    fill: Color32,
    stroke: Stroke,
    h: f32,
    min_w: f32,
) -> Response {
    let b = egui::Button::new(text)
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(RADIUS))
        .min_size(Vec2::new(min_w, h));
    ui.add(b)
}

/// The one filled, accent-coloured action in a group.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    let p = pal(ui);
    sized_button(
        ui,
        RichText::new(text).color(Color32::WHITE),
        p.accent,
        Stroke::NONE,
        CONTROL_H,
        96.0,
    )
}

/// An ordinary action.
pub fn button(ui: &mut Ui, text: &str) -> Response {
    let p = pal(ui);
    sized_button(
        ui,
        RichText::new(text).color(p.text),
        p.surface2,
        Stroke::NONE,
        CONTROL_H,
        80.0,
    )
}

/// A quieter action, for rows with several.
pub fn small(ui: &mut Ui, text: &str) -> Response {
    let p = pal(ui);
    sized_button(
        ui,
        RichText::new(text).color(p.text).size(13.5),
        p.surface2,
        Stroke::NONE,
        SMALL_H,
        52.0,
    )
}

/// A destructive action: red text, plain fill. The red fill is reserved for the stop.
pub fn danger(ui: &mut Ui, text: &str) -> Response {
    let p = pal(ui);
    sized_button(
        ui,
        RichText::new(text).color(p.red),
        p.surface2,
        Stroke::NONE,
        CONTROL_H,
        80.0,
    )
}

/// The stop itself: filled red, larger, impossible to miss.
pub fn stop_button(ui: &mut Ui, text: &str) -> Response {
    let p = pal(ui);
    sized_button(
        ui,
        RichText::new(text)
            .color(Color32::WHITE)
            .size(16.0)
            .family(semibold()),
        p.red,
        Stroke::NONE,
        40.0,
        150.0,
    )
}

/// A rounded capsule with a word in it: a state, never only a colour.
pub fn pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let font = FontId::new(12.5, medium());
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, color);
    let size = galley.size() + Vec2::new(18.0, 8.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let fill = Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        if pal(ui).dark { 38 } else { 28 },
    );
    ui.painter()
        .rect_filled(rect, Rounding::same(size.y / 2.0), fill);
    ui.painter()
        .galley(rect.min + Vec2::new(9.0, 4.0), galley, color);
    response
}

/// A small monospace tag, for key hints.
pub fn key_chip(ui: &mut Ui, text: &str) -> Response {
    let p = pal(ui);
    let font = FontId::new(12.0, FontFamily::Monospace);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, p.text2);
    let size = galley.size() + Vec2::new(12.0, 6.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(
        rect,
        Rounding::same(6.0),
        p.surface2,
        Stroke::new(1.0_f32, p.separator),
    );
    ui.painter()
        .galley(rect.min + Vec2::new(6.0, 3.0), galley, p.text2);
    response
}

/// A segmented control. Returns the newly chosen index when it changes.
pub fn segmented(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    selected: usize,
    labels: &[&str],
    tips: &[&str],
) -> Option<usize> {
    segmented_in(ui, id, selected, labels, tips, None)
}

/// A segmented control as wide as `width`, its segments sharing it equally (the inspector's
/// tabs: a bar that ends where the panel ends).
pub fn segmented_wide(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    selected: usize,
    labels: &[&str],
    tips: &[&str],
    width: f32,
) -> Option<usize> {
    segmented_in(ui, id, selected, labels, tips, Some(width))
}

fn segmented_in(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    selected: usize,
    labels: &[&str],
    tips: &[&str],
    wide: Option<f32>,
) -> Option<usize> {
    let p = pal(ui);
    let mut chosen = None;
    let h = CONTROL_H - 4.0;
    let pad = 14.0;
    let font = FontId::new(14.0, medium());
    let mut widths: Vec<f32> = labels
        .iter()
        .map(|l| {
            ui.painter()
                .layout_no_wrap(l.to_string(), font.clone(), p.text)
                .size()
                .x
                + pad * 2.0
        })
        .collect();
    if let Some(wide) = wide {
        let each = ((wide - 4.0) / labels.len().max(1) as f32).max(1.0);
        widths.iter_mut().for_each(|w| *w = each);
    }
    let total = widths.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, h + 4.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(RADIUS), p.surface2);
    let mut x = rect.left() + 2.0;
    for (i, label) in labels.iter().enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.top() + 2.0), Vec2::new(widths[i], h));
        let resp = ui.interact(r, ui.id().with((&id, i)), egui::Sense::click());
        let on = ui.ctx().animate_bool(resp.id.with("on"), i == selected);
        if on > 0.0 {
            let fill = if p.dark { p.surface3 } else { p.surface };
            ui.painter().rect(
                r,
                Rounding::same(RADIUS - 2.0),
                Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), (on * 255.0) as u8),
                if p.dark {
                    Stroke::NONE
                } else {
                    Stroke::new(1.0_f32, faint_of(p.separator, on))
                },
            );
        } else if resp.hovered() {
            ui.painter().rect_filled(
                r,
                Rounding::same(RADIUS - 2.0),
                Color32::from_white_alpha(if p.dark { 10 } else { 0 }),
            );
        }
        let color = if i == selected { p.text } else { p.text2 };
        ui.painter().text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font.clone(),
            color,
        );
        if let Some(tip) = tips.get(i) {
            resp.clone().on_hover_text(*tip);
        }
        if resp.clicked() && i != selected {
            chosen = Some(i);
        }
        x += widths[i];
    }
    chosen
}

/// The frame a card or a sheet sits in.
pub fn card(ui: &Ui, selected: bool, hovered: bool) -> egui::Frame {
    let p = pal(ui);
    let stroke = if selected {
        Stroke::new(2.0_f32, p.accent)
    } else if hovered {
        Stroke::new(1.0_f32, p.surface3)
    } else {
        Stroke::new(1.0_f32, p.separator)
    };
    egui::Frame::none()
        .fill(p.surface)
        .stroke(stroke)
        .rounding(Rounding::same(CARD_RADIUS))
        .inner_margin(egui::Margin::same(16.0))
        .shadow(egui::epaint::Shadow {
            offset: Vec2::new(0.0, 1.0),
            blur: 3.0,
            spread: 0.0,
            color: Color32::from_black_alpha(if p.dark { 0 } else { 10 }),
        })
}

/// `c` at `share` of its alpha.
fn faint_of(c: Color32, share: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r(),
        c.g(),
        c.b(),
        (c.a() as f32 * share.clamp(0.0, 1.0)) as u8,
    )
}

/// A group of settings in an inset panel, under a small title.
pub fn group(ui: &mut Ui, title_text: &str, add: impl FnOnce(&mut Ui)) {
    let p = pal(ui);
    inset(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if !title_text.is_empty() {
            ui.label(RichText::new(title_text).text_style(strong()).color(p.text));
            ui.add_space(8.0);
        }
        add(ui);
    });
    ui.add_space(10.0);
}

/// One row of a form: its label in the label column, the control after it, every row's
/// control starting on the same line.
pub fn form_row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal(ui);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(LABEL_W, CONTROL_H), egui::Sense::hover());
        ui.painter().text(
            rect.left_center(),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::new(14.0, FontFamily::Proportional),
            p.text2,
        );
        add(ui)
    })
    .inner
}

/// A quiet action with no fill until hovered (Help, the View menu's neighbours).
pub fn ghost(ui: &mut Ui, text: &str) -> Response {
    let p = pal(ui);
    sized_button(
        ui,
        RichText::new(text).color(p.text2).size(14.0),
        Color32::TRANSPARENT,
        Stroke::NONE,
        SMALL_H,
        40.0,
    )
}

/// A flat panel frame (the inspector's sections).
pub fn inset(ui: &Ui) -> egui::Frame {
    let p = pal(ui);
    egui::Frame::none()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.separator))
        .rounding(Rounding::same(CARD_RADIUS))
        .inner_margin(egui::Margin::same(14.0))
}

/// A thin progress bar.
pub fn progress(ui: &mut Ui, fraction: f32, color: Color32) {
    let p = pal(ui);
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(3.0), p.surface3);
    let f =
        ui.ctx()
            .animate_value_with_time(ui.id().with("progress"), fraction.clamp(0.0, 1.0), 0.25);
    let fill = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * f, rect.height()));
    ui.painter().rect_filled(fill, Rounding::same(3.0), color);
}

/// The servoctl mark: a servo horn with a position needle.
pub fn paint_mark(
    painter: &egui::Painter,
    centre: egui::Pos2,
    size: f32,
    needle_deg: f32,
    dark: bool,
) {
    let p = palette(dark);
    let r = size * 0.44;
    painter.circle(
        centre,
        r,
        p.surface2,
        Stroke::new((size * 0.07).max(2.0), p.accent),
    );
    painter.circle_filled(centre, size * 0.20, p.text);
    let hs = size * 0.105;
    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        painter.circle_filled(
            centre + Vec2::new(dx * hs, dy * hs),
            size * 0.035,
            p.surface2,
        );
    }
    let a = needle_deg.to_radians();
    let tip = centre + Vec2::new(a.cos(), a.sin()) * size * 0.36;
    painter.line_segment([centre, tip], Stroke::new((size * 0.06).max(2.0), p.green));
    painter.circle_filled(centre, size * 0.045, p.green);
}

/// Smoothly follow a value: the readouts never jump, they glide.
#[allow(dead_code)]
pub fn eased(ui: &Ui, id: impl std::hash::Hash, target: f32, seconds: f32) -> f32 {
    ui.ctx()
        .animate_value_with_time(ui.id().with(id), target, seconds)
}

/// An on/off switch with its label: the shape people know from their phones.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let p = pal(ui);
    let size = Vec2::new(44.0, 26.0);
    let resp = ui.horizontal(|ui| {
        let (rect, mut r) = ui.allocate_exact_size(size, egui::Sense::click());
        if r.clicked() {
            *on = !*on;
            r.mark_changed();
        }
        let t = ui.ctx().animate_bool(r.id, *on);
        let track = egui::lerp(egui::Rgba::from(p.surface3)..=egui::Rgba::from(p.green), t);
        ui.painter()
            .rect_filled(rect, Rounding::same(13.0), Color32::from(track));
        let x = egui::lerp((rect.left() + 13.0)..=(rect.right() - 13.0), t);
        ui.painter()
            .circle_filled(egui::pos2(x, rect.center().y), 11.0, Color32::WHITE);
        let l = ui.add(egui::Label::new(label).sense(egui::Sense::click()));
        if l.clicked() {
            *on = !*on;
            r.mark_changed();
        }
        r
    });
    resp.inner
}
