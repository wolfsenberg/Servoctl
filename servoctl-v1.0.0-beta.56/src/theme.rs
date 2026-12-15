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
    // An instrument panel, not a poster: graphite neutrals carry everything, one quiet blue
    // marks what is chosen or pressed, and green, amber and red are kept for the state of the
    // arm (well, needs a look, stopped or failed) and never used for decoration. All of them
    // are a little greyed, so that none shouts over the numbers.
    if dark {
        Palette {
            bg: Color32::from_rgb(0x11, 0x13, 0x16),
            surface: Color32::from_rgb(0x18, 0x1B, 0x1F),
            surface2: Color32::from_rgb(0x20, 0x24, 0x29),
            surface3: Color32::from_rgb(0x2B, 0x30, 0x37),
            separator: Color32::from_rgb(0x29, 0x2E, 0x35),
            text: Color32::from_rgb(0xE8, 0xEA, 0xED),
            text2: Color32::from_rgb(0xA0, 0xA7, 0xB1),
            text3: Color32::from_rgb(0x6B, 0x72, 0x7C),
            accent: Color32::from_rgb(0x5B, 0x8D, 0xEF),
            accent_soft: Color32::from_rgb(0x1B, 0x2A, 0x45),
            green: Color32::from_rgb(0x3D, 0xBE, 0x8B),
            orange: Color32::from_rgb(0xE0, 0xA3, 0x3E),
            red: Color32::from_rgb(0xE5, 0x53, 0x4B),
            yellow: Color32::from_rgb(0xD9, 0xB6, 0x48),
            dark: true,
        }
    } else {
        Palette {
            bg: Color32::from_rgb(0xF5, 0xF6, 0xF7),
            surface: Color32::WHITE,
            surface2: Color32::from_rgb(0xEE, 0xF0, 0xF2),
            surface3: Color32::from_rgb(0xE1, 0xE4, 0xE8),
            separator: Color32::from_rgb(0xDF, 0xE2, 0xE6),
            text: Color32::from_rgb(0x1A, 0x1D, 0x21),
            text2: Color32::from_rgb(0x59, 0x60, 0x6A),
            text3: Color32::from_rgb(0x94, 0x9B, 0xA5),
            accent: Color32::from_rgb(0x3B, 0x6F, 0xD9),
            accent_soft: Color32::from_rgb(0xDD, 0xE7, 0xFB),
            green: Color32::from_rgb(0x1E, 0x9E, 0x6A),
            orange: Color32::from_rgb(0xC7, 0x85, 0x1A),
            red: Color32::from_rgb(0xD1, 0x3B, 0x34),
            yellow: Color32::from_rgb(0xB8, 0x92, 0x1A),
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
    // What can be scrolled shows it: a thin handle that is always there (and widens under
    // the pointer), in room of its own beside the page, so that it lies on nothing.
    s.spacing.scroll = egui::style::ScrollStyle {
        floating: true,
        bar_width: 8.0,
        floating_width: 3.0,
        floating_allocated_width: 7.0,
        dormant_background_opacity: 0.0,
        dormant_handle_opacity: 0.5,
        active_handle_opacity: 0.8,
        ..egui::style::ScrollStyle::floating()
    };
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
    // A state is said in plain words on a quiet chip, with one dot of colour for which kind of
    // state it is: the colour codes, the words say.
    let p = pal(ui);
    let font = FontId::new(12.5, medium());
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, p.text);
    const DOT: f32 = 7.0;
    let size = galley.size() + Vec2::new(18.0 + DOT + 6.0, 8.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(
        rect,
        Rounding::same(size.y / 2.0),
        p.surface2,
        Stroke::new(1.0_f32, p.separator),
    );
    ui.painter().circle_filled(
        egui::pos2(rect.left() + 9.0 + DOT / 2.0, rect.center().y),
        DOT / 2.0,
        color,
    );
    ui.painter()
        .galley(rect.min + Vec2::new(9.0 + DOT + 6.0, 4.0), galley, p.text);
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
        Stroke::new(1.5_f32, p.accent)
    } else if hovered {
        Stroke::new(1.0_f32, p.surface3)
    } else {
        Stroke::new(1.0_f32, p.separator)
    };
    // A card stands a little off the page; the chosen one is lit from behind by the accent,
    // so that which joint the arrow keys drive is seen from across the room.
    let shadow = if selected {
        egui::epaint::Shadow {
            offset: Vec2::ZERO,
            blur: 18.0,
            spread: 0.0,
            color: faint_of(p.accent, if p.dark { 0.30 } else { 0.22 }),
        }
    } else {
        egui::epaint::Shadow {
            offset: Vec2::new(0.0, 2.0),
            blur: 8.0,
            spread: 0.0,
            color: Color32::from_black_alpha(if p.dark { 50 } else { 12 }),
        }
    };
    egui::Frame::none()
        .fill(p.surface)
        .stroke(stroke)
        .rounding(Rounding::same(CARD_RADIUS))
        .inner_margin(egui::Margin::same(16.0))
        .shadow(shadow)
}

/// Where something is between two ends, as an instrument shows it: a track, a tick where
/// nought is, the stretch from nought to where it is now filled in, and a knob there. The
/// colour is the state's (the same as the dot on the pill beside it); `goal`, a thin tick, is
/// where it is being sent. `x_of` gives the place on the track for a value.
pub fn gauge(
    ui: &Ui,
    rect: egui::Rect,
    x_of: impl Fn(f32) -> f32,
    nought_in_range: bool,
    value: f32,
    goal: Option<f32>,
    color: Color32,
) {
    let p = pal(ui);
    let painter = ui.painter();
    let y = rect.center().y;
    let track = egui::Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 6.0));
    painter.rect_filled(track, Rounding::same(3.0), p.surface3);
    let x = x_of(value);
    if nought_in_range {
        let x0 = x_of(0.0);
        let (a, b) = if x < x0 { (x, x0) } else { (x0, x) };
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(a, track.top()), egui::pos2(b, track.bottom())),
            Rounding::same(3.0),
            faint_of(color, 0.55),
        );
        painter.rect_filled(
            egui::Rect::from_center_size(egui::pos2(x0, y), Vec2::new(2.0, 10.0)),
            1.0,
            p.text3,
        );
    }
    if let Some(goal) = goal {
        painter.rect_filled(
            egui::Rect::from_center_size(egui::pos2(x_of(goal), y), Vec2::new(2.0, 14.0)),
            1.0,
            p.accent,
        );
    }
    // The knob: ringed in the card's own colour, so that it reads as standing on the track.
    painter.circle_filled(egui::pos2(x, y), 7.5, p.surface);
    painter.circle_filled(egui::pos2(x, y), 5.5, color);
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

/// The track a meter's fill runs in: a faint step of the fill's own colour, so that the
/// whole bar reads as one thing in one state.
pub fn track_of(ui: &Ui, fill: Color32) -> Color32 {
    let p = pal(ui);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * 0.2).round() as u8;
    Color32::from_rgb(
        mix(p.surface.r(), fill.r()),
        mix(p.surface.g(), fill.g()),
        mix(p.surface.b(), fill.b()),
    )
}

/// A figure that matters, large, with what it is a figure of under it: one of a row of them.
/// (Its figure is in the ink of all text: a figure is read, and what state it stands for is
/// said beside it in words, never by colouring the figure. `size` is the figure's: one figure
/// of a view leads, at 48; the others are 26. All of a row stand on one line.)
pub fn stat(ui: &mut Ui, wide: f32, size: f32, figure: &str, unit: &str, what: &str) {
    let p = pal(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(wide, 78.0), egui::Sense::hover());
    let painter = ui.painter();
    let big = FontId::new(size, semibold());
    let galley = painter.layout_no_wrap(figure.to_owned(), big, p.text);
    let (w, h) = (galley.size().x, galley.size().y);
    let foot = rect.bottom() - 22.0;
    painter.galley(egui::pos2(rect.left(), foot - h), galley, p.text);
    if !unit.is_empty() {
        painter.text(
            egui::pos2(rect.left() + w + 3.0, foot - h * 0.16),
            egui::Align2::LEFT_BOTTOM,
            unit,
            FontId::new((size * 0.42).max(14.0), medium()),
            p.text2,
        );
    }
    painter.text(
        egui::pos2(rect.left(), rect.bottom()),
        egui::Align2::LEFT_BOTTOM,
        what,
        FontId::new(13.0, FontFamily::Proportional),
        p.text2,
    );
}

/// Where a page that scrolls has more of itself above or below, its edge there fades into
/// the page's own colour: nothing looks cut off, and it is plain that there is more.
pub fn scroll_fades<R>(ui: &Ui, out: &egui::scroll_area::ScrollAreaOutput<R>, fill: Color32) {
    const BAND: f32 = 22.0;
    let r = out.inner_rect;
    let below = out.content_size.y - out.state.offset.y - r.height();
    let above = out.state.offset.y;
    let band = |from: f32, to: f32, strength: f32| {
        let solid = faint_of(fill, strength.clamp(0.0, 1.0));
        let mut mesh = egui::Mesh::default();
        for (y, c) in [(from, solid), (to, Color32::TRANSPARENT)] {
            mesh.colored_vertex(egui::pos2(r.left(), y), c);
            mesh.colored_vertex(egui::pos2(r.right(), y), c);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 2, 3);
        ui.painter().add(egui::Shape::mesh(mesh));
    };
    if below > 1.0 {
        band(r.bottom(), r.bottom() - BAND, below / BAND);
    }
    if above > 1.0 {
        band(r.top(), r.top() + BAND, above / BAND);
    }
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
