//! The window: a toolbar, one card per joint, an inspector on the right, and a status line.
//!
//! Two window modes: **windowed** is a fixed 1280×800 that cannot be resized, so every card and
//! control is always the same size in the same place; **full screen** keeps the same sizes and
//! uses the extra room for more columns of cards. Every row is budgeted to fit at the largest text
//! size, so nothing overlaps.
//!
//! The interface never touches the bus: it sends `Command`s and draws the controller's snapshot.

use crate::arm::*;
use crate::controller::*;
use crate::protocol::*;
use crate::theme::{self, caption_text, pal, secondary, GUTTER};
use egui::{Align, Color32, Key, Layout, RichText, Rounding, TextStyle, Ui, Vec2, ViewportCommand};
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// On Linux the window's title bar is this program's own. What the system draws there differs
/// from desktop to desktop, and where none draws it (GNOME on Wayland) the stand-in is three
/// faint shapes nobody can tell apart. So the bar is drawn here: the name, and three buttons
/// that look like what they do, as on Windows. Windows draws its own, which everybody knows.
pub const OWN_TITLE_BAR: bool = cfg!(target_os = "linux");
pub const TITLE_H: f32 = if OWN_TITLE_BAR { 32.0 } else { 0.0 };
pub const WINDOW: [f32; 2] = [1280.0, 800.0 + TITLE_H];
/// The narrowest a joint's card may be; as many as fit sit side by side, sharing the width.
const CARD_W: f32 = 300.0;
/// The widest: past this a card is only emptier.
const CARD_W_MOST: f32 = 380.0;
/// As tall as what is in it. Three rows of them fit the window; at the largest text size
/// they do so tightened (see `CARD_TIGHT`).
const CARD_H: f32 = 180.0;
const CARD_PAD: f32 = 14.0;
/// Where the cards have less height than they take (the larger text on a small screen), each
/// gives up this much of its margin, top and bottom, and the rows stand this much closer:
/// six cards are on the page together where they can be at all.
const CARD_TIGHT: f32 = 4.0;
const INSPECTOR_W: f32 = 430.0;

/// Per-joint key pairs: the first key is +, the second −.
pub const JOINT_KEYS: [(Key, Key, &str, &str); 8] = [
    (Key::Q, Key::A, "Q", "A"),
    (Key::W, Key::S, "W", "S"),
    (Key::E, Key::D, "E", "D"),
    (Key::R, Key::F, "R", "F"),
    (Key::T, Key::G, "T", "G"),
    (Key::Y, Key::H, "Y", "H"),
    (Key::U, Key::J, "U", "J"),
    (Key::I, Key::K, "I", "K"),
];

/// Text sizes the operator can pick. Capped so the fixed window still fits every row.
const SCALE_STEPS: [f32; 3] = [0.9, 1.0, 1.1];
const SPLASH_MIN: f32 = 1.4;
const SPLASH_MAX: f32 = 8.0;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Setup,
    Calibrate,
    Spray,
    Leader,
    Lidar,
    Log,
}

/// What a mode latch shows itself by.
#[derive(Clone, Copy)]
enum ModeIcon {
    Dance,
    Spray,
}

#[derive(Clone)]
enum Confirm {
    RemoveServo(u8, String),
    ClearCalibration(u8, String),
    ReleaseAll,
    AssignId(u8, u8),
    Doctor,
    SelfCalibrate,
    HardwareReport,
}

/// Where the guided calibration has got to.
#[derive(Clone, Copy, PartialEq)]
enum Wizard {
    /// What it is and what will happen.
    Intro,
    /// Every joint is measuring its travel.
    Sweep,
    /// Saved: what was calibrated, and the arm held again.
    Done,
}

pub struct App {
    shared: Arc<Mutex<Shared>>,
    tx: Sender<Command>,
    mock: bool,
    /// The controller's state as it was at the start of this frame: read only, and shared by
    /// everything drawn in the frame (one copy a frame, not one for each part of the window).
    snapshot: Arc<Shared>,
    /// Where each joint is shown on its card (see `glide`).
    glide: crate::glide::Glide,
    /// Which of `FRAME_STEPS` the window keeps to while something moves.
    frame_step: usize,
    /// The picture on the Spray tab: where it is looked at from, and what has been painted.
    scene: crate::scene::Scene,
    /// That picture is in a window of its own, big.
    scene_big: bool,
    /// The LiDAR's own picture (the arm on a factory floor, at a factory arm's size), and
    /// whether it is out in a window of its own.
    lidar_scene: crate::scene::Scene,
    lidar_big: bool,
    /// What the window is drawn with on this computer (for Setup, Connection).
    drawn_with: String,
    /// The danger zone as the slider has it, until the LiDAR's picture comes back with it;
    /// and whether it has been moved since it was last kept.
    lidar_zone: Option<f32>,
    lidar_zone_moved: bool,
    tab: Tab,
    /// How much height the cards have to stand in (points), as of the last frame.
    cards_room: f32,
    /// The twin was asked for a forecast of this (see `forecast_stamp`), then.
    twin_asked: Option<(u64, std::time::Instant)>,
    cards_tight: bool,
    /// The tab that was shown last frame, and when it was turned to (for its coming up).
    tab_shown: Option<Tab>,
    tab_since: f64,
    selected: usize,
    sent_jog: HashMap<u8, i8>,
    sent_home: bool,
    sent_fine: bool,
    /// By hand on the Spray tab: the arrow keys last said to be held (right, up, slowly).
    sent_hand: (i8, i8, bool),
    /// Operator mode: locked (see `ArmConfig::operator_pin`); whether the lock has been set
    /// from the settings yet; and what is being typed as the PIN.
    locked: bool,
    lock_known: bool,
    pin_typed: String,
    /// Keeping the window light on a slow computer: when the frame before this one began, how
    /// long the window asked to wait after it, how long a frame takes to make (seconds,
    /// evened), and the pace last told to the control loop.
    frame_began: std::time::Instant,
    frame_wait: f32,
    frame_cost: f32,
    pace_told: f32,
    /// The picture is left out because this computer takes too long to draw it; and the
    /// operator has said to draw it all the same.
    picture_out: bool,
    picture_wanted: bool,
    wizard: Option<Wizard>,
    wizard_at: std::time::Instant,
    /// The by-hand assistant is only doing the joints that are not calibrated yet.
    wizard_missing_only: bool,
    /// The hardware report sheet is open, and which report it has already shown.
    show_report: bool,
    report_seen: String,
    /// The one-joint-at-a-time steps are shown (they are tucked away until asked for).
    joint_steps_open: bool,
    show_health: bool,
    /// Which report was asked for: an older one of the other kind is not shown in its place.
    health_kind: ReportKind,
    health_at: std::time::Instant,
    /// The sheet for choosing a dance is open.
    /// The joint a − / + button is holding, so letting go of the mouse stops exactly that one.
    mouse_jog: Option<u8>,
    port_choice: String,
    assign_from: String,
    assign_to: String,
    leader_port_choice: String,
    leader_id_edit: Vec<String>,
    free_rotation_edit: HashMap<u8, bool>,
    name_edits: HashMap<u8, String>,
    confirm: Option<Confirm>,
    show_help: bool,
    applied_scale: f32,
    /// Shrinks the whole window on a screen smaller than 1280 × 800 (a 1366 × 768 laptop), so the
    /// fixed layout still fits with the status line on screen. 1.0 on any larger screen.
    fit: f32,
    fit_known: bool,
    applied_light: Option<bool>,
    started_at: Instant,
    splash: bool,
    hovered_card: Option<usize>,
    fullscreen: bool,
    resize_pending: bool,
    /// The window was enlarged to fill the screen (full screen), and is to be put back.
    full_zoomed: bool,
    /// Going into full screen or out of it: which, and how many frames until its second step.
    full_step: Option<(bool, u8)>,
    /// Full screen was asked for: when, and how big the window was then (pixels).
    full_asked: Option<(std::time::Instant, Vec2)>,
    /// Started with `--fullscreen`: full screen is asked for once the window is up.
    start_full: Option<u8>,
}

/// What the window is drawn with on this computer, in a few words: which way of drawing, and
/// which graphics card or driver does it.
fn drawn_with(cc: &eframe::CreationContext<'_>) -> String {
    #[cfg(windows)]
    if let Some(state) = &cc.wgpu_render_state {
        use eframe::wgpu::{Backend, DeviceType};
        let info = state.adapter.get_info();
        let way = match info.backend {
            Backend::Dx12 => "Direct3D 12",
            Backend::Vulkan => "Vulkan",
            Backend::Gl => "OpenGL",
            _ => "its own graphics",
        };
        let soft = if info.device_type == DeviceType::Cpu {
            ", in software"
        } else {
            ""
        };
        return format!("{way} ({}{soft})", info.name.trim());
    }
    if let Some(gl) = &cc.gl {
        use eframe::glow::HasContext;
        // SAFETY: the window's own context, current on this thread while the app is made.
        let card = unsafe { gl.get_parameter_string(eframe::glow::RENDERER) };
        return format!("OpenGL ({})", card.trim());
    }
    "this computer's graphics".to_string()
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        shared: Arc<Mutex<Shared>>,
        tx: Sender<Command>,
        mock: bool,
        port: Option<String>,
        start_full: bool,
        second_choice: bool,
    ) -> Self {
        let snapshot = Arc::new(
            shared
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone_for_ui(),
        );
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, !snapshot.config.light_theme);
        // `--port X` connects to X and keeps reconnecting to X; otherwise the board is searched for.
        let _ = tx.send(Command::Connect { port });
        // What the window is drawn with; said in the log when it is not this computer's OpenGL.
        let drawn_with = drawn_with(cc);
        if second_choice {
            let _ = tx.send(Command::Note(
                format!("This computer's graphics driver gives no OpenGL 2: the window is drawn with {drawn_with} instead. Everything works the same."),
                false,
            ));
        }
        Self {
            drawn_with,
            port_choice: snapshot.config.last_port.clone(),
            leader_port_choice: snapshot
                .config
                .leader
                .as_ref()
                .map(|l| l.port.clone())
                .unwrap_or_default(),
            shared,
            tx,
            mock,
            snapshot,
            glide: Default::default(),
            frame_step: 0,
            scene: Default::default(),
            scene_big: false,
            lidar_scene: crate::scene::Scene::factory(),
            lidar_big: false,
            lidar_zone: None,
            lidar_zone_moved: false,
            tab: Tab::Setup,
            cards_room: 0.0,
            twin_asked: None,
            cards_tight: false,
            tab_shown: Some(Tab::Setup),
            tab_since: 0.0,
            selected: 0,
            sent_jog: HashMap::new(),
            sent_home: false,
            sent_fine: false,
            sent_hand: (0, 0, false),
            locked: false,
            lock_known: false,
            pin_typed: String::new(),
            frame_began: std::time::Instant::now(),
            frame_wait: 0.033,
            frame_cost: 0.0,
            pace_told: 0.0,
            picture_out: false,
            picture_wanted: false,
            wizard: None,
            wizard_at: std::time::Instant::now(),
            wizard_missing_only: false,
            show_report: false,
            report_seen: String::new(),
            joint_steps_open: false,
            show_health: false,
            health_kind: ReportKind::Check,
            health_at: std::time::Instant::now(),
            mouse_jog: None,
            assign_from: "1".into(),
            assign_to: "2".into(),
            leader_id_edit: Vec::new(),
            free_rotation_edit: HashMap::new(),
            name_edits: HashMap::new(),
            confirm: None,
            show_help: false,
            applied_scale: 0.0,
            fit: 1.0,
            fit_known: false,
            applied_light: None,
            started_at: Instant::now(),
            splash: true,
            hovered_card: None,
            fullscreen: false,
            resize_pending: false,
            full_zoomed: false,
            full_step: None,
            full_asked: None,
            start_full: start_full.then_some(30),
        }
    }

    fn send(&self, cmd: Command) {
        // Operator mode: locked, the window sends only what an operator of the cell needs.
        if self.locked
            && !matches!(
                cmd,
                Command::Estop(_)
                    | Command::GoRest
                    | Command::Spray(_)
                    | Command::SprayForecast
                    | Command::SprayByHand(_)
                    | Command::SprayHand { .. }
                    | Command::SprayPaint(_)
                    | Command::SprayHandTurn
                    | Command::SprayTurned
                    | Command::KeysAlive
                    | Command::Connect { .. }
                    | Command::AutoCalibrateNow
                    | Command::AutoCalibrateNotNow
                    | Command::Jog { direction: 0, .. }
                    | Command::Home(false)
                    | Command::SetFine(_)
                    | Command::Shutdown
            )
        {
            let _ = self.tx.send(Command::Note(
                "Locked for operators: that needs the PIN (Unlock, top right of the panel).".into(),
                false,
            ));
            return;
        }
        let _ = self.tx.send(cmd);
    }

    fn save_config(&self, config: ArmConfig) {
        self.send(Command::SetConfig(config));
    }

    /// Full screen, and back. In two steps each way, some frames apart, because a desktop
    /// takes a window's size limits only with the next picture the window hands it: asked to
    /// fill the screen in the same breath as it is let go of its fixed size, a window is still
    /// held to that size, and is shown full screen as an island in a black screen. So: first
    /// its size is let go, then (a few frames on) it is asked to fill the screen; and back,
    /// first out of full screen, then held to its size again.
    fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        if on {
            ctx.send_viewport_cmd(ViewportCommand::Resizable(true));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(320.0, 240.0)));
            ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(Vec2::new(16000.0, 16000.0)));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            self.fullscreen = false;
        }
        self.full_step = Some((on, 4));
        ctx.request_repaint();
    }

    /// The second step of `set_fullscreen`, when its frames have passed; and, a second after
    /// full screen was asked for, a line in the log saying what the desktop made of it.
    fn full_screen_steps(&mut self, ctx: &egui::Context) {
        if let Some((on, left)) = self.full_step {
            ctx.request_repaint();
            if left > 0 {
                self.full_step = Some((on, left - 1));
            } else {
                self.full_step = None;
                if on {
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
                    self.fullscreen = true;
                    self.full_asked = Some((std::time::Instant::now(), self.window_pixels(ctx)));
                } else {
                    let scale = self.applied_scale.max(0.5);
                    let logical = Vec2::new(WINDOW[0] / scale, WINDOW[1] / scale);
                    ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
                    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(logical));
                    ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(logical));
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(logical));
                    self.resize_pending = true;
                }
            }
        }
        if let Some((when, before)) = self.full_asked {
            ctx.request_repaint();
            if when.elapsed().as_secs_f32() >= 1.2 {
                self.full_asked = None;
                let now = self.window_pixels(ctx);
                let grew = now.x > before.x + 8.0 || now.y > before.y + 8.0;
                let _ = self.tx.send(Command::Note(
                    if grew {
                        format!("Full screen: {:.0} × {:.0}.", now.x, now.y)
                    } else {
                        format!("Full screen was asked for, and this desktop left the window at {:.0} × {:.0}. Say so, with this line: it is the desktop's answer, and the program can be made to ask it another way.", now.x, now.y)
                    },
                    !grew,
                ));
            }
        }
    }

    /// The size of the window's own area, in the screen's pixels.
    fn window_pixels(&self, ctx: &egui::Context) -> Vec2 {
        ctx.screen_rect().size() * ctx.pixels_per_point()
    }

    /// The window's own title bar (see `OWN_TITLE_BAR`): the name, which the window is dragged
    /// by, and the three buttons, each drawn as what it does and lit when the pointer is on it.
    fn title_bar(&mut self, ctx: &egui::Context, dark: bool) {
        let p = theme::palette(dark);
        let bar = if dark {
            Color32::from_rgb(0x0E, 0x10, 0x14)
        } else {
            Color32::from_rgb(0xE4, 0xE7, 0xEC)
        };
        egui::TopBottomPanel::top("title-bar")
            .exact_height(TITLE_H)
            .frame(egui::Frame::none().fill(bar))
            .show(ctx, |ui| {
                let whole = ui.max_rect();
                const BUTTON_W: f32 = 46.0;
                // The buttons first, from the right: close, full screen, minimise.
                #[derive(Clone, Copy, PartialEq)]
                enum Does {
                    Minimise,
                    Fill,
                    Close,
                }
                let mut pressed = None;
                for (k, does) in [Does::Close, Does::Fill, Does::Minimise]
                    .into_iter()
                    .enumerate()
                {
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(whole.right() - BUTTON_W * (k + 1) as f32, whole.top()),
                        Vec2::new(BUTTON_W, TITLE_H),
                    );
                    let response = ui
                        .interact(rect, ui.id().with(("title", k)), egui::Sense::click())
                        .on_hover_text(match does {
                            Does::Minimise => "Minimise",
                            Does::Fill if self.fullscreen => "Back to a window  (F11)",
                            Does::Fill => "Full screen  (F11)",
                            Does::Close => "Close. The servos keep holding.",
                        });
                    let hot = response.hovered();
                    let (fill, ink) = match (does, hot) {
                        (Does::Close, true) => {
                            (Color32::from_rgb(0xE8, 0x11, 0x23), Color32::WHITE)
                        }
                        (_, true) => (p.surface3, p.text),
                        (_, false) => (Color32::TRANSPARENT, p.text),
                    };
                    let painter = ui.painter();
                    painter.rect_filled(rect, Rounding::ZERO, fill);
                    let c = rect.center();
                    let stroke = egui::Stroke::new(1.6_f32, ink);
                    const R: f32 = 5.5;
                    match does {
                        Does::Minimise => {
                            painter.line_segment(
                                [egui::pos2(c.x - R, c.y + R), egui::pos2(c.x + R, c.y + R)],
                                stroke,
                            );
                        }
                        Does::Fill if self.fullscreen => {
                            // Two squares, one behind the other: back to a window.
                            let front = egui::Rect::from_min_size(
                                egui::pos2(c.x - R, c.y - R + 3.0),
                                Vec2::splat(2.0 * R - 3.0),
                            );
                            let back = front.translate(Vec2::new(3.0, -3.0));
                            painter.line_segment([back.left_top(), back.right_top()], stroke);
                            painter.line_segment([back.right_top(), back.right_bottom()], stroke);
                            painter.rect_stroke(front, Rounding::ZERO, stroke);
                        }
                        Does::Fill => {
                            painter.rect_stroke(
                                egui::Rect::from_center_size(c, Vec2::splat(2.0 * R)),
                                Rounding::ZERO,
                                stroke,
                            );
                        }
                        Does::Close => {
                            painter.line_segment(
                                [egui::pos2(c.x - R, c.y - R), egui::pos2(c.x + R, c.y + R)],
                                stroke,
                            );
                            painter.line_segment(
                                [egui::pos2(c.x - R, c.y + R), egui::pos2(c.x + R, c.y - R)],
                                stroke,
                            );
                        }
                    }
                    if response.clicked() {
                        pressed = Some(does);
                    }
                }
                // The rest of the bar: the name, and the window is dragged by it.
                let grip = egui::Rect::from_min_max(
                    whole.left_top(),
                    egui::pos2(whole.right() - 3.0 * BUTTON_W, whole.bottom()),
                );
                let response = ui.interact(
                    grip,
                    ui.id().with("title-grip"),
                    egui::Sense::click_and_drag(),
                );
                ui.painter().text(
                    egui::pos2(grip.left() + 14.0, grip.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("servoctl  ·  {}", self.snapshot.config.name),
                    egui::FontId::proportional(13.0),
                    p.text2,
                );
                if response.double_clicked() {
                    pressed = Some(Does::Fill);
                } else if response.drag_started_by(egui::PointerButton::Primary) && !self.fullscreen
                {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                match pressed {
                    Some(Does::Minimise) => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    Some(Does::Fill) => {
                        let on = !self.fullscreen;
                        self.set_fullscreen(ctx, on);
                    }
                    Some(Does::Close) => ctx.send_viewport_cmd(ViewportCommand::Close),
                    None => {}
                }
            });
    }

    // -- keyboard ------------------------------------------------------------------------

    fn handle_keys(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(Key::F11)) {
            let on = !self.fullscreen;
            self.set_fullscreen(ctx, on);
        }
        // egui hands keyboard focus to a button after Tab or an arrow key, and then Space or Enter would
        // press that button instead of stopping the arm. Only a text field may keep the keyboard.
        let typing = match ctx.memory(|m| m.focused()) {
            Some(id) if egui::TextEdit::load_state(ctx, id).is_some() => true,
            Some(id) => {
                ctx.memory_mut(|m| m.surrender_focus(id));
                false
            }
            None => false,
        };
        // The stop works whatever is open, unless the operator is typing.
        if !typing && ctx.input(|i| i.key_pressed(Key::Space)) {
            self.send(Command::Estop(true));
        }
        // A window without focus never gets the key-up: let go of everything the moment focus is lost.
        let focused = ctx.input(|i| i.focused);
        if typing
            || self.confirm.is_some()
            || self.wizard.is_some()
            || self.show_health
            || self.show_report
            || !focused
        {
            self.release_all_keys();
            return;
        }
        let servos: Vec<ServoCal> = self.snapshot.config.servos.clone();
        let n = servos.len();
        // Spraying by hand: the arrow keys take the tool over the object, P is the paint, O turns
        // the object; M takes the tool and gives it back.
        let spraying = self.snapshot.spraying.is_some();
        let by_hand = self.snapshot.spray_at.is_some_and(|at| at.by_hand);
        if spraying {
            ctx.input(|i| {
                if i.key_pressed(Key::M) {
                    self.send(Command::SprayByHand(!by_hand));
                }
                if by_hand {
                    if i.key_pressed(Key::P) {
                        self.send(Command::SprayPaint(None));
                    }
                    if i.key_pressed(Key::O) {
                        self.send(Command::SprayHandTurn);
                    }
                }
            });
        }
        let held = if by_hand {
            ctx.input(|i| {
                (
                    i.key_down(Key::ArrowRight) as i8 - i.key_down(Key::ArrowLeft) as i8,
                    i.key_down(Key::ArrowUp) as i8 - i.key_down(Key::ArrowDown) as i8,
                    i.modifiers.shift,
                )
            })
        } else {
            (0, 0, false)
        };
        if held != self.sent_hand {
            self.sent_hand = held;
            if spraying {
                self.send(Command::SprayHand {
                    right: held.0,
                    up: held.1,
                    slow: held.2,
                });
            }
        }
        ctx.input(|i| {
            if i.key_pressed(Key::Num1) {
                self.send(Command::SetSpeed(0));
            }
            if i.key_pressed(Key::Num2) {
                self.send(Command::SetSpeed(1));
            }
            if i.key_pressed(Key::Num3) {
                self.send(Command::SetSpeed(2));
            }
            if i.key_pressed(Key::Tab) && n > 0 {
                self.selected = if i.modifiers.shift {
                    (self.selected + n - 1) % n
                } else {
                    (self.selected + 1) % n
                };
            }
            if i.key_pressed(Key::Enter) && self.snapshot.estop {
                self.send(Command::Estop(false));
            }
            if i.key_pressed(Key::L) {
                let next = if self.snapshot.mode == Some(Mode::Teleop) {
                    Mode::Keyboard
                } else {
                    Mode::Teleop
                };
                self.send(Command::SetMode(next));
            }
            if i.key_pressed(Key::F1) {
                self.show_help = !self.show_help;
            }
            if i.key_pressed(Key::Escape) {
                self.show_help = false;
            }
            if i.key_pressed(Key::End) {
                self.send(Command::GoRest);
            }
            for (index, cal) in servos.iter().enumerate() {
                let mut direction: i8 = 0;
                if let Some((plus, minus, _, _)) = JOINT_KEYS.get(index) {
                    if i.key_down(*plus) {
                        direction += 1;
                    }
                    if i.key_down(*minus) {
                        direction -= 1;
                    }
                }
                if index == self.selected && !by_hand {
                    if i.key_down(Key::ArrowUp) {
                        direction += 1;
                    }
                    if i.key_down(Key::ArrowDown) {
                        direction -= 1;
                    }
                }
                let direction = direction.signum();
                if self.sent_jog.get(&cal.id).copied().unwrap_or(0) != direction {
                    self.sent_jog.insert(cal.id, direction);
                    self.send(Command::Jog {
                        id: cal.id,
                        direction,
                    });
                }
            }
            if i.modifiers.shift != self.sent_fine {
                self.sent_fine = i.modifiers.shift;
                self.send(Command::SetFine(self.sent_fine));
            }
            let home = i.key_down(Key::Num0) || i.key_down(Key::Home);
            if home != self.sent_home {
                self.sent_home = home;
                self.send(Command::Home(home));
            }
        });
        // While anything is held, the control thread hears from us every frame; if it stops hearing
        // (a frozen window), it lets go by itself.
        if self.sent_home || self.sent_jog.values().any(|d| *d != 0) {
            self.send(Command::KeysAlive);
        }
    }

    fn release_all_keys(&mut self) {
        for (id, dir) in self.sent_jog.iter_mut() {
            if *dir != 0 {
                *dir = 0;
                let _ = self.tx.send(Command::Jog {
                    id: *id,
                    direction: 0,
                });
            }
        }
        if self.sent_home {
            self.sent_home = false;
            let _ = self.tx.send(Command::Home(false));
        }
        if (self.sent_hand.0, self.sent_hand.1) != (0, 0) {
            self.sent_hand = (0, 0, false);
            let _ = self.tx.send(Command::SprayHand {
                right: 0,
                up: 0,
                slow: false,
            });
        }
    }

    /// How much of the object in front of the arm is painted, face by face; and the tool in a
    /// person's hands for what is not.
    /// What the arm's twin makes of the object as it is set: how long one takes, how many an
    /// hour, whether all of it gets painted, and each face's strokes; and, once the arm has
    /// made one, what it really took against that.
    fn forecast_group(&mut self, ui: &mut Ui, s: &Shared) {
        let p = pal(ui);
        let stamp = crate::controller::forecast_stamp(&s.config);
        let ready = s.connected
            && s.config.servos.len() >= 4
            && s.config.servos.iter().take(4).all(|c| c.calibrated);
        let told = s.forecast.clone().filter(|f| f.stamp == stamp);
        // Asked whenever what it hangs on has changed (and again if no answer has come).
        if ready && told.is_none() {
            let due = self.twin_asked.is_none_or(|(of, when)| {
                of != stamp || when.elapsed() > std::time::Duration::from_secs(8)
            });
            if due {
                self.twin_asked = Some((stamp, std::time::Instant::now()));
                self.send(Command::SprayForecast);
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
        theme::group(ui, "Forecast", |ui| {
            let Some(f) = told else {
                ui.label(caption_text(
                    ui,
                    if ready {
                        "The arm's twin is painting the object…"
                    } else {
                        "With the arm connected and calibrated, its twin paints the object first: a model of this arm, a hundred times as fast as the clock. It says here how long an object will take and whether all of it gets painted, before a stroke is made."
                    },
                ));
                return;
            };
            if let Some(why) = &f.failed {
                ui.horizontal_wrapped(|ui| {
                    theme::pill(ui, "Cannot be painted as set", p.orange);
                });
                ui.add(egui::Label::new(caption_text(ui, why)).wrap());
                return;
            }
            // One figure leads: how long an object takes. Two more stand beside it.
            let room = ui.available_width() - 16.0;
            let all = f.all >= crate::controller::ALL_OVER;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                theme::stat(
                    ui,
                    room * 0.40,
                    48.0,
                    &format!("{:.0}", f.seconds),
                    "s",
                    "an object",
                );
                theme::stat(
                    ui,
                    room * 0.30,
                    26.0,
                    &format!("{:.0}", 3600.0 / f.seconds.max(1.0)),
                    "",
                    "objects an hour",
                );
                theme::stat(
                    ui,
                    room * 0.30,
                    26.0,
                    &format!(
                        "{}",
                        if all {
                            100
                        } else {
                            (f.all * 100.0).floor() as i32
                        }
                    ),
                    "%",
                    "of it painted",
                );
            });
            if !all {
                ui.horizontal_wrapped(|ui| {
                    theme::pill(ui, "Not all of it", p.orange);
                    ui.label(
                        RichText::new(
                            "Some of the object is left bare as it is set: more strokes cover it.",
                        )
                        .color(p.text2),
                    );
                });
            }
            ui.add_space(10.0);
            // Each face's strokes, a bar as long as they take (the longest the whole width).
            let longest = f.faces.iter().copied().fold(0.1f32, f32::max);
            for (k, name) in ["Front", "Left side", "Back", "Right side"]
                .iter()
                .enumerate()
            {
                theme::form_row(ui, name, |ui| {
                    let row = Vec2::new(ui.available_width(), theme::SMALL_H);
                    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                        let (cell, _) = ui.allocate_exact_size(
                            Vec2::new(48.0, theme::SMALL_H),
                            egui::Sense::hover(),
                        );
                        ui.painter().text(
                            cell.right_center(),
                            egui::Align2::RIGHT_CENTER,
                            format!("{:.1} s", f.faces[k]),
                            egui::FontId::new(14.0, theme::medium()),
                            p.text,
                        );
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 6.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                rect,
                                Rounding::same(3.0),
                                theme::track_of(ui, p.accent),
                            );
                            let fill = egui::Rect::from_min_size(
                                rect.min,
                                Vec2::new(
                                    rect.width() * (f.faces[k] / longest).clamp(0.0, 1.0),
                                    6.0,
                                ),
                            );
                            ui.painter()
                                .rect_filled(fill, Rounding::same(3.0), p.accent);
                        });
                    });
                });
            }
            ui.add_space(4.0);
            // And the arm against it, once it has made one.
            let made = s.production.last_s;
            if s.production.objects > 0 && made > 1.0 {
                let over = made / f.seconds.max(1.0) - 1.0;
                ui.horizontal_wrapped(|ui| {
                    let (word, color) = if over > 0.25 {
                        ("Behind its twin", p.orange)
                    } else if over < -0.25 {
                        ("Ahead of its twin", p.accent)
                    } else {
                        ("As forecast", p.green)
                    };
                    theme::pill(ui, word, color).on_hover_text("What the arm took for its last object, against what its twin takes. An arm that falls well behind its twin has something holding it back that the twin has not: its supply (Setup → Connection) or a joint (Measured, below).");
                    ui.label(
                        RichText::new(format!(
                            "The last object took {made:.0} s ({}{:.0}%).",
                            if over >= 0.0 { "+" } else { "−" },
                            over.abs() * 100.0
                        ))
                        .color(p.text2),
                    );
                });
                ui.add_space(4.0);
            }
            ui.add(
                egui::Label::new(caption_text(
                    ui,
                    if f.measured {
                        format!(
                            "By the arm's twin: this object painted on a model of this arm, its supply resting at {:.1} V and sinking to {:.1}, the tool {:.0} mm from its mark on the average. Before a stroke is made.",
                            f.volts, f.volts_low, f.off_mm
                        )
                    } else {
                        format!(
                            "By the arm's twin: this object painted on a model of the simulated arm, the tool {:.0} mm from its mark on the average. Before a stroke is made.",
                            f.off_mm
                        )
                    },
                ))
                .wrap(),
            );
        });
    }

    fn painted_group(&mut self, ui: &mut Ui, s: &Shared) {
        let p = pal(ui);
        let by_hand = s.spray_at.is_some_and(|at| at.by_hand);
        let paint_on = s.spray_at.is_some_and(|at| at.paint);
        theme::group(ui, "Painted", |ui| {
            let Some(painted) = s.spray_painted else {
                ui.label(caption_text(
                    ui,
                    "While it sprays: how much of each face of the object is painted. If something is left bare, By hand lets you take the tool over it with the arrow keys and open the paint yourself.",
                ));
                return;
            };
            let all = painted.all >= crate::controller::ALL_OVER;
            let percent = |share: f32| {
                if share >= crate::controller::ALL_OVER {
                    100
                } else {
                    ((share * 100.0).floor() as i32).min(99)
                }
            };
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}%", percent(painted.all)))
                        .size(26.0)
                        .family(theme::semibold())
                        .color(p.text),
                );
                ui.add_space(6.0);
                ui.label(secondary(
                    ui,
                    if all {
                        "of this object is painted: all of it.".to_string()
                    } else if painted.by_hand > 0.0005 {
                        format!(
                            "of this object is painted ({:.0}% of it by hand).",
                            (painted.by_hand * 100.0).max(1.0)
                        )
                    } else {
                        "of this object is painted.".to_string()
                    },
                ));
            });
            {
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 8.0),
                    egui::Sense::hover(),
                );
                ui.painter()
                    .rect_filled(rect, Rounding::same(4.0), theme::track_of(ui, p.accent));
                let fill = egui::Rect::from_min_size(
                    rect.min,
                    Vec2::new(rect.width() * painted.all.clamp(0.0, 1.0), rect.height()),
                );
                ui.painter().rect_filled(
                    fill,
                    Rounding::same(4.0),
                    if all { p.green } else { p.accent },
                );
            }
            ui.add_space(8.0);
            let towards = s.spray_at.and_then(|at| at.place);
            for (k, name) in ["Front", "Left side", "Back", "Right side"]
                .iter()
                .enumerate()
            {
                let share = painted.faces[k];
                let done = share >= crate::controller::ALL_OVER;
                theme::form_row(ui, name, |ui| {
                    let row = Vec2::new(ui.available_width(), theme::CONTROL_H);
                    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                        // (Their last figures one under the other, as figures are read.)
                        let (cell, _) = ui.allocate_exact_size(
                            Vec2::new(44.0, theme::SMALL_H),
                            egui::Sense::hover(),
                        );
                        ui.painter().text(
                            cell.right_center(),
                            egui::Align2::RIGHT_CENTER,
                            format!("{}%", percent(share)),
                            egui::FontId::new(14.0, theme::medium()),
                            // (In the ink of text: the bar says the state.)
                            if done || towards == Some(k) {
                                p.text
                            } else {
                                p.text2
                            },
                        );
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            // (Its own bar: every face has its own length.)
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 6.0),
                                egui::Sense::hover(),
                            );
                            let state = if done {
                                p.green
                            } else if towards == Some(k) {
                                p.accent
                            } else {
                                p.orange
                            };
                            ui.painter().rect_filled(
                                rect,
                                Rounding::same(3.0),
                                if share > 0.002 {
                                    theme::track_of(ui, state)
                                } else {
                                    p.surface3
                                },
                            );
                            if share > 0.002 {
                                let fill = egui::Rect::from_min_size(
                                    rect.min,
                                    Vec2::new(rect.width() * share.clamp(0.0, 1.0), rect.height()),
                                );
                                ui.painter().rect_filled(
                                    fill,
                                    Rounding::same(3.0),
                                    if done {
                                        p.green
                                    } else if towards == Some(k) {
                                        p.accent
                                    } else {
                                        p.orange
                                    },
                                );
                            }
                        });
                    });
                });
            }
            if painted.all > 0.05 {
                ui.label(caption_text(
                    ui,
                    format!(
                        "Film: {:.0}% of what is painted has under half the average coat, {:.0}% has over twice. (The spray stays open through the turns at the ends of the strokes, where the tool goes slowest: that is where a coat is heaviest.)",
                        (painted.thin * 100.0).round(),
                        (painted.heavy * 100.0).round()
                    ),
                ));
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if by_hand {
                    if Self::accent_button(ui, "Back to the program  (M)", true)
                        .on_hover_text("The paint is shut, the object is turned back to where the program had it, and the program takes up at the stroke it was on.")
                        .clicked()
                    {
                        self.send(Command::SprayByHand(false));
                    }
                    if theme::button(ui, if paint_on { "Shut the paint  (P)" } else { "Open the paint  (P)" })
                        .on_hover_text("The gripper is the paint: open, it sprays where the tool is; shut, it does not.")
                        .clicked()
                    {
                        self.send(Command::SprayPaint(None));
                    }
                    if theme::button(ui, "Turn the object  (O)")
                        .on_hover_text("The arm stands clear, the object goes a quarter of the way round, and the arm comes back to the face that is towards it now.")
                        .clicked()
                    {
                        self.send(Command::SprayHandTurn);
                    }
                    if paint_on {
                        theme::pill(ui, "Paint on", p.orange);
                    }
                } else if theme::button(ui, "By hand  (M)")
                    .on_hover_text("The program waits and you take the tool: the arrow keys move it over the face that is towards the arm, P opens and shuts the paint, O turns the object. What is still bare is tinted blue in the picture.")
                    .clicked()
                {
                    self.send(Command::SprayByHand(true));
                }
            });
            ui.label(caption_text(
                ui,
                if by_hand {
                    "Arrow keys: move the tool over the face (hold Shift to go slowly). What is still bare is tinted blue in the picture. Space stops everything, as always."
                } else {
                    "Green is painted all over. A face left under 100% has a bare patch: By hand is for that."
                },
            ));
        });
        ui.add_space(10.0);
    }

    // -- toolbar ----------------------------------------------------------------------------

    fn toolbar(&mut self, ui: &mut Ui) {
        let s = self.snapshot.clone();
        let p = pal(ui);
        let ctx = ui.ctx().clone();
        // Row one: who and where on the left; the three actions that matter most on the right.
        // The right is laid out first, so the left can never run under it.
        ui.horizontal(|ui| {
            ui.set_height(40.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if s.estop {
                    let b = egui::Button::new(RichText::new("Resume   Enter").color(Color32::BLACK).size(15.0).family(theme::semibold()))
                        .fill(p.yellow)
                        .rounding(Rounding::same(theme::RADIUS))
                        .min_size(Vec2::new(160.0, 38.0));
                    if ui.add(b).on_hover_text("Allow motion again. Nothing moves until you ask it to.").clicked() {
                        self.send(Command::Estop(false));
                    }
                } else if theme::stop_button(ui, "STOP   Space")
                    .on_hover_text("Hold every servo exactly where it is, right now. The arm does not go limp; a spray goes on hold and Enter carries it on.\n\nThis is a software stop, not an emergency stop: it relies on this computer and the USB link. Keep a switch in the servos' power line within reach.")
                    .clicked()
                {
                    self.send(Command::Estop(true));
                }
                ui.add_space(4.0);
                let has_rest = s.config.servos.iter().any(|c| c.rest_counts.is_some());
                // Always there and always live: it can be clicked again at any time, mid-move included.
                let b = egui::Button::new(
                    RichText::new("Rest").color(Color32::WHITE).size(15.0).family(theme::semibold()),
                )
                .fill(p.accent)
                .rounding(Rounding::same(theme::RADIUS))
                .min_size(Vec2::new(88.0, 38.0));
                if ui
                    .add_enabled(s.connected && !s.estop, b)
                    .on_hover_text(if has_rest {
                        "One click: the whole arm goes to its saved rest pose, every joint together, and holds there. The keys keep working meanwhile.  Key: End"
                    } else {
                        "One click: the whole arm goes back to where it rests, and holds. To make another pose its rest, pose it and use Setup → Rest pose → Use this pose.  Key: End"
                    })
                    .on_disabled_hover_text("Connect the arm, and clear any stop, first.")
                    .clicked()
                {
                    self.send(Command::GoRest);
                }
                ui.add_space(4.0);
                if theme::ghost(ui, "Help").on_hover_text("Keys and what the words mean  ·  F1").clicked() {
                    self.show_help = !self.show_help;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let (mark, _) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), egui::Sense::hover());
                    theme::paint_mark(ui.painter(), mark.center(), 30.0, -40.0, p.dark);
                    ui.add_space(2.0);
                    ui.label(RichText::new("servoctl").text_style(theme::title()));
                    ui.add_space(16.0);
                    if s.connected {
                        theme::pill(ui, &format!("Connected · {}", s.port), p.green).on_hover_text("The port the servo board was found on.");
                        if self.mock {
                            theme::pill(ui, "Simulated", p.accent).on_hover_text("No hardware: the six servos are pretend.");
                        }
                        if let Some(l) = &s.lidar {
                            let (word, colour) = lidar_word(&l.verdict, &p);
                            if theme::pill(ui, &format!("LiDAR · {word}"), colour)
                                .on_hover_text("The simulated LiDAR at the arm's base (LiDAR tab).")
                                .clicked()
                            {
                                self.tab = Tab::Lidar;
                            }
                        }
                        if theme::ghost(ui, "Disconnect").on_hover_text("Close the port. Every servo is let go first.").clicked() {
                            self.send(Command::Disconnect);
                        }
                    } else if !s.connecting.is_empty() {
                        ui.spinner();
                        ui.add(egui::Label::new(secondary(ui, &s.connecting)).truncate());
                    } else if s.watching {
                        ui.spinner();
                        ui.label(secondary(ui, "Waiting for the board…"));
                    } else {
                        theme::pill(ui, "Not connected", p.orange);
                    }
                });
            });
        });
        ui.add_space(8.0);
        // Row two: how it is driven on the left, the two programmes in the middle, and the
        // window's own settings, folded into one menu, on the right.
        ui.horizontal(|ui| {
            ui.set_height(theme::CONTROL_H);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut config = s.config.clone();
                // A button with a chevron that opens the window's own settings underneath it.
                let popup = ui.make_persistent_id("view_menu");
                let open = ui.memory(|m| m.is_popup_open(popup));
                let (rect, view) = ui.allocate_exact_size(Vec2::new(76.0, theme::SMALL_H), egui::Sense::click());
                ui.painter().rect_filled(
                    rect,
                    Rounding::same(theme::RADIUS),
                    if open || view.hovered() { p.surface2 } else { Color32::TRANSPARENT },
                );
                ui.painter().text(
                    rect.left_center() + Vec2::new(12.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    "View",
                    egui::FontId::new(14.0, theme::medium()),
                    p.text2,
                );
                let c = egui::pos2(rect.right() - 16.0, rect.center().y);
                let chevron = egui::Stroke::new(1.5_f32, p.text2);
                ui.painter().line_segment([c + Vec2::new(-4.0, -2.0), c + Vec2::new(0.0, 2.0)], chevron);
                ui.painter().line_segment([c + Vec2::new(0.0, 2.0), c + Vec2::new(4.0, -2.0)], chevron);
                let view = view
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Text size, dark or light, full screen. Remembered.");
                if view.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(popup));
                }
                egui::popup::popup_above_or_below_widget(ui, popup, &view, egui::AboveOrBelow::Below, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                    ui.set_min_width(250.0);
                    ui.spacing_mut().item_spacing.y = 10.0;
                    ui.label(caption_text(ui, "Text size"));
                    let idx = SCALE_STEPS.iter().position(|v| (v - config.ui_scale).abs() < 0.01).unwrap_or(1);
                    if let Some(i) = theme::segmented(ui, "text_size", idx, &["Smaller", "Normal", "Larger"], &["", "", ""]) {
                        config.ui_scale = SCALE_STEPS[i];
                        self.save_config(config.clone());
                    }
                    ui.label(caption_text(ui, "Appearance"));
                    if let Some(i) = theme::segmented(ui, "theme", if config.light_theme { 1 } else { 0 }, &["Dark", "Light"], &["", ""]) {
                        config.light_theme = i == 1;
                        self.save_config(config.clone());
                    }
                    ui.separator();
                    if ui
                        .button(if self.fullscreen { "Leave full screen   F11" } else { "Full screen   F11" })
                        .clicked()
                    {
                        let on = !self.fullscreen;
                        self.set_fullscreen(&ctx, on);
                        ui.memory_mut(|m| m.close_popup());
                    }
                });
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let mode = s.mode.unwrap_or(Mode::Keyboard);
                    ui.label(secondary(ui, "Drive"));
                    if let Some(i) = theme::segmented(
                        ui,
                        "drive",
                        if mode == Mode::Teleop { 1 } else { 0 },
                        &["Keyboard", "Leader arm"],
                        &["Move the joints with the keys or the cards' buttons.", "A second arm, moved by hand, drives this one.  Key: L"],
                    ) {
                        self.send(Command::SetMode(if i == 1 { Mode::Teleop } else { Mode::Keyboard }));
                    }
                    ui.add_space(12.0);
                    ui.label(secondary(ui, "Speed"));
                    if let Some(i) = theme::segmented(
                        ui,
                        "speed",
                        s.speed_index,
                        &["Slow", "Medium", "Fast"],
                        &[
                            "30° per second  ·  key 1  ·  hold Shift for a quarter of it",
                            "120° per second  ·  key 2  ·  hold Shift for a quarter of it",
                            "240° per second  ·  key 3  ·  hold Shift for a quarter of it",
                        ],
                    ) {
                        self.send(Command::SetSpeed(i));
                    }
                    ui.add_space(12.0);
                    let (rule, _) = ui.allocate_exact_size(Vec2::new(1.0, 24.0), egui::Sense::hover());
                    ui.painter().rect_filled(rule, 0.0, p.separator);
                    ui.add_space(12.0);
                    // The two programmes: each a latch that stays where it is put and says so.
                    let dancing = s.dancing.is_some();
                    let spraying = s.spraying.is_some();
                    // Still to be switched off while the board is away and the dance is waiting for it.
                    let dance_ready = (s.connected || dancing) && !s.estop;
                    if Self::mode_latch(ui, ModeIcon::Dance, dancing, dance_ready)
                        .on_hover_text(if dancing {
                            "Dance is ON, and it stays on: nothing but this switch (or Rest, or the stop) turns it off. A motor that fails is put right and joins in again. Click to switch it OFF: the arm stops dancing and goes straight back to its rest pose."
                        } else {
                            "Dance is OFF. Click to switch it ON: the arm dances the dance chosen beside it, facing the way it stands, and keeps going until you click here again. Space stops it dead."
                        })
                        .on_disabled_hover_text("Connect the arm, and clear any stop, first.")
                        .clicked()
                    {
                        if dancing {
                            self.send(Command::Dance(false));
                        } else {
                            self.send(Command::KeysAlive);
                            self.send(Command::Dance(true));
                        }
                    }
                    // Which dance the switch plays. Changed while it is dancing, the new one takes over.
                    let genres = &crate::dance::GENRES;
                    let chosen = s.config.dance_genre.min(genres.len() - 1);
                    let mut pick = chosen;
                    // While it dances the box also says which move is playing.
                    let playing = s.dancing.clone().filter(|d| !d.is_empty());
                    let shown = match &playing {
                        Some(text) => RichText::new(text),
                        None => RichText::new(genres[chosen].name),
                    };
                    egui::ComboBox::from_id_salt("dance_genre")
                        .selected_text(shown)
                        .width(if playing.is_some() { 190.0 } else { 112.0 })
                        .truncate()
                        // Tall enough for all of them at once: nobody should have to scroll to find one.
                        .height(360.0)
                        .show_ui(ui, |ui| {
                            for (i, genre) in genres.iter().enumerate() {
                                ui.selectable_value(&mut pick, i, genre.name)
                                    .on_hover_text(genre.blurb);
                            }
                        })
                        .response
                        .on_hover_text("Which dance the Dance switch plays. Change it while the arm is dancing and the new one takes over.");
                    if pick != chosen {
                        self.send(Command::SetGenre(pick));
                    }
                    ui.add_space(12.0);
                    let ready = s.connected && !s.estop;
                    if Self::mode_latch(ui, ModeIcon::Spray, spraying, ready)
                        .on_hover_text(if spraying {
                            "Spray is ON: from rest the arm paints what is in front of it, curves round its left side, then its right, and goes back to rest; then again. Click to switch it OFF: it stops and goes straight back to its rest pose."
                        } else {
                            "Spray is OFF. Click to switch it ON: the arm goes to rest, then paints the object in front of it: its front, then each other face as the object is turned a quarter of the way round, and goes back to rest while the conveyor brings the next object. Object after object, each the same, until you click here again. The Spray tab has the settings."
                        })
                        .on_disabled_hover_text("Connect the arm, and clear any stop, first.")
                        .clicked()
                    {
                        if spraying {
                            self.send(Command::Spray(false));
                        } else {
                            self.tab = Tab::Spray;
                            self.send(Command::KeysAlive);
                            self.send(Command::Spray(true));
                        }
                    }
                });
            });
        });
    }

    fn stop_banner(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(
                p.yellow.r(),
                p.yellow.g(),
                p.yellow.b(),
                if p.dark { 40 } else { 70 },
            ))
            .inner_margin(egui::Margin::symmetric(16.0, 10.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let lidar = self
                        .snapshot
                        .lidar
                        .as_ref()
                        .filter(|l| l.holding)
                        .map(|l| l.verdict.clone());
                    ui.label(
                        RichText::new(if lidar.is_some() {
                            "Held by the LiDAR."
                        } else {
                            "Stopped."
                        })
                        .family(theme::semibold())
                        .size(15.0)
                        .color(p.text),
                    );
                    let said = match lidar {
                        Some(crate::lidar::Verdict::Stopped(crate::lidar::Why::Silent)) => {
                            "The LiDAR has stopped sending scans. The arm goes on by itself a second after it sees again."
                        }
                        Some(_) => {
                            "Something is inside the arm's danger zone. Every servo is holding; the arm goes on by itself a second after the zone is clear (LiDAR tab)."
                        }
                        None if self.snapshot.spraying.is_some() => {
                            "Every servo is holding and the spray is on hold. Press Enter or click Resume and it carries on from here; its switch ends it."
                        }
                        None => "Every servo is holding. Press Enter or click Resume to continue.",
                    };
                    ui.add(egui::Label::new(RichText::new(said).color(p.text)).wrap());
                });
            });
    }

    /// New motors were found: the arm is about to measure them by itself. Shown on every tab,
    /// with the two things a person may want to say about it.
    fn new_motor_banner(&mut self, ui: &mut Ui, auto: &crate::plug::AutoCalibration) {
        let p = pal(ui);
        egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(
                p.accent.r(),
                p.accent.g(),
                p.accent.b(),
                if p.dark { 46 } else { 34 },
            ))
            .inner_margin(egui::Margin::symmetric(16.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let row = Vec2::new(ui.available_width(), theme::CONTROL_H);
                    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                        if theme::button(ui, "Not now")
                            .on_hover_text("Leave these motors as they are. Calibrate, on the cards, measures them whenever you are ready.")
                            .clicked()
                        {
                            self.send(Command::AutoCalibrateNotNow);
                        }
                        if Self::accent_button(ui, "Do it now", auto.held.is_none())
                            .on_hover_text("Do not wait for the countdown.")
                            .clicked()
                        {
                            self.send(Command::AutoCalibrateNow);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.label(
                                RichText::new(if auto.names.len() == 1 {
                                    "New motor."
                                } else {
                                    "New motors."
                                })
                                .family(theme::semibold())
                                .size(15.0)
                                .color(p.text),
                            );
                            let which = auto.names.join(", ");
                            let text = match &auto.held {
                                Some(why) => format!(
                                    "{which}: the arm will measure {} by itself ({why}).",
                                    if auto.names.len() == 1 { "it" } else { "them" }
                                ),
                                None => format!(
                                    "{which}: the arm measures {} by itself in {:.0} s. Keep clear of the arm.",
                                    if auto.names.len() == 1 { "it" } else { "them" },
                                    auto.seconds.ceil()
                                ),
                            };
                            ui.add(egui::Label::new(RichText::new(text).color(p.text)).truncate());
                        });
                    });
                });
            });
    }

    fn port_picker(&mut self, ui: &mut Ui, s: &Shared) {
        egui::ComboBox::from_id_salt("port")
            .width(300.0)
            .selected_text(if self.port_choice.is_empty() {
                "Find the board automatically".to_string()
            } else {
                self.port_choice.clone()
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.port_choice,
                    String::new(),
                    "Find the board automatically",
                );
                for p in &s.ports {
                    ui.selectable_value(
                        &mut self.port_choice,
                        p.name.clone(),
                        format!(
                            "{}  ·  {}{}",
                            p.name,
                            p.description,
                            if p.looks_like_adapter {
                                "  (servo board?)"
                            } else {
                                ""
                            }
                        ),
                    );
                }
            });
        if theme::primary(ui, "Connect")
            .on_hover_text("Open the servo board and find every servo on it.")
            .clicked()
        {
            let port = if self.port_choice.is_empty() {
                None
            } else {
                Some(self.port_choice.clone())
            };
            self.send(Command::Connect { port });
        }
    }

    // -- cards ----------------------------------------------------------------------------

    fn cards(&mut self, ui: &mut Ui) {
        let s = self.snapshot.clone();
        if !s.connected || s.config.servos.is_empty() {
            self.getting_started(ui, &s);
            return;
        }
        let p = pal(ui);
        let width = ui.available_width();
        // Cards are always the same size; the room decides how many sit side by side.
        let columns = (((width + GUTTER) / (CARD_W + GUTTER)).floor().max(1.0) as usize).min(4);
        let card_w = ((width - (columns as f32 - 1.0) * GUTTER) / columns as f32)
            .clamp(CARD_W.min(width), CARD_W_MOST);
        let mode = s.mode.unwrap_or(Mode::Keyboard);
        let n = s.config.servos.len();
        if mode == Mode::Teleop {
            theme::inset(ui).show(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::pill(ui, "Leader arm", p.accent);
                    ui.label("The leader is driving. Press L, or choose Keyboard, to take over.");
                });
            });
            ui.add_space(GUTTER);
        }
        let used = columns.min(n) as f32 * card_w + (columns.min(n) as f32 - 1.0) * GUTTER;
        let lead = ((width - used) / 2.0).max(0.0);
        if mode == Mode::Keyboard {
            // (A row with nothing to say takes no room.)
            ui.scope(|ui| {
                ui.spacing_mut().interact_size.y = 0.0;
                ui.horizontal(|ui| {
                    ui.add_space(lead);
                    ui.vertical(|ui| {
                        ui.set_width(used.max(card_w));
                        self.attention(ui, &s);
                    });
                });
            });
        }
        // (Tighter, where the page is too short for them as they are.)
        let rows = n.div_ceil(columns.max(1)) as f32;
        let gap = GUTTER - 2.0;
        let spacing = ui.spacing().item_spacing.y;
        // (`cards_room` is the page from edge to edge: its margins, 16 above and below, and
        // the row for what needs attention, which is there even when it is empty, come off.)
        let tight = self.cards_room > 0.0
            && rows * CARD_H + (rows - 1.0) * (gap + spacing) + spacing + 32.0 > self.cards_room;
        self.cards_tight = tight;
        let (card_h, pad, gap) = if tight {
            (CARD_H - 2.0 * CARD_TIGHT, CARD_PAD - CARD_TIGHT, 2.0)
        } else {
            (CARD_H, CARD_PAD, gap)
        };
        let mut hovered_now = None;
        let mut index = 0;
        while index < n {
            ui.horizontal_top(|ui| {
                ui.add_space(lead);
                for col in 0..columns {
                    if index >= n {
                        break;
                    }
                    if col > 0 {
                        ui.add_space(GUTTER);
                    }
                    let cal = s.config.servos[index].clone();
                    let view = s.view(cal.id).cloned().unwrap_or_default();
                    let selected = index == self.selected;
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(card_w, card_h), egui::Sense::click());
                    if response.clicked() {
                        self.selected = index;
                    }
                    if response.hovered() {
                        hovered_now = Some(index);
                    }
                    let hovered = self.hovered_card == Some(index);
                    let frame =
                        theme::card(ui, selected, hovered).inner_margin(egui::Margin::same(pad));
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(rect)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    child.set_clip_rect(rect.expand(28.0).intersect(ui.clip_rect()));
                    frame.show(&mut child, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.set_width(card_w - 2.0 * pad);
                        ui.set_height(card_h - 2.0 * pad);
                        self.card(ui, index, &cal, &view, s.estop, mode);
                    });
                    index += 1;
                }
            });
            if index < n {
                ui.add_space(gap);
            }
        }
        self.hovered_card = hovered_now;
    }

    fn card(
        &mut self,
        ui: &mut Ui,
        index: usize,
        cal: &ServoCal,
        view: &ServoView,
        estop: bool,
        mode: Mode,
    ) {
        let p = pal(ui);
        let width = ui.available_width();
        // Rows here are only as tall as what is in them (a card is not a form).
        ui.spacing_mut().interact_size.y = 18.0;
        // Header: name (truncated if long), the keys that move it.
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(cal.name.clone())
                        .text_style(theme::strong())
                        .size(16.0),
                )
                .truncate()
                .selectable(false),
            )
            .on_hover_text(format!("{}  ·  servo ID {}", cal.name, cal.id));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some((_, _, plus, minus)) = JOINT_KEYS.get(index) {
                    theme::key_chip(ui, &format!("{plus} / {minus}")).on_hover_text(format!(
                        "Hold {plus} to move this joint +, {minus} to move it −.{}",
                        if index == self.selected {
                            " The arrow keys move it too, while its card is selected."
                        } else {
                            ""
                        }
                    ));
                }
            });
        });
        // The readout and the bar are the servo's own replies, shown at the same moment as the
        // picture of the arm: a hair behind the last reply, between two real ones (see `glide`).
        // Nothing is guessed, and the joint moves on its card as evenly as it moves on the arm.
        let shown = self
            .glide
            .at(cal.id, Instant::now())
            .map(|counts| counts.round() as i32)
            .unwrap_or(view.position);
        let angle = cal.degrees_of(shown);
        let (state, color, explain) = if !view.online {
            (
                "Not answering",
                p.red,
                "No reply from this servo. Check its cable and power.",
            )
        } else if view.error != 0 {
            ("Fault", p.red, describe_error(view.error).leak() as &str)
        } else if estop {
            ("Stopped", p.orange, "Held in place until you resume.")
        } else if view.active {
            ("Moving", p.accent, "Being driven right now.")
        } else if view.torque {
            ("Holding", p.green, "Powered and keeping its position.")
        } else {
            (
                "Free",
                p.text2,
                "Unpowered: moves by hand, will not hold a load.",
            )
        };
        ui.horizontal(|ui| {
            // The number is what is read; the sign after it only says what it is.
            let hero = theme::hero().resolve(ui.style());
            let mut reading = egui::text::LayoutJob::default();
            reading.append(
                &format!("{angle:>6.1}"),
                0.0,
                egui::TextFormat {
                    font_id: hero.clone(),
                    color: p.text,
                    ..Default::default()
                },
            );
            reading.append(
                "°",
                0.0,
                egui::TextFormat {
                    font_id: hero,
                    color: p.text3,
                    ..Default::default()
                },
            );
            ui.add_sized(
                [124.0, 34.0],
                egui::Label::new(reading).wrap_mode(egui::TextWrapMode::Extend),
            )
            .on_hover_text("Angle from 0°: where the joint rests until it is calibrated, the dead centre of its travel afterwards.");
            ui.vertical(|ui| {
                ui.add_space(2.0);
                theme::pill(ui, state, color).on_hover_text(explain);
                if view.online {
                    let hot = view.temperature >= 60;
                    let load = load_percent(view.load_shown.round() as i32);
                    let load_color = if load >= 80 {
                        p.red
                    } else if load >= 60 {
                        p.orange
                    } else {
                        p.text3
                    };
                    // One label, two colours: a row would take a control's height and push the card's buttons off.
                    let font = theme::caption().resolve(ui.style());
                    let mut job = egui::text::LayoutJob::default();
                    job.append(
                        &format!("{:.1} V · {} °C · ", view.voltage, view.temperature),
                        0.0,
                        egui::TextFormat {
                            font_id: font.clone(),
                            color: if hot { p.orange } else { p.text3 },
                            ..Default::default()
                        },
                    );
                    job.append(
                        &format!("{load}%"),
                        0.0,
                        egui::TextFormat {
                            font_id: font,
                            color: load_color,
                            ..Default::default()
                        },
                    );
                    ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend))
                        .on_hover_text(
                        "Load: how hard the servo is working, as a share of its full output. Over 80% for long, the arm is too heavy for it there. Above 60 °C, let it rest.",
                    );
                }
            });
        });
        ui.add_space(2.0);
        let (lo, hi) = if cal.free_rotation {
            (-180.0, 180.0)
        } else {
            cal.travel_degrees()
        };
        let (rect, bar) = ui.allocate_exact_size(Vec2::new(width, 10.0), egui::Sense::hover());
        bar.on_hover_text(
            "Where the joint is between its limits: filled from 0° (the small mark) to where it is now, in the colour of its state. The thin blue tick is where it is being sent.",
        );
        let span = (hi - lo).max(1e-3);
        // (The knob stays whole at either end of the track.)
        let (left, wide) = (rect.left() + 7.0, rect.width() - 14.0);
        let x_of = |deg: f32| left + ((deg - lo) / span).clamp(0.0, 1.0) * wide;
        theme::gauge(
            ui,
            rect,
            x_of,
            lo < 0.0 && hi > 0.0,
            angle,
            view.aim.map(|t| cal.degrees_of(t)),
            if cal.calibrated { color } else { p.orange },
        );
        ui.horizontal(|ui| {
            ui.label(caption_text(ui, format!("{lo:.0}°")));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(caption_text(ui, format!("{hi:.0}°")));
                // One tag at most, so the row always fits.
                if !cal.calibrated {
                    ui.label(
                        RichText::new("Not calibrated")
                            .text_style(theme::caption())
                            .color(p.orange),
                    )
                    .on_hover_text("Zero and limits not set yet. Use the Calibrate tab.");
                } else if cal.free_rotation {
                    ui.label(caption_text(ui, "Free rotation"));
                } else if cal.inverted {
                    ui.label(caption_text(ui, "Reversed"));
                }
            });
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let can_jog = view.online && !estop && mode == Mode::Keyboard;
            let jog = |ui: &mut Ui, label: &str| {
                let b = egui::Button::new(RichText::new(label).size(18.0).family(theme::medium()))
                    .fill(if can_jog { p.surface2 } else { p.surface })
                    .rounding(Rounding::same(theme::RADIUS))
                    .min_size(Vec2::new(46.0, theme::SMALL_H + 2.0));
                ui.add_enabled(can_jog, b)
            };
            let minus = jog(ui, "−").on_hover_text("Hold to move −");
            let plus = jog(ui, "+").on_hover_text("Hold to move +");
            let dir: i8 = if plus.is_pointer_button_down_on() {
                1
            } else if minus.is_pointer_button_down_on() {
                -1
            } else {
                0
            };
            let key_dir = self.sent_jog.get(&cal.id).copied().unwrap_or(0);
            if dir != 0 && key_dir == 0 {
                self.send(Command::Jog {
                    id: cal.id,
                    direction: dir,
                });
                self.sent_jog.insert(cal.id, dir);
                self.mouse_jog = Some(cal.id);
            } else if dir == 0 && self.mouse_jog == Some(cal.id) {
                self.mouse_jog = None;
                self.sent_jog.insert(cal.id, 0);
                self.send(Command::Jog {
                    id: cal.id,
                    direction: 0,
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::small(ui, "Calibrate")
                    .on_hover_text("Open this joint's calibration.")
                    .clicked()
                {
                    self.selected = index;
                    self.tab = Tab::Calibrate;
                    self.joint_steps_open = true;
                }
                if view.torque {
                    if theme::small(ui, "Let go")
                        .on_hover_text("Power off: the joint moves by hand. Support the arm first.")
                        .clicked()
                    {
                        self.send(Command::Torque {
                            id: cal.id,
                            on: false,
                        });
                    }
                } else if theme::small(ui, "Hold")
                    .on_hover_text("Power on and hold the joint where it is.")
                    .clicked()
                {
                    self.send(Command::Torque {
                        id: cal.id,
                        on: true,
                    });
                }
            });
        });
    }

    fn getting_started(&mut self, ui: &mut Ui, s: &Shared) {
        let p = pal(ui);
        ui.add_space(28.0);
        ui.vertical_centered(|ui| {
            let w = ui.available_width().min(640.0);
            ui.set_max_width(w);
            theme::card(ui, false, false).show(ui, |ui| {
                ui.set_width(w - 32.0);
                ui.vertical_centered(|ui| {
                    let (mark, _) =
                        ui.allocate_exact_size(Vec2::new(72.0, 72.0), egui::Sense::hover());
                    theme::paint_mark(ui.painter(), mark.center(), 72.0, -40.0, p.dark);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(if s.connected {
                            "Almost there"
                        } else {
                            "Connect the arm"
                        })
                        .text_style(theme::title()),
                    );
                });
                ui.add_space(14.0);
                if !s.connected {
                    self.numbered(ui, 1, "Plug the servo board into USB. Power the servos.");
                    self.numbered(ui, 2, "It connects by itself. Or choose the port and click Connect.");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add_space(36.0);
                        self.port_picker(ui, s);
                    });
                    if !s.connecting.is_empty() {
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add_space(36.0);
                            ui.spinner();
                            ui.label(secondary(ui, &s.connecting));
                        });
                    }
                    if let Some(port) = &s.access_problem {
                        ui.add_space(10.0);
                        theme::inset(ui).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                theme::pill(ui, "Board found, no permission", p.orange);
                                ui.label(RichText::new(port).monospace().color(p.text2));
                            });
                            ui.add_space(4.0);
                            if cfg!(target_os = "linux") {
                                ui.label(secondary(ui, "Linux lets only the dialout group use serial ports. Fix it once:"));
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if theme::primary(ui, "Fix access")
                                        .on_hover_text("Asks for your password, adds a rule for the servo board and puts you in dialout, then connects.")
                                        .clicked()
                                    {
                                        self.send(Command::FixAccess);
                                    }
                                    ui.label(caption_text(ui, "or run:  sudo usermod -aG dialout $USER   then log out and in"));
                                });
                            } else {
                                ui.label(secondary(ui, "Another program is using this port. Close it, then connect again."));
                            }
                        });
                    } else if s.watching && s.connecting.is_empty() {
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.add_space(36.0);
                            ui.spinner();
                            ui.label(secondary(ui, "Watching for the board. It connects by itself when plugged in."));
                        });
                    } else if let Some(last) = s.log.iter().rev().find(|l| l.error) {
                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(36.0);
                            theme::pill(ui, "Could not connect", p.red);
                            ui.label(RichText::new(&last.text).color(p.text2));
                        });
                    }
                } else {
                    ui.label("Connected, but no servos are in the arm yet.");
                    ui.add_space(6.0);
                    self.numbered(ui, 1, "Plug in one servo. Setup → Scan → Add.");
                    self.numbered(
                        ui,
                        2,
                        "Give it its number under Give a servo a new ID. Repeat for each servo.",
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add_space(36.0);
                        if theme::primary(ui, "Open Setup").clicked() {
                            self.tab = Tab::Setup;
                        }
                    });
                }
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(6.0);
                ui.label(caption_text(
                    ui,
                    "Then click Self-calibrate, and hold the keys to move.  F1 for help.",
                ));
            });
        });
    }

    fn numbered(&self, ui: &mut Ui, n: u8, text: &str) {
        let p = pal(ui);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 13.0, p.accent_soft);
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                n.to_string(),
                egui::FontId::new(13.0, theme::semibold()),
                p.accent,
            );
            ui.add_space(2.0);
            ui.label(RichText::new(text).size(15.0));
        });
    }

    // -- inspector -----------------------------------------------------------------------

    fn inspector(&mut self, ui: &mut Ui) {
        let tabs = [
            Tab::Setup,
            Tab::Calibrate,
            Tab::Spray,
            Tab::Leader,
            Tab::Lidar,
            Tab::Log,
        ];
        // With a PIN set the window opens locked.
        if !self.lock_known && self.snapshot.connected | !self.snapshot.config.servos.is_empty() {
            self.lock_known = true;
            self.locked = !self.snapshot.config.operator_pin.is_empty();
        }
        if self.locked {
            let p = pal(ui);
            self.tab = Tab::Spray;
            theme::inset(ui).show(ui, |ui| {
                ui.horizontal(|ui| {
                    theme::pill(ui, "Operator mode", p.accent);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.pin_typed)
                            .password(true)
                            .hint_text("PIN")
                            .desired_width(70.0),
                    );
                    if theme::button(ui, "Unlock").clicked() {
                        if self.pin_typed == self.snapshot.config.operator_pin {
                            self.locked = false;
                        } else {
                            let _ = self
                                .tx
                                .send(Command::Note("That is not the PIN.".into(), true));
                        }
                        self.pin_typed.clear();
                    }
                });
                ui.label(caption_text(
                    ui,
                    "The Spray switch, Rest, STOP, the meter and the tool by hand are here. Setting the arm up needs the PIN.",
                ));
            });
            ui.add_space(10.0);
            let page = egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| self.spray_tab(ui));
            theme::scroll_fades(ui, &page, pal(ui).surface);
            return;
        }
        let selected = tabs.iter().position(|t| *t == self.tab).unwrap_or(0);
        let wide = ui.available_width();
        if let Some(i) = theme::segmented_wide(
            ui,
            "tabs",
            selected,
            &["Setup", "Calibrate", "Spray", "Leader", "LiDAR", "Log"],
            &[
                "Servos, IDs, names and order.",
                "Zero, limits and direction of the selected joint.",
                "The area the Spray switch paints, and how.",
                "A second arm that drives this one.",
                "A laser scanner at the arm's base that holds the arm while anyone is in its reach (simulated).",
                "Everything reported, newest first.",
            ],
            wide,
        ) {
            self.tab = tabs[i];
        }
        ui.add_space(14.0);
        // A tab that has just been turned to comes up out of the page (a sixth of a second),
        // so that the eye sees that the page changed, and to what.
        let now = ui.input(|i| i.time);
        if self.tab_shown != Some(self.tab) {
            self.tab_shown = Some(self.tab);
            self.tab_since = now;
        }
        let up = (((now - self.tab_since) / 0.16) as f32).clamp(0.0, 1.0);
        if up < 1.0 {
            ui.ctx().request_repaint();
        }
        let page = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if up < 1.0 {
                    ui.set_opacity(up * (2.0 - up));
                }
                match self.tab {
                    Tab::Setup => self.setup_tab(ui),
                    Tab::Calibrate => self.calibrate_tab(ui),
                    Tab::Spray => self.spray_tab(ui),
                    Tab::Leader => self.leader_tab(ui),
                    Tab::Lidar => self.lidar_tab(ui),
                    Tab::Log => self.log_tab(ui),
                }
            });
        theme::scroll_fades(ui, &page, pal(ui).surface);
    }

    fn setup_tab(&mut self, ui: &mut Ui) {
        let s = self.snapshot.clone();
        let p = pal(ui);
        let mut config = s.config.clone();
        let mut changed = false;
        let mut swap: Option<(usize, usize)> = None;

        theme::section(
            ui,
            "The arm",
            "In order, top to bottom. The order sets which key drives which joint.",
        );
        theme::inset(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if config.servos.is_empty() {
                ui.label(
                    RichText::new("No joints yet. Add them from the list below.").color(p.orange),
                );
            }
            let count = config.servos.len();
            for (i, cal) in config.servos.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    // (A cell of its own, as wide for a 1 as for an 8: the names stand in line.)
                    let (cell, _) = ui.allocate_exact_size(
                        Vec2::new(14.0, theme::CONTROL_H),
                        egui::Sense::hover(),
                    );
                    ui.painter().text(
                        cell.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{}", i + 1),
                        theme::strong().resolve(ui.style()),
                        p.text3,
                    );
                    let name = self
                        .name_edits
                        .entry(cal.id)
                        .or_insert_with(|| cal.name.clone());
                    let edit = ui
                        .add(
                            egui::TextEdit::singleline(name)
                                .desired_width(150.0)
                                .margin(Vec2::new(8.0, 5.0)),
                        )
                        .on_hover_text(format!(
                            "Servo ID {}. Click to rename; Enter to keep.",
                            cal.id
                        ));
                    if edit.lost_focus() && *name != cal.name && !name.trim().is_empty() {
                        cal.name = name.trim().to_string();
                        changed = true;
                    }
                    ui.label(caption_text(ui, format!("ID {}", cal.id)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.menu_button("More", |ui| {
                            ui.set_min_width(170.0);
                            if ui.button("Find it (wiggle)").clicked() {
                                self.send(Command::Identify(cal.id));
                                ui.close_menu();
                            }
                            if ui
                                .add_enabled(i > 0, egui::Button::new("Move up"))
                                .clicked()
                            {
                                swap = Some((i, i - 1));
                                ui.close_menu();
                            }
                            if ui
                                .add_enabled(i + 1 < count, egui::Button::new("Move down"))
                                .clicked()
                            {
                                swap = Some((i, i + 1));
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui
                                .button(RichText::new("Remove from arm").color(p.red))
                                .clicked()
                            {
                                self.confirm = Some(Confirm::RemoveServo(cal.id, cal.name.clone()));
                                ui.close_menu();
                            }
                        })
                        .response
                        .on_hover_text("Find, reorder, remove");
                    });
                });
                if i + 1 < count {
                    ui.separator();
                }
            }
        });
        if let Some((a, b)) = swap {
            if b < config.servos.len() {
                config.servos.swap(a, b);
                if let Some(l) = &mut config.leader {
                    if a < l.pairs.len() && b < l.pairs.len() {
                        l.pairs.swap(a, b);
                    }
                }
                changed = true;
            }
        }
        theme::gap(ui);

        ui.horizontal(|ui| {
            ui.label(RichText::new("On the bus").text_style(TextStyle::Heading));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::small(ui, "Scan again").clicked() {
                    self.send(Command::Scan);
                }
            });
        });
        ui.add_space(6.0);
        theme::inset(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            match &s.scan {
                None => {
                    ui.label(secondary(ui, "No scan yet."));
                }
                Some(scan) if scan.servos.is_empty() && !scan.garbled => {
                    ui.horizontal_wrapped(|ui| {
                        theme::pill(ui, "No servo answered", p.orange);
                        ui.label(
                            RichText::new("Check servo power and the cable to the first servo.")
                                .color(p.text2),
                        );
                    });
                }
                Some(scan) => {
                    if scan.garbled {
                        ui.horizontal_wrapped(|ui| {
                            theme::pill(ui, "Check IDs", p.orange);
                            ui.label(
                                RichText::new(
                                    "Two servos may share an ID. Plug in one new servo at a time.",
                                )
                                .color(p.text2),
                            );
                        });
                        ui.add_space(6.0);
                    }
                    // (The table is as wide as its box: its last column takes up what the others
                    // leave, by what they left the frame before.)
                    let full = ui.available_width();
                    let spare_id = ui.id().with("scan_spare");
                    let spare: f32 = ui.data(|d| d.get_temp(spare_id)).unwrap_or(0.0);
                    let table = egui::Grid::new("scan")
                        .striped(true)
                        .min_col_width(0.0)
                        .spacing([10.0, 6.0])
                        .show(ui, |ui| {
                            for h in ["ID", "Model", "Position", "Limits", "V", "°C"] {
                                ui.label(caption_text(ui, h));
                            }
                            ui.allocate_exact_size(Vec2::new(spare, 1.0), egui::Sense::hover());
                            ui.end_row();
                            for servo in &scan.servos {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(servo.id.to_string())
                                            .text_style(theme::strong()),
                                    );
                                    if servo.suspect_duplicate {
                                        theme::pill(ui, "shared", p.orange).on_hover_text(
                                            "More than one servo answers on this ID.",
                                        );
                                    }
                                });
                                ui.label(RichText::new(&servo.model).text_style(theme::caption()))
                                    .on_hover_text(format!(
                                        "Firmware {}  ·  homing offset {}",
                                        servo.firmware, servo.offset
                                    ));
                                ui.label(
                                    RichText::new(servo.position.to_string())
                                        .monospace()
                                        .size(13.0),
                                );
                                ui.label(
                                    RichText::new(format!("{}–{}", servo.limits.0, servo.limits.1))
                                        .monospace()
                                        .size(13.0),
                                );
                                ui.label(
                                    RichText::new(format!("{:.1}", servo.voltage))
                                        .text_style(theme::caption()),
                                );
                                ui.label(
                                    RichText::new(servo.temperature.to_string())
                                        .text_style(theme::caption()),
                                );
                                if config.find(servo.id).is_none() {
                                    if theme::small(ui, "Add")
                                        .on_hover_text("Add to the arm as the next joint.")
                                        .clicked()
                                    {
                                        config.add_servo(servo.id);
                                        changed = true;
                                    }
                                } else {
                                    ui.label(caption_text(ui, "added"));
                                }
                                ui.end_row();
                            }
                        });
                    let now = (full - (table.response.rect.width() - spare)).max(0.0);
                    if (now - spare).abs() > 0.5 {
                        ui.data_mut(|d| d.insert_temp(spare_id, now));
                        ui.ctx().request_repaint();
                    }
                }
            }
        });
        theme::gap(ui);

        egui::CollapsingHeader::new(
            RichText::new("Give a servo a new ID").text_style(theme::strong()),
        )
        .default_open(config.servos.len() < 2)
        .show(ui, |ui| {
            if config.servos.iter().any(|c| c.id == 1) && config.servos.len() > 1 {
                if theme::button(ui, "Keep ID 1 free for new motors")
                    .on_hover_text("Every new motor answers on ID 1, and two motors on one ID cannot be told apart. This gives the arm's own joint that has ID 1 the next free ID (it keeps its name, its place and its calibration). After that, a new motor that is plugged in is numbered, added and measured by the arm itself. Let the arm rest first: that joint is let go for a moment.")
                    .clicked()
                {
                    self.send(Command::FreeIdOne);
                }
                ui.add_space(4.0);
            }
            ui.label(caption_text(
                ui,
                "New servos all answer on ID 1. Plug in one at a time.",
            ));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("ID");
                ui.add(
                    egui::TextEdit::singleline(&mut self.assign_from)
                        .desired_width(44.0)
                        .margin(Vec2::new(8.0, 6.0)),
                );
                ui.label("→");
                ui.add(
                    egui::TextEdit::singleline(&mut self.assign_to)
                        .desired_width(44.0)
                        .margin(Vec2::new(8.0, 6.0)),
                );
                if theme::button(ui, "Assign").clicked() {
                    if let (Ok(from), Ok(to)) = (
                        self.assign_from.trim().parse::<u8>(),
                        self.assign_to.trim().parse::<u8>(),
                    ) {
                        self.confirm = Some(Confirm::AssignId(from, to));
                    }
                }
            });
        });
        theme::gap(ui);

        theme::section(
            ui,
            "Rest pose",
            "Where the arm rests. The blue Rest button at the top (or the End key) brings it here in one click. Until a joint is calibrated this pose is also its 0°; once calibrated, 0° is the dead centre of its travel and Home (hold 0) goes there.",
        );
        ui.horizontal(|ui| {
            let n = config.servos.iter().filter(|c| c.rest_counts.is_some()).count();
            if theme::button(ui, "Use this pose")
                .on_hover_text("Pose the arm (by hand with the joints let go, or with the keys), then click: where every joint is now becomes its rest pose.")
                .clicked()
            {
                self.send(Command::SaveRestPose);
            }
            if theme::button(ui, "Go to rest")
                .on_hover_text("The same as the blue Rest button at the top, or the End key.")
                .clicked()
            {
                self.send(Command::GoRest);
            }
            if n > 0 {
                theme::pill(ui, &format!("Saved for {n} joint{}", if n == 1 { "" } else { "s" }), p.green);
            } else {
                theme::pill(ui, "Not saved yet", p.orange);
            }
        });
        theme::gap(ui);

        theme::section(
            ui,
            "Servo tuning",
            "How each servo's own position loop is set. A joint that is holding takes it when next let go.",
        );
        ui.horizontal(|ui| {
            let order = [Strength::Normal, Strength::Smooth, Strength::Strong];
            let current = order.iter().position(|o| *o == config.strength).unwrap_or(0);
            if let Some(i) = theme::segmented(
                ui,
                "strength",
                current,
                &["Factory", "Smooth", "Strong"],
                &[
                    "The servo's own position loop, untouched: brisk and firm. Start here.",
                    "Half the factory gain. Softer and slower to answer; for an arm whose joints shake when they stop.",
                    "Factory gain with more damping, full torque, and the load-based back-off turned off so the arm never goes weak mid-move. Temperature and current protection stay.",
                ],
            ) {
                config.strength = order[i];
                changed = true;
            }
            if !s.strength_pending.is_empty() {
                theme::pill(ui, &format!("{} waiting to be let go", s.strength_pending.len()), p.orange)
                    .on_hover_text("These servos are holding; the settings are written the next time each is let go.");
            }
        });
        ui.add_space(6.0);
        let mut exact = config.precise_hold;
        if theme::toggle(ui, &mut exact, "Hold exactly")
            .on_hover_text("A joint carrying weight stops a little short of where it was sent. With this on, once it is still its goal is moved, a few degrees at most, until the reading is where it should be.")
            .changed()
        {
            config.precise_hold = exact;
            changed = true;
        }
        let mut fast = config.fast_response;
        if theme::toggle(ui, &mut fast, "Fast response (experimental)")
            .on_hover_text("Each servo has two settings of its own, not in Feetech's published table, that hold back how quickly it starts after a goal (registers 85 and 81). Others measured that turning them off cut a servo's delay from about 70 ms to about 20 ms. With this on they are turned off, and kept off. Try it, watch the numbers under the spray picture, and turn it off if a joint shakes or overshoots.")
            .changed()
        {
            config.fast_response = fast;
            changed = true;
        }
        let mut guard = config.protect_gripper;
        if theme::toggle(ui, &mut guard, "Protect the gripper")
            .on_hover_text("The gripper gives up a squeeze that goes on too long sooner, and at a lower current, than the other joints (LeRobot's settings), so it cannot burn itself out holding something shut. Its speed is left alone. Off as it comes. Written the next time it is let go.")
            .changed()
        {
            config.protect_gripper = guard;
            changed = true;
        }
        // The connection and the servo power since the program was started.
        {
            let l = s.link;
            let trouble = l.board_lost + l.power_dips + l.silences > 0;
            ui.horizontal_wrapped(|ui| {
                ui.label(secondary(ui, "Connection"));
                if !s.connected {
                    theme::pill(ui, "No board", p.orange);
                } else if l.power_dips > 0 {
                    theme::pill(ui, "Power dips", p.red);
                } else if trouble {
                    theme::pill(ui, "Drops out", p.orange);
                } else {
                    theme::pill(ui, "Good", p.green);
                }
                ui.label(format!(
                    "board lost {} · power dips {} · motors silent {} · replies asked again {}",
                    l.board_lost, l.power_dips, l.silences, l.retries
                ));
            });
            ui.label(caption_text(
                ui,
                format!(
                    "Since the program was started. Servo power: {:.1} V at its lowest, {:.1} V with nothing asked of it. This computer: a tick at most {:.0} ms late, its waits run {:.1} ms over, a frame takes {:.0} ms to draw, with {}. A power dip is the supply or its lead, never the USB cable; a lost board is the USB cable or its plug.",
                    l.supply_low,
                    l.supply_rest,
                    l.worst_late_ms,
                    l.wait_over_ms,
                    self.frame_cost * 1000.0,
                    self.drawn_with
                ),
            ));
            ui.add_space(6.0);
        }
        // Operator mode.
        ui.horizontal_wrapped(|ui| {
            let has = !config.operator_pin.is_empty();
            ui.label(secondary(ui, "Operator mode"));
            ui.add(
                egui::TextEdit::singleline(&mut self.pin_typed)
                    .password(true)
                    .hint_text(if has { "new PIN" } else { "choose a PIN" })
                    .margin(Vec2::new(8.0, 5.0))
                    .desired_width(104.0),
            );
            if theme::button(ui, if has { "Change PIN" } else { "Set PIN" })
                .on_hover_text("With a PIN set, the window opens locked: the Spray switch, Rest, STOP, the meter and the tool by hand, and nothing that changes how the arm is set up. Against slips, not against people: the PIN is kept as it is typed.")
                .clicked()
                && self.pin_typed.trim().len() >= 3
            {
                config.operator_pin = self.pin_typed.trim().to_string();
                self.pin_typed.clear();
                changed = true;
            }
            if has {
                if theme::button(ui, "Lock now").clicked() {
                    self.locked = true;
                    self.pin_typed.clear();
                }
                if theme::button(ui, "Remove PIN").clicked() {
                    config.operator_pin.clear();
                    changed = true;
                }
            }
        });
        let mut by_itself = config.auto_calibrate;
        if theme::toggle(ui, &mut by_itself, "Calibrate new motors by itself")
            .on_hover_text("A motor with no calibration in it (a new arm, a replaced motor, one more motor on the chain) is measured by the arm itself a few seconds after it is found: the window counts down and offers Not now. An arm that was calibrated before, on this computer or any other, is never measured again: its calibration is read out of its motors.")
            .changed()
        {
            self.send(Command::SetAutoCalibrate(by_itself));
        }
        let mut mend = config.auto_recover;
        if theme::toggle(ui, &mut mend, "Fix faults by itself")
            .on_hover_text("A servo that cuts out (a power dip, or its overload protection) is held again, up to three times a minute; one that is too hot is held again once it has cooled. Either way the arm then goes back to rest.")
            .changed()
        {
            config.auto_recover = mend;
            changed = true;
        }
        theme::gap(ui);

        ui.horizontal(|ui| {
            if theme::button(ui, "Hold all")
                .on_hover_text("Power every servo and hold the arm where it is.")
                .clicked()
            {
                self.send(Command::HoldAll);
            }
            if theme::danger(ui, "Let go of all")
                .on_hover_text("Power off every servo. The arm will fall — support it first.")
                .clicked()
            {
                self.confirm = Some(Confirm::ReleaseAll);
            }
        });
        ui.add_space(8.0);
        if theme::button(ui, "Check & fix the arm")
            .on_hover_text("Checks every joint, repairs settings that are wrong, tests each motor with a small move, and says plainly what software cannot repair.")
            .clicked()
        {
            self.confirm = Some(Confirm::Doctor);
        }
        ui.add_space(6.0);
        if theme::button(ui, "Hardware report")
            .on_hover_text("Asks every servo what is stored in it, times the bus, and tests how each joint really behaves. Saves a text file to send to whoever looks after the arm.")
            .clicked()
        {
            self.confirm = Some(Confirm::HardwareReport);
        }
        if s.hardware_report.is_some() && theme::small(ui, "Show the last report").clicked() {
            self.show_report = true;
        }
        if changed {
            self.save_config(config);
        }
    }

    fn step_header(&self, ui: &mut Ui, n: u8, title: &str, done: bool, active: bool) {
        let p = pal(ui);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), egui::Sense::hover());
            let (fill, fg) = if done {
                (p.green, Color32::WHITE)
            } else if active {
                (p.accent, Color32::WHITE)
            } else {
                (p.surface3, p.text2)
            };
            ui.painter().circle_filled(r.center(), 13.0, fill);
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                if done {
                    "✓".to_string()
                } else {
                    n.to_string()
                },
                egui::FontId::new(13.0, theme::semibold()),
                fg,
            );
            ui.add_space(2.0);
            ui.label(RichText::new(title).text_style(theme::strong()).size(16.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if done {
                    theme::pill(ui, "Done", p.green);
                } else if active {
                    theme::pill(ui, "Next", p.accent);
                }
            });
        });
    }

    /// A mode latch: a switch that stays where it is put, and shows it. Off, it is grey with its
    /// knob on the left and says OFF; on, it is green with its knob on the right and says ON.
    /// What it switches is shown by a picture, not a word.
    /// A programme's switch: a rounded control the height of its neighbours, with the
    /// programme's picture, its name (which says whether it is running) and a switch. Off it is
    /// a plain control; on it is tinted green and outlined.
    fn mode_latch(ui: &mut Ui, icon: ModeIcon, on: bool, enabled: bool) -> egui::Response {
        let p = pal(ui);
        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(150.0, theme::CONTROL_H),
            if enabled {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let t = ui.ctx().animate_bool(resp.id.with("latch"), on);
        let mix = |a: Color32, b: Color32| {
            Color32::from(egui::lerp(egui::Rgba::from(a)..=egui::Rgba::from(b), t))
        };
        let tint = Color32::from_rgba_unmultiplied(
            p.green.r(),
            p.green.g(),
            p.green.b(),
            if p.dark { 34 } else { 30 },
        );
        let hovered = enabled && resp.hovered();
        let off_fill = if hovered { p.surface3 } else { p.surface2 };
        let painter = ui.painter();
        painter.rect(
            rect,
            Rounding::same(theme::RADIUS),
            mix(off_fill, tint),
            egui::Stroke::new(1.0_f32, mix(Color32::TRANSPARENT, p.green)),
        );
        // (The words are in the ink of all words: the switch and the rim say that it is on.)
        let ink = if !enabled { p.text3 } else { p.text };
        let at = egui::pos2(rect.left() + 20.0, rect.center().y);
        match icon {
            ModeIcon::Dance => Self::paint_dancer(painter, at, ink),
            ModeIcon::Spray => Self::paint_spray_can(painter, at, ink),
        }
        let name = match (icon, on) {
            (ModeIcon::Dance, false) => "Dance",
            (ModeIcon::Dance, true) => "Dancing",
            (ModeIcon::Spray, false) => "Spray",
            (ModeIcon::Spray, true) => "Spraying",
        };
        painter.text(
            egui::pos2(rect.left() + 38.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::new(14.0, theme::medium()),
            if enabled {
                mix(p.text, p.green)
            } else {
                p.text3
            },
        );
        // The switch.
        let track = egui::Rect::from_center_size(
            egui::pos2(rect.right() - 24.0, rect.center().y),
            Vec2::new(32.0, 18.0),
        );
        painter.rect_filled(track, Rounding::same(9.0), mix(p.surface3, p.green));
        let knob = egui::lerp((track.left() + 9.0)..=(track.right() - 9.0), t);
        painter.circle_filled(
            egui::pos2(knob, track.center().y),
            7.0,
            if enabled { Color32::WHITE } else { p.text3 },
        );
        resp
    }

    /// A little figure striking a pose, one arm pointing up, the other hand on the hip, feet wide
    /// apart and the hip thrown out: the dance.
    fn paint_dancer(painter: &egui::Painter, c: egui::Pos2, ink: Color32) {
        const K: f32 = 0.72;
        let c = egui::pos2(c.x, c.y + 1.0);
        let at = |x: f32, y: f32| egui::pos2(c.x + x * K, c.y + y * K);
        let limb = |points: Vec<egui::Pos2>, width: f32| {
            let width = width * K;
            // Round at the joints and at the ends, so it reads as a body and not as sticks.
            for point in &points {
                painter.circle_filled(*point, width / 2.0, ink);
            }
            painter.add(egui::Shape::line(points, egui::Stroke::new(width, ink)));
        };
        painter.circle_filled(at(-1.5, -9.5), 3.2 * K, ink);
        let (neck, hip) = (at(-0.5, -5.0), at(1.5, 2.5));
        limb(vec![neck, hip], 3.2);
        // One arm pointing up and out; the other bent, its hand on the hip.
        limb(vec![neck, at(4.5, -8.0), at(9.0, -12.5)], 2.3);
        limb(vec![neck, at(-6.5, -1.5), at(-1.0, 1.5)], 2.3);
        // Feet wide apart, the knee on the side of the hip bent.
        limb(vec![hip, at(-3.0, 6.5), at(-7.0, 11.5)], 2.5);
        limb(vec![hip, at(6.0, 6.0), at(7.5, 11.5)], 2.5);
        // Two ticks of movement off the pointing hand.
        let tick = egui::Stroke::new(1.2_f32, ink);
        painter.line_segment([at(11.0, -7.5), at(13.0, -6.0)], tick);
        painter.line_segment([at(4.5, -13.0), at(3.5, -15.0)], tick);
    }

    /// A spray can with its mist: the spray.
    fn paint_spray_can(painter: &egui::Painter, c: egui::Pos2, ink: Color32) {
        const K: f32 = 0.72;
        let c = egui::pos2(c.x - 2.0, c.y + 1.0);
        let at = |x: f32, y: f32| egui::pos2(c.x + x * K, c.y + y * K);
        // The can, its shoulder and its nozzle.
        painter.rect_filled(
            egui::Rect::from_min_max(at(-9.0, -3.0), at(1.0, 11.0)),
            Rounding::same(1.5),
            ink,
        );
        painter.rect_filled(
            egui::Rect::from_min_max(at(-7.0, -7.5), at(-1.0, -4.5)),
            Rounding::same(1.0),
            ink,
        );
        painter.rect_filled(
            egui::Rect::from_min_max(at(-5.5, -11.0), at(-0.5, -8.5)),
            Rounding::same(1.0),
            ink,
        );
        // The mist, fanning out from the nozzle.
        for (dx, dy) in [
            (6.0, -12.8),
            (7.0, -9.8),
            (6.0, -6.8),
            (10.5, -14.8),
            (12.0, -11.0),
            (12.0, -7.6),
            (10.5, -3.8),
        ] {
            painter.circle_filled(at(dx, dy), 1.0, ink);
        }
    }

    fn accent_button(ui: &mut Ui, text: &str, enabled: bool) -> egui::Response {
        let p = pal(ui);
        ui.add_enabled(
            enabled,
            egui::Button::new(RichText::new(text).color(Color32::WHITE))
                .fill(p.accent)
                .rounding(Rounding::same(theme::RADIUS))
                .min_size(Vec2::new(110.0, theme::CONTROL_H)),
        )
    }

    /// What a joint is, in words anyone can match to the arm in front of them.
    /// A joint being calibrated, as a bar: the middle is where it started, the filled part is how far
    /// it has been taken each way (half the bar is 210°), and the dot is where it is now.
    fn paint_cal_bar(ui: &Ui, rect: egui::Rect, bar: Option<(f32, f32, f32)>, color: Color32) {
        let p = pal(ui);
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(5.0), p.surface3);
        let x_of = |degrees: f32| {
            rect.center().x + (degrees / 210.0).clamp(-1.0, 1.0) * rect.width() / 2.0
        };
        // The centre mark: where every joint starts.
        painter.line_segment(
            [
                egui::pos2(rect.center().x, rect.top() - 4.0),
                egui::pos2(rect.center().x, rect.bottom() + 4.0),
            ],
            egui::Stroke::new(1.5_f32, p.text3),
        );
        let (lo, hi, at) = bar.unwrap_or((0.0, 0.0, 0.0));
        if hi - lo > 0.5 {
            let filled = egui::Rect::from_min_max(
                egui::pos2(x_of(lo), rect.top()),
                egui::pos2(x_of(hi).max(x_of(lo) + 2.0), rect.bottom()),
            );
            painter.rect_filled(filled, Rounding::same(5.0), color);
        }
        painter.circle_filled(egui::pos2(x_of(at), rect.center().y), 6.0, p.text);
    }

    fn plain_joint(name: &str, index: usize) -> String {
        match name {
            "shoulder_pan" => "the base: turns the arm left and right".into(),
            "shoulder_lift" => "the shoulder: tips the arm forward and back".into(),
            "elbow_flex" => "the elbow: bends the arm".into(),
            "wrist_flex" => "the wrist: tips the hand up and down".into(),
            "wrist_roll" => "the wrist: twists the hand".into(),
            "gripper" => "the gripper: opens and closes".into(),
            _ => format!("joint {} from the base", index + 1),
        }
    }

    /// The guided calibration: one thing on screen at a time, in words, with the arm answering live.
    fn wizard_window(&mut self, ctx: &egui::Context) {
        let Some(step) = self.wizard else {
            return;
        };
        let s = self.snapshot.clone();
        let mut next: Option<Option<Wizard>> = None;
        egui::Window::new("wizard")
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let p = pal(ui);
                ui.set_width(600.0);
                let big = |text: &str| RichText::new(text).text_style(theme::title()).size(24.0);
                let body = |ui: &Ui, text: &str| RichText::new(text).size(16.0).color(pal(ui).text2);
                let buttons = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
                    ui.add_space(18.0);
                    let row = Vec2::new(ui.available_width(), 44.0);
                    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| add(ui));
                };
                let go = |ui: &mut Ui, text: &str, enabled: bool| {
                    ui.add_enabled(
                        enabled,
                        egui::Button::new(RichText::new(text).color(Color32::WHITE).size(16.0).family(theme::semibold()))
                            .fill(pal(ui).accent)
                            .rounding(Rounding::same(theme::RADIUS))
                            .min_size(Vec2::new(150.0, 44.0)),
                    )
                };
                match step {
                    Wizard::Intro => {
                        ui.label(big("Calibrate the arm by hand"));
                        ui.add_space(10.0);
                        ui.label(body(ui, "Each motor only knows a number. Calibrating tells the program which number is the middle of each joint, and where each joint has to stop, so it never pushes a joint past its end."));
                        ui.add_space(6.0);
                        ui.label(body(ui, "You do it once. It takes about two minutes, and you cannot break anything by doing it again."));
                        ui.add_space(14.0);
                        self.numbered(ui, 1, "Click Start. The joints go limp.");
                        self.numbered(ui, 2, "Turn each joint to one end, then to the other. Its bar fills as you go.");
                        self.numbered(ui, 3, "Click Save. The middle of each joint's travel becomes its 0°.");
                        ui.add_space(14.0);
                        theme::inset(ui).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                theme::pill(ui, "Hold the arm first", p.orange);
                                ui.label(RichText::new(if self.wizard_missing_only {
                                    "When you click Start, the joints that still need calibrating let go."
                                } else {
                                    "When you click Start, every motor lets go and the arm goes limp."
                                }).size(15.0));
                            });
                        });
                        buttons(ui, &mut |ui| {
                            if go(ui, "Start", s.connected && !s.config.servos.is_empty()).clicked() {
                                self.send(if self.wizard_missing_only {
                                    Command::ZeroUncalibrated
                                } else {
                                    Command::ZeroAll
                                });
                                self.wizard_at = std::time::Instant::now();
                                next = Some(Some(Wizard::Sweep));
                            }
                            if theme::button(ui, "Not now").clicked() {
                                next = Some(None);
                            }
                        });
                    }
                    Wizard::Sweep => {
                        ui.label(big("Move each joint to both of its ends"));
                        ui.add_space(8.0);
                        ui.label(body(ui, "Take one joint. Turn it gently until it stops, then the other way until it stops. Then the next joint. Its bar grows as you go."));
                        ui.add_space(10.0);
                        let mut measured = 0;
                        let mut listed = 0;
                        let starting = self.wizard_at.elapsed() < std::time::Duration::from_millis(1500);
                        for (index, cal) in s.config.servos.iter().enumerate() {
                            let view = s.view(cal.id).cloned().unwrap_or_default();
                            // Joints that are calibrated and not being measured are not part of this.
                            if self.wizard_missing_only && view.sweep.is_none() && cal.calibrated {
                                continue;
                            }
                            listed += 1;
                            let sweep = view.sweep;
                            let span = sweep.map(|(lo, hi)| (hi - lo) as f32 * DEG_PER_COUNT).unwrap_or(0.0);
                            let enough = sweep.is_some() && (cal.free_rotation || span >= MIN_SWEEP_DEG);
                            if enough {
                                measured += 1;
                            }
                            let moving = sweep.is_some() && view.speed.abs() > 80.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().interact_size.y = 30.0;
                                let (dot, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                                ui.painter().circle_filled(dot.center(), 10.0, if enough { p.green } else { p.surface3 });
                                if enough {
                                    ui.painter().text(dot.center(), egui::Align2::CENTER_CENTER, "✓", egui::FontId::proportional(13.0), Color32::WHITE);
                                }
                                ui.allocate_ui_with_layout(Vec2::new(310.0, 30.0), Layout::left_to_right(Align::Center), |ui| {
                                    ui.set_min_width(310.0);
                                    ui.add(egui::Label::new(RichText::new(Self::plain_joint(&cal.name, index)).size(14.0)).truncate());
                                });
                                // The dot starts dead centre, where the joint was when it was let go;
                                // the bar grows either way from there as the joint is moved.
                                let (bar, _) = ui.allocate_exact_size(Vec2::new(150.0, 10.0), egui::Sense::hover());
                                Self::paint_cal_bar(ui, bar, view.bar, if enough { p.green } else { p.orange });
                                let (word, color) = if sweep.is_none() {
                                    if starting { ("…", p.text3) } else if view.online { ("not ready", p.red) } else { ("not answering", p.red) }
                                } else if moving {
                                    ("moving", p.accent)
                                } else if enough {
                                    ("measured", p.green)
                                } else {
                                    ("move me", p.orange)
                                };
                                ui.label(RichText::new(word).size(13.0).color(color));
                            });
                        }
                        ui.add_space(6.0);
                        ui.label(caption_text(ui, "A joint that turns all the way round and never stops? Turn it one full turn."));
                        buttons(ui, &mut |ui| {
                            let label = if measured == listed { "Save".to_string() } else { format!("Save  ·  {measured} of {listed}") };
                            if go(ui, &label, measured > 0).clicked() {
                                self.send(Command::SaveAllLimits);
                                self.wizard_at = std::time::Instant::now();
                                next = Some(Some(Wizard::Done));
                            }
                            if theme::button(ui, "Cancel").clicked() {
                                self.send(Command::CancelArmCalibration);
                                next = Some(None);
                            }
                            if measured < listed {
                                ui.label(caption_text(ui, "Joints not moved yet are left for later."));
                            }
                        });
                    }
                    Wizard::Done => {
                        let saving = self.wizard_at.elapsed() < std::time::Duration::from_millis(1200)
                            || s.servos.iter().any(|v| v.sweep.is_some());
                        if saving {
                            ui.label(big("Saving…"));
                            ui.add_space(10.0);
                            ui.spinner();
                            return;
                        }
                        let missing: Vec<String> = s.config.servos.iter().filter(|c| !c.calibrated).map(|c| c.name.clone()).collect();
                        let done = s.config.servos.len() - missing.len();
                        if missing.is_empty() {
                            ui.label(big("The arm is calibrated"));
                        } else {
                            ui.label(big(&format!("{done} of {} joints calibrated", s.config.servos.len())));
                            ui.add_space(8.0);
                            ui.label(body(ui, &format!("Not yet: {}. Run the calibration again and move {} too.", missing.join(", "), if missing.len() == 1 { "it" } else { "them" })));
                        }
                        ui.add_space(12.0);
                        let limp = s.servos.iter().any(|v| v.online && !v.torque);
                        theme::inset(ui).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if limp {
                                ui.horizontal_wrapped(|ui| {
                                    theme::pill(ui, "The arm is still limp", p.orange);
                                    ui.label(RichText::new("Hold it where you want it, then:").size(15.0));
                                });
                                ui.add_space(6.0);
                                if Self::accent_button(ui, "Hold the arm", true).clicked() {
                                    self.send(Command::HoldAll);
                                }
                            } else {
                                ui.horizontal_wrapped(|ui| {
                                    theme::pill(ui, "Holding", p.green);
                                    ui.label(RichText::new("The arm is powered and staying where it is.").size(15.0));
                                });
                            }
                        });
                        ui.add_space(12.0);
                        ui.label(body(ui, "Now try the keys printed on each card. 0° is now the dead centre of each joint's travel (hold 0 to go there). The blue Rest button still takes the arm back to where it rested."));
                        ui.add_space(4.0);
                        ui.label(caption_text(ui, "A joint goes the opposite way to its key? Calibrate tab → One joint at a time → Reversed."));
                        buttons(ui, &mut |ui| {
                            if go(ui, "Done", true).clicked() {
                                next = Some(None);
                            }
                            if !missing.is_empty() && theme::button(ui, "Calibrate again").clicked() {
                                next = Some(Some(Wizard::Intro));
                            }
                        });
                    }
                }
            });
        if ctx.input(|i| i.key_pressed(Key::Escape)) && matches!(step, Wizard::Intro | Wizard::Done)
        {
            next = Some(None);
        }
        if let Some(step) = next {
            self.wizard = step;
        }
    }

    /// The hardware report: where it was saved, what it found in a few lines, and a button that puts
    /// the whole text on the clipboard.
    fn report_window(&mut self, ctx: &egui::Context) {
        if !self.show_report {
            return;
        }
        let Some(report) = self.snapshot.hardware_report.clone() else {
            self.show_report = false;
            return;
        };
        let mut close = false;
        egui::Window::new("hardware report")
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let p = pal(ui);
                ui.set_width(640.0);
                ui.label(
                    RichText::new("Hardware report")
                        .text_style(theme::title())
                        .size(24.0),
                );
                ui.add_space(6.0);
                if report.path.is_empty() {
                    ui.label(
                        RichText::new("It could not be saved to a file. Copy it instead.")
                            .size(15.0)
                            .color(p.text2),
                    );
                } else {
                    ui.label(RichText::new("Saved as").size(15.0).color(p.text2));
                    ui.add(
                        egui::Label::new(
                            RichText::new(&report.path)
                                .size(14.0)
                                .family(egui::FontFamily::Monospace),
                        )
                        .wrap(),
                    );
                }
                ui.add_space(8.0);
                // What matters most, pulled out of the text.
                let count = |what: &str| report.text.matches(what).count();
                let odd = count("NOT AS EXPECTED");
                let facts = [
                    format!(
                        "{} servos reported on",
                        report.text.lines().filter(|l| l.starts_with("== ")).count()
                    ),
                    if odd == 0 {
                        "every servo applies its zero offset as this program expects".to_string()
                    } else {
                        format!(
                            "{odd} servo(s) do NOT apply their zero offset as this program expects"
                        )
                    },
                    if count("WRAPPED round") > 0 {
                        "this firmware wraps a reading round the turn".to_string()
                    } else if count("NOT WRAPPED") > 0 {
                        "this firmware does not wrap a reading round the turn".to_string()
                    } else {
                        "the wrap test could not be made".to_string()
                    },
                ];
                theme::inset(ui).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for fact in facts {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("•").color(p.accent).size(16.0));
                            ui.label(RichText::new(fact).size(15.0));
                        });
                    }
                });
                ui.add_space(8.0);
                let max_h = (ctx.screen_rect().height() - 380.0).max(120.0);
                egui::ScrollArea::vertical()
                    .max_height(max_h)
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(&report.text)
                                    .size(12.0)
                                    .family(egui::FontFamily::Monospace)
                                    .color(p.text2),
                            )
                            .wrap(),
                        );
                    });
                ui.add_space(12.0);
                let row = Vec2::new(ui.available_width(), theme::CONTROL_H);
                ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                    if Self::accent_button(ui, "Close", true).clicked() {
                        close = true;
                    }
                    if theme::button(ui, "Copy the whole report").clicked() {
                        ui.ctx().copy_text(report.text.clone());
                        self.send(Command::Note(
                            "Hardware report copied. Paste it wherever you need it.".into(),
                            false,
                        ));
                    }
                });
            });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            close = true;
        }
        if close {
            self.show_report = false;
        }
    }

    /// The report of a check: one line a joint, in three colours a person can act on.
    /// The Spray tab's picture in a window of its own, to be made as big as the screen allows.
    /// It is the same picture, and it goes on being drawn whichever tab is open.
    /// The LiDAR's picture in a window of its own.
    fn lidar_window(&mut self, ctx: &egui::Context) {
        if !self.lidar_big {
            return;
        }
        let s = self.snapshot.clone();
        let Some(pic) = s.lidar.clone() else {
            self.lidar_big = false;
            return;
        };
        let mut open = true;
        let mut smaller = false;
        let room = ctx.screen_rect().size();
        egui::Window::new("LiDAR, live")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_pos(egui::pos2(24.0, 104.0))
            .default_size(Vec2::new(
                (room.x * 0.62).clamp(520.0, 1100.0),
                (room.y - 270.0).clamp(300.0, 800.0),
            ))
            .min_width(520.0)
            .max_size(Vec2::new((room.x - 32.0).max(520.0), (room.y - 150.0).max(300.0)))
            .constrain_to(ctx.screen_rect().shrink(8.0))
            .show(ctx, |ui| {
                let position = |id: u8| s.view(id).filter(|v| v.online).map(|v| v.position);
                let live = crate::scene::Live {
                    position: &position,
                    at: s.spray_at,
                    stamp: s.stamp,
                    cover: s.spray_cover.clone(),
                    lidar: Some(pic.clone()),
                };
                const UNDER: f32 = 104.0;
                let size = Vec2::new(
                    ui.available_width().max(300.0),
                    (ui.available_height() - UNDER).max(200.0),
                );
                smaller = self.lidar_scene.show(ui, &s.config, &live, size, true);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    self.floor_buttons(ui);
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Danger zone").color(pal(ui).text));
                    let wide = (ui.available_width() - 270.0).clamp(140.0, 420.0);
                    self.zone_slider(ui, &pic.fields, wide);
                    self.zone_recommended(ui, &pic.fields);
                });
            });
        if !open || smaller {
            self.lidar_big = false;
        }
    }

    /// The slider that sets how far from the arm the LiDAR's danger zone goes, and the button
    /// that puts it back to the standard's figure. The zone follows the slider as it is
    /// dragged; it is kept when the hand lets go.
    fn zone_slider(&mut self, ui: &mut Ui, f: &crate::lidar::Fields, wide: f32) {
        use crate::lidar::{PROTECT_LEAST_M, PROTECT_MOST_M};
        let was = self.lidar_zone.unwrap_or(f.protect);
        let mut metres = was;
        ui.spacing_mut().slider_width = wide;
        // (The figure is written beside the slider, not in a box of the slider's own: a box
        // rounds what it shows, and a zone must not move because it was looked at.)
        let slider = ui.add(egui::Slider::new(&mut metres, PROTECT_LEAST_M..=PROTECT_MOST_M).show_value(false));
        // In tenths of a metre, and only when a hand is on it (the pointer, or the arrow keys
        // while it has the keyboard). The zone follows it as it is dragged, and is kept when
        // the hand lets go.
        let by_hand = slider.dragged() || slider.is_pointer_button_down_on() || slider.has_focus();
        metres = (metres * 10.0).round() / 10.0;
        let moved = by_hand && (metres - was).abs() > 0.04;
        let let_go = slider.drag_stopped() || (moved && !slider.dragged() && !slider.is_pointer_button_down_on());
        // (There are two of these sliders when the picture is in its own window, and they
        // share what is shown: so whether one was moved is kept apart from that.)
        if moved || (let_go && self.lidar_zone_moved) {
            let metres = if moved { metres } else { was };
            self.lidar_zone = Some(metres);
            self.lidar_zone_moved = !let_go;
            self.send(Command::Lidar(LidarAsk::Zone(metres, let_go)));
        } else if self.lidar_zone.is_some_and(|v| (v - f.protect).abs() < 0.005) && !by_hand && !self.lidar_zone_moved {
            // (What the slider was put to is shown until the LiDAR's picture has it.)
            self.lidar_zone = None;
        }
        let shown = self.lidar_zone.unwrap_or(f.protect);
        ui.label(
            RichText::new(format!("{shown:.1} m"))
                .text_style(theme::strong())
                .color(pal(ui).text),
        );
    }

    /// The button that puts the danger zone back to the standard's figure for the arm.
    fn zone_recommended(&mut self, ui: &mut Ui, f: &crate::lidar::Fields) {
        let by_hand = (f.protect - f.advised).abs() >= 0.005;
        if ui
            .add_enabled(by_hand, egui::Button::new(format!("Recommended  {:.2} m", f.advised)))
            .on_hover_text("Back to the distance the safety standard (ISO 13855) works out for this arm: its reach, plus how far a person walks before the arm has stopped.")
            .clicked()
        {
            self.lidar_zone = Some(f.advised);
            self.send(Command::Lidar(LidarAsk::Zone(0.0, true)));
        }
    }

    /// Who and what to put on the LiDAR's floor.
    fn floor_buttons(&mut self, ui: &mut Ui) {
        if theme::button(ui, "Send a person in")
            .on_hover_text("Someone comes in by a door, walks up to the arm, stands inside the danger zone for a few seconds watching it, and leaves.")
            .clicked()
        {
            self.send(Command::Lidar(LidarAsk::Person));
        }
        if theme::button(ui, "Put something down")
            .on_hover_text("A crate of some size is put down somewhere on the floor: inside the zones or outside them.")
            .clicked()
        {
            self.send(Command::Lidar(LidarAsk::Object));
        }
        if theme::button(ui, "Clear the floor")
            .on_hover_text("Everyone and everything out.")
            .clicked()
        {
            self.send(Command::Lidar(LidarAsk::Clear));
        }
    }

    fn scene_window(&mut self, ctx: &egui::Context) {
        if !self.scene_big {
            return;
        }
        let s = self.snapshot.clone();
        let mut open = true;
        let mut smaller = false;
        let room = ctx.screen_rect().size();
        egui::Window::new("Spray, live")
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_pos(egui::pos2(24.0, 104.0))
            .default_size(Vec2::new(
                (room.x * 0.62).clamp(520.0, 1100.0),
                (room.y - 270.0).clamp(300.0, 800.0),
            ))
            // Never bigger than the program's own window, and never over its edge: all of it
            // is always there to be seen (its bar to move it by and the line under the picture).
            .min_width(520.0)
            .max_size(Vec2::new(
                (room.x - 32.0).max(520.0),
                (room.y - 150.0).max(300.0),
            ))
            .constrain_to(ctx.screen_rect().shrink(8.0))
            .show(ctx, |ui| {
                let position = |id: u8| s.view(id).filter(|v| v.online).map(|v| v.position);
                let live = crate::scene::Live {
                    position: &position,
                    at: s.spray_at,
                    stamp: s.stamp,
                    cover: s.spray_cover.clone(),
                    lidar: None,
                };
                let words = match &s.spraying {
                    Some(doing) => {
                        RichText::new(format!("Spraying  ·  {doing}")).text_style(theme::strong())
                    }
                    None => caption_text(ui, "Live: the arm as its servos read now. The Spray switch at the top starts it."),
                };
                // (The line under the picture has room for two rows of words kept for it,
                // whether it needs them or not: the picture never pushes the window bigger.)
                const UNDER: f32 = 84.0;
                let size = Vec2::new(
                    ui.available_width().max(300.0),
                    (ui.available_height() - UNDER).max(200.0),
                );
                smaller = self.scene.show(ui, &s.config, &live, size, true);
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    self.turn_object_button(ui, s.spray_at);
                    ui.add(egui::Label::new(words).wrap());
                });
            });
        if !open || smaller {
            self.scene_big = false;
        }
    }

    fn health_window(&mut self, ctx: &egui::Context) {
        if !self.show_health {
            return;
        }
        let asked = self.health_kind;
        let Some(report) = self.snapshot.health.clone().filter(|r| r.kind == asked) else {
            // Asked for but not begun yet (or refused: the status line says why).
            if self.health_at.elapsed() > std::time::Duration::from_millis(800) {
                self.show_health = false;
            }
            return;
        };
        let mut close = false;
        let mut again = false;
        let mut by_hand = false;
        let calibration = report.kind == ReportKind::SelfCalibration;
        egui::Window::new("health")
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let p = pal(ui);
                ui.set_width(600.0);
                ui.label(
                    RichText::new(if calibration {
                        "Self-calibration"
                    } else {
                        "Arm check"
                    })
                    .text_style(theme::title())
                    .size(24.0),
                );
                ui.add_space(6.0);
                if report.running {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(if report.checking.is_empty() {
                                "Starting…".to_string()
                            } else if calibration {
                                report.checking.clone()
                            } else {
                                format!("Checking {}. It moves a little.", report.checking)
                            })
                            .size(15.0)
                            .color(p.text2),
                        );
                    });
                    if calibration && report.total > 0 {
                        ui.add_space(6.0);
                        theme::progress(ui, report.done as f32 / report.total as f32, p.accent);
                        ui.label(caption_text(
                            ui,
                            format!(
                                "Joint {} of {}. Keep clear of the arm.",
                                (report.done + 1).min(report.total),
                                report.total
                            ),
                        ));
                    }
                } else if calibration {
                    let needs = report
                        .lines
                        .iter()
                        .filter(|l| l.verdict == Verdict::NeedsYou)
                        .count();
                    let good = report.lines.len() - needs;
                    let summary = match (good, needs) {
                        _ if report.lines.len() < report.total || report.total == 0 => format!(
                            "Stopped before the end. {good} joint{} calibrated in this run.",
                            if good == 1 { "" } else { "s" }
                        ),
                        (_, 0) => "Every joint is calibrated. The arm is at rest and ready to use."
                            .to_string(),
                        (0, n) => format!(
                            "Nothing was stored. {n} joint{} you.",
                            if n == 1 { " needs" } else { "s need" }
                        ),
                        (g, n) => format!(
                            "{g} calibrated. {n} need{} you.",
                            if n == 1 { "s" } else { "" }
                        ),
                    };
                    ui.label(RichText::new(summary).size(16.0).color(p.text2));
                } else {
                    let needs = report
                        .lines
                        .iter()
                        .filter(|l| l.verdict == Verdict::NeedsYou)
                        .count();
                    let fixed = report
                        .lines
                        .iter()
                        .filter(|l| l.verdict == Verdict::Fixed)
                        .count();
                    let summary = match (fixed, needs) {
                        (0, 0) => "Every joint works. Nothing needed repairing.".to_string(),
                        (f, 0) => format!("{f} repaired. Every joint works now."),
                        (0, n) => format!(
                            "{n} need{} you. The rest work.",
                            if n == 1 { "s" } else { "" }
                        ),
                        (f, n) => format!(
                            "{f} repaired. {n} need{} you.",
                            if n == 1 { "s" } else { "" }
                        ),
                    };
                    ui.label(RichText::new(summary).size(16.0).color(p.text2));
                }
                ui.add_space(10.0);
                if calibration && report.running {
                    // Every joint with its bar: the dot starts dead centre, and as the joint is run
                    // each way the bar grows from there.
                    for (index, cal) in self.snapshot.config.servos.iter().enumerate() {
                        let view = self.snapshot.view(cal.id).cloned().unwrap_or_default();
                        let line = report.lines.iter().find(|l| l.id == cal.id);
                        let (word, color) = match line.map(|l| l.verdict) {
                            Some(Verdict::NeedsYou) => ("needs you", p.red),
                            Some(_) => ("calibrated", p.green),
                            None if report.active == Some(cal.id) => ("measuring", p.accent),
                            None => ("waiting", p.text3),
                        };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().interact_size.y = 30.0;
                            let (dot, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                            let done = matches!(line.map(|l| l.verdict), Some(Verdict::Good) | Some(Verdict::Fixed));
                            ui.painter().circle_filled(dot.center(), 10.0, if done { p.green } else { p.surface3 });
                            if done {
                                ui.painter().text(dot.center(), egui::Align2::CENTER_CENTER, "✓", egui::FontId::proportional(13.0), Color32::WHITE);
                            }
                            ui.allocate_ui_with_layout(Vec2::new(300.0, 30.0), Layout::left_to_right(Align::Center), |ui| {
                                ui.set_min_width(300.0);
                                ui.add(egui::Label::new(RichText::new(Self::plain_joint(&cal.name, index)).size(14.0)).truncate());
                            });
                            let (bar, _) = ui.allocate_exact_size(Vec2::new(150.0, 10.0), egui::Sense::hover());
                            Self::paint_cal_bar(ui, bar, view.bar, color);
                            ui.label(RichText::new(word).size(13.0).color(color));
                        });
                    }
                    ui.add_space(4.0);
                    ui.label(caption_text(ui, "The middle mark is where each joint rests. It is run one way, back, and the other way."));
                }
                let max_h = ctx.screen_rect().height() - 260.0;
                egui::ScrollArea::vertical()
                    .max_height(max_h)
                    .show(ui, |ui| {
                        // While a self-calibration runs, the bars above say it all; the details
                        // are listed when it is over.
                        let listed: &[HealthLine] = if calibration && report.running {
                            &[]
                        } else {
                            &report.lines
                        };
                        for line in listed {
                            theme::inset(ui).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().interact_size.y = 22.0;
                                ui.horizontal(|ui| {
                                    let (word, color) = match line.verdict {
                                        Verdict::Good if calibration => ("Calibrated", p.green),
                                        Verdict::Good => ("Works", p.green),
                                        Verdict::Fixed => ("Repaired", p.accent),
                                        Verdict::NeedsYou => ("Needs you", p.red),
                                    };
                                    theme::pill(ui, word, color);
                                    ui.label(RichText::new(&line.name).text_style(theme::strong()));
                                });
                                if line.verdict != Verdict::Good || calibration {
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(format!("It {}", line.text))
                                            .size(14.0)
                                            .color(p.text2),
                                    );
                                }
                            });
                            ui.add_space(6.0);
                        }
                    });
                ui.add_space(12.0);
                let row = Vec2::new(ui.available_width(), theme::CONTROL_H);
                ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                    if Self::accent_button(ui, "Close", !report.running).clicked() {
                        close = true;
                    }
                    let needs_hand = calibration
                        && !report.running
                        && self.snapshot.config.servos.iter().any(|c| !c.calibrated);
                    if needs_hand
                        && theme::button(ui, "Do the rest by hand")
                            .on_hover_text("The calibrated joints stay as they are; the others are let go for you to move.")
                            .clicked()
                    {
                        by_hand = true;
                    }
                    if !report.running
                        && theme::button(
                            ui,
                            if calibration {
                                "Run it again"
                            } else {
                                "Check again"
                            },
                        )
                        .clicked()
                    {
                        again = true;
                    }
                    if report.running {
                        ui.label(caption_text(ui, "Space stops it."));
                    }
                });
            });
        if ctx.input(|i| i.key_pressed(Key::Escape)) && !report.running {
            close = true;
        }
        if by_hand {
            self.show_health = false;
            self.wizard_missing_only = true;
            self.wizard = Some(Wizard::Intro);
        } else if again && calibration {
            // Through the same question as the first time: the arm is about to move by itself again.
            self.show_health = false;
            self.confirm = Some(Confirm::SelfCalibrate);
        } else if again {
            self.health_at = std::time::Instant::now();
            self.send(Command::Doctor(None));
        }
        if close {
            self.show_health = false;
        }
    }

    /// What needs a person, said once at the top of the cards, with the one button that deals with it.
    fn attention(&mut self, ui: &mut Ui, s: &Shared) {
        let p = pal(ui);
        let mut faults: Vec<String> = Vec::new();
        for cal in &s.config.servos {
            let view = s.view(cal.id).cloned().unwrap_or_default();
            if !view.online {
                faults.push(format!("{} is not answering", cal.name));
            } else if view.error != 0 {
                faults.push(format!("{} reports a fault", cal.name));
            }
        }
        let uncalibrated = s.config.servos.iter().filter(|c| !c.calibrated).count();
        if faults.is_empty() && uncalibrated == 0 {
            return;
        }
        theme::inset(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !faults.is_empty() {
                ui.horizontal(|ui| {
                    theme::pill(ui, "Needs a look", p.red);
                    let row = Vec2::new(ui.available_width(), theme::CONTROL_H);
                    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                        if Self::accent_button(ui, "Check & fix", !s.estop).clicked() {
                            self.confirm = Some(Confirm::Doctor);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(faults.join(" · ")).size(15.0))
                                    .truncate(),
                            );
                        });
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    theme::pill(ui, "Not calibrated", p.orange);
                    let row = Vec2::new(ui.available_width(), theme::CONTROL_H);
                    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                        if Self::accent_button(ui, "Calibrate", s.connected)
                            .on_hover_text("Opens the Calibrate tab: automatically, or by hand.")
                            .clicked()
                        {
                            self.tab = Tab::Calibrate;
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let text = if uncalibrated == s.config.servos.len() {
                                "The arm does not know its joints yet.".to_string()
                            } else {
                                format!(
                                    "{uncalibrated} joint{} not calibrated yet.",
                                    if uncalibrated == 1 { " is" } else { "s are" }
                                )
                            };
                            ui.add(egui::Label::new(RichText::new(text).size(15.0)).truncate());
                        });
                    });
                });
            }
        });
        ui.add_space(GUTTER);
    }

    fn calibrate_tab(&mut self, ui: &mut Ui) {
        let s = self.snapshot.clone();
        let p = pal(ui);
        let total = s.config.servos.len();
        let done_count = s.config.servos.iter().filter(|c| c.calibrated).count();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Calibration").text_style(TextStyle::Heading));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{done_count} of {total} done")).color(
                        if done_count == total && total > 0 {
                            p.green
                        } else {
                            p.text2
                        },
                    ),
                );
            });
        });
        theme::progress(
            ui,
            if total == 0 {
                0.0
            } else {
                done_count as f32 / total as f32
            },
            p.green,
        );
        ui.add_space(12.0);
        theme::inset(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let ready = s.connected && !s.config.servos.is_empty();
            let some_done = done_count > 0 && done_count < total;
            ui.label(RichText::new("Automatically").text_style(theme::strong()));
            ui.label(caption_text(
                ui,
                "The arm does it: from rest, each joint runs slowly to both its ends and comes back. Needs clear space all round. A joint that meets the table or the arm itself before its real end is left for you to do by hand.",
            ));
            ui.add_space(6.0);
            let go = egui::Button::new(
                RichText::new("Self-calibrate")
                    .color(Color32::WHITE)
                    .size(16.0)
                    .family(theme::semibold()),
            )
            .fill(p.accent)
            .rounding(Rounding::same(theme::RADIUS))
            .min_size(Vec2::new(200.0, 44.0));
            if ui
                .add_enabled(ready && !s.estop, go)
                .on_disabled_hover_text(if s.estop {
                    "Clear the stop first (Enter)."
                } else {
                    "Connect the arm first."
                })
                .clicked()
            {
                self.confirm = Some(Confirm::SelfCalibrate);
            }
            ui.add_space(14.0);
            ui.separator();
            ui.add_space(8.0);
            ui.label(RichText::new("By hand").text_style(theme::strong()));
            ui.label(caption_text(
                ui,
                "You move each joint to both its ends and the program measures. Two minutes, nothing moves by itself, and it always works.",
            ));
            ui.add_space(6.0);
            ui.vertical(|ui| {
                if ui
                    .add_enabled(
                        ready,
                        egui::Button::new(RichText::new("Calibrate by hand").size(15.0))
                            .rounding(Rounding::same(theme::RADIUS))
                            .min_size(Vec2::new(200.0, 40.0)),
                    )
                    .on_disabled_hover_text("Connect the arm first.")
                    .clicked()
                {
                    self.wizard_missing_only = false;
                    self.wizard = Some(Wizard::Intro);
                }
                if some_done {
                    ui.add_space(6.0);
                }
                if some_done
                    && theme::small(ui, "Only the ones not done")
                        .on_hover_text("Leaves the calibrated joints as they are and holding.")
                        .clicked()
                {
                    self.wizard_missing_only = true;
                    self.wizard = Some(Wizard::Intro);
                }
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            // The detailed steps are for redoing a single joint; out of the way until asked for.
            if theme::small(
                ui,
                if self.joint_steps_open {
                    "Hide the single-joint steps"
                } else {
                    "One joint at a time…"
                },
            )
            .on_hover_text("Redo one joint by itself: its zero, its travel, its direction.")
            .clicked()
            {
                self.joint_steps_open = !self.joint_steps_open;
            }
            if done_count > 0
                && theme::small(ui, "Export for LeRobot")
                    .on_hover_text("Write this calibration in LeRobot's format (so101_follower), so the same arm can be driven by LeRobot without calibrating it again there. The log says where the file is and where LeRobot looks for it.")
                    .clicked()
            {
                self.send(Command::ExportLeRobot);
            }
        });
        if !self.joint_steps_open {
            return;
        }
        ui.add_space(8.0);

        let Some(cal) = s.config.servos.get(self.selected).cloned() else {
            ui.label(secondary(ui, "Click a card to calibrate that joint."));
            return;
        };
        let view = s.view(cal.id).cloned().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(&cal.name)
                        .text_style(theme::title())
                        .size(20.0),
                )
                .truncate(),
            );
            ui.label(caption_text(ui, format!("ID {}", cal.id)));
        });
        ui.label(caption_text(
            ui,
            "Click another card, or press Tab, to switch joint.",
        ));
        ui.add_space(8.0);

        let zero_done = cal.zero_offset.is_some();
        let zero_changed =
            matches!((view.register_offset, cal.zero_offset), (Some(r), Some(z)) if r != z);
        if zero_changed {
            theme::inset(ui).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    theme::pill(ui, "Zero changed", p.orange);
                    ui.label(
                        RichText::new("Something else re-zeroed this servo. Do step 1 again.")
                            .color(p.text2),
                    );
                });
            });
            ui.add_space(8.0);
        }
        let step1 = zero_done && !zero_changed;
        let step2 = cal.calibrated;
        let sweeping = view.sweep.is_some();

        theme::inset(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.step_header(ui, 1, "Set the zero", step1, !step1);
            ui.label(secondary(
                ui,
                "Let go, move the joint by hand to its 0° pose, then Set zero.",
            ));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if view.torque {
                    if theme::button(ui, "Let go")
                        .on_hover_text("Power off: the joint moves by hand. Support the arm first.")
                        .clicked()
                    {
                        self.send(Command::Torque {
                            id: cal.id,
                            on: false,
                        });
                    }
                } else {
                    theme::pill(ui, "Free to move", p.green);
                }
                if Self::accent_button(ui, "Set zero", view.online)
                    .on_hover_text("Writes the servo's own zero; read back to check.")
                    .clicked()
                {
                    self.send(Command::SetZero(cal.id));
                }
                ui.label(
                    RichText::new(format!("{:.1}°", cal.degrees_of(view.position)))
                        .monospace()
                        .color(p.text2),
                );
            });
        });
        ui.add_space(10.0);

        theme::inset(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.step_header(ui, 2, "Measure the travel", step2, step1 && !step2);
            ui.label(secondary(
                ui,
                "Start, move the joint slowly from one end stop to the other, then Save.",
            ));
            ui.add_space(6.0);
            let mut free_now = *self
                .free_rotation_edit
                .entry(cal.id)
                .or_insert(cal.free_rotation);
            ui.horizontal(|ui| {
                if !sweeping {
                    if Self::accent_button(ui, "Start", view.online)
                        .on_hover_text(
                            "Lets go of this joint so you can move it by hand. Support the arm.",
                        )
                        .clicked()
                    {
                        self.send(Command::Sweep {
                            id: cal.id,
                            on: true,
                        });
                    }
                } else {
                    theme::pill(ui, "Measuring — move it end to end", p.accent);
                    if theme::small(ui, "Cancel").clicked() {
                        self.send(Command::Sweep {
                            id: cal.id,
                            on: false,
                        });
                    }
                }
                if let Some((lo, hi)) = view.sweep {
                    let a = cal.degrees_of(lo).min(cal.degrees_of(hi));
                    let b = cal.degrees_of(lo).max(cal.degrees_of(hi));
                    ui.label(
                        RichText::new(format!("{a:.0}° to {b:.0}°"))
                            .monospace()
                            .color(p.text2),
                    );
                }
            });
            theme::toggle(ui, &mut free_now, "No end stops (turns all the way round)")
                .on_hover_text("A wrist roll: the whole turn is allowed.");
            self.free_rotation_edit.insert(cal.id, free_now);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        sweeping || free_now,
                        egui::Button::new("Save travel")
                            .min_size(Vec2::new(110.0, theme::CONTROL_H)),
                    )
                    .on_hover_text("Limits go into the servo, 2° inside each end.")
                    .clicked()
                {
                    let (lo, hi) = view.sweep.unwrap_or((0, POSITION_MAX));
                    self.send(Command::SaveLimits {
                        id: cal.id,
                        min_counts: lo,
                        max_counts: hi,
                        free_rotation: free_now,
                    });
                }
                let (a, b) = cal.travel_degrees();
                ui.label(caption_text(
                    ui,
                    if cal.calibrated {
                        if cal.free_rotation {
                            "saved: full turn".to_string()
                        } else {
                            format!("saved: {a:.0}° to {b:.0}°")
                        }
                    } else {
                        "not saved yet".to_string()
                    },
                ));
            });
        });
        ui.add_space(10.0);

        theme::inset(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.step_header(ui, 3, "Check the direction", false, step2);
            ui.label(secondary(
                ui,
                "Nudge moves it 5° and back. Wrong way for +? Switch on Reversed.",
            ));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        view.online,
                        egui::Button::new("Nudge").min_size(Vec2::new(110.0, theme::CONTROL_H)),
                    )
                    .clicked()
                {
                    self.send(Command::Nudge(cal.id));
                }
                let mut inverted = cal.inverted;
                if theme::toggle(ui, &mut inverted, "Reversed")
                    .on_hover_text("Flips the readout and the keys. The servo is not changed.")
                    .changed()
                {
                    let mut config = s.config.clone();
                    if let Some(c) = config.find_mut(cal.id) {
                        c.inverted = inverted;
                    }
                    self.save_config(config);
                }
            });
        });
        theme::gap(ui);

        egui::CollapsingHeader::new(RichText::new("More").text_style(theme::strong()))
            .default_open(false)
            .show(ui, |ui| {
                if let Some(reg) = view.register_offset {
                    ui.label(caption_text(
                        ui,
                        format!(
                            "In the servo: offset {reg}, limits {}",
                            view.register_limits
                                .map(|(a, b)| format!("{a}–{b}"))
                                .unwrap_or_default()
                        ),
                    ));
                }
                ui.add_space(4.0);
                if theme::danger(ui, "Clear this joint's calibration").clicked() {
                    self.confirm = Some(Confirm::ClearCalibration(cal.id, cal.name.clone()));
                }
            });
    }

    /// The button that turns the object. With the spray off it turns the object in the picture
    /// a quarter of the way round, to look at each face. With the spray waiting for the object
    /// to be turned by hand, or for the next one to be brought, it tells the arm that it has
    /// been. While the spray is doing anything else, the object is where the spray has it.
    fn turn_object_button(&mut self, ui: &mut Ui, at: Option<crate::controller::SprayAt>) {
        let wants = at.is_some_and(|at| at.wants_turn);
        let next = at.is_some_and(|at| at.wants_turn && at.moving);
        let clicked = ui
            .add_enabled_ui(at.is_none() || wants, |ui| {
                if next {
                    theme::primary(ui, "Next object")
                } else if wants {
                    theme::primary(ui, "Turn object")
                } else {
                    theme::small(ui, "Turn object")
                }
                .on_hover_text(if next {
                    "This object is done and the arm is at rest. Take it away, bring the next one in front of the arm with its front towards it, then press this."
                } else if wants {
                    "The arm is standing clear and waiting. Turn the object a quarter of the way round, then press this: the arm goes on with the face that now faces it."
                } else {
                    "Turn the object in the picture a quarter of the way round, to look at each of its faces: front, left side, back, right side."
                })
                .on_disabled_hover_text("While the spray is on, the object is turned between faces and the next one brought as part of the loop, and the arm waits while they move.")
                .clicked()
            })
            .inner;
        if clicked {
            if wants {
                self.send(Command::SprayTurned);
            } else {
                self.scene.turn_object();
            }
        }
    }

    /// How closely the tool keeps to its mark on each face: this loop so far, and the last loop.
    fn spray_numbers(ui: &mut Ui, stats: Option<&crate::controller::SprayStats>) {
        let p = pal(ui);
        let Some(stats) = stats else {
            ui.label(caption_text(
                ui,
                "While it sprays: how far the tool is from where it is asked to be (by the arm's model, from what the servos read), and how many times a joint steps back when it should be going on.",
            ));
            return;
        };
        // A row a place, a column a loop: this one so far, and the last one whole.
        let mut loops: Vec<(
            String,
            &[crate::controller::PlaceStats; crate::controller::PLACES],
        )> = vec![(format!("Object {}", stats.loop_no), &stats.now)];
        if let Some((n, last)) = &stats.last {
            loops.push((format!("Object {n}"), last));
        }
        egui::Grid::new("spray_numbers")
            .num_columns(1 + loops.len())
            .spacing(Vec2::new(16.0, 4.0))
            .show(ui, |ui| {
                ui.label(secondary(ui, ""));
                for (name, _) in &loops {
                    ui.label(secondary(ui, name));
                }
                ui.end_row();
                for (k, place) in ["Front", "Left side", "Back", "Right side"]
                    .into_iter()
                    .enumerate()
                {
                    ui.label(secondary(ui, place));
                    for (_, places) in &loops {
                        let s = places[k];
                        if s.samples == 0 {
                            ui.label(caption_text(ui, "–"));
                        } else {
                            ui.label(
                                RichText::new(format!(
                                    "{:.1} / {:.1} mm · {}",
                                    s.mean_mm, s.worst_mm, s.stutters
                                ))
                                .color(
                                    if s.worst_mm > 10.0 || s.stutters > 20 {
                                        p.orange
                                    } else {
                                        p.text
                                    },
                                ),
                            );
                        }
                    }
                    ui.end_row();
                }
            });
        ui.label(caption_text(
            ui,
            "How far the tool was from its mark, on the average / at the worst, and how many times a joint stepped back (stutters).",
        ));
        // Steadiness: is it shaking? By the joints' own readings.
        {
            use crate::controller::{ROUGH_SHAKING, ROUGH_STEADY};
            let (now, last) = (stats.rough, stats.rough_last.unwrap_or([0.0; 2]));
            let across = if now[0] > 0.0 { now[0] } else { last[0] };
            let upright = if now[1] > 0.0 { now[1] } else { last[1] };
            if across > 0.0 || upright > 0.0 {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(secondary(ui, "Steadiness"));
                    if across > 0.0 {
                        let (word, colour) = if across < ROUGH_STEADY {
                            ("Steady", p.green)
                        } else if across < ROUGH_SHAKING {
                            ("Rough", p.orange)
                        } else {
                            ("Shaking", p.red)
                        };
                        theme::pill(ui, word, colour);
                    }
                    ui.label(format!(
                        "{across:.1}°/s across · {upright:.1}°/s up and down"
                    ));
                });
                ui.label(caption_text(
                    ui,
                    "How far the joints are thrown over the speed they are asked for, on the average. On the strokes across, under 1.75 is steady and 2.2 or more is shaking: the arm's own recordings read 0.5 to 1.1 on the runs that were let go on and 2.4 to 3.0 on the two that were switched off for shaking. Strokes that read as shaking are given more time on the next object, by themselves.",
                ));
                if stats.steadied < 0.995 {
                    ui.label(
                        RichText::new(format!(
                            "The strokes across are given {:.0}% of their pace, because they read as shaking.",
                            stats.steadied * 100.0
                        ))
                        .color(p.orange),
                    );
                }
            }
            if stats.supply_low > 0.5 {
                ui.label(caption_text(
                    ui,
                    format!(
                        "The servos' supply has read {:.1} V at its lowest on this object.",
                        stats.supply_low
                    ),
                ));
            }
        }
        // An arm that is run under the pace it is set to: said, with why.
        let [across, upright, between] = stats.keeps.map(|k| (k * 100.0).round() as i32);
        if across.min(upright).min(between) < 97 {
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "This arm is run at {upright}% of this pace up and down, {across}% across and {between}% between faces: what it keeps up with."
                ))
                .color(p.orange),
            );
            ui.label(caption_text(
                ui,
                "Its servos read less than the supply they should have, so they have less speed and much less strength. Sent faster than it can go, an arm falls behind and jolts; sent at what it keeps up with, it makes the same strokes smoothly. With a supply that holds its voltage it goes at the full pace by itself.",
            ));
        }
    }

    /// How the Spray switch sprays: the object, and the strokes each of its faces gets.
    fn spray_tab(&mut self, ui: &mut Ui) {
        let s = self.snapshot.clone();
        let p = pal(ui);
        let area = s.config.spray.clone();
        let spraying = s.spraying.is_some();

        // The loop as a picture: the arm, the object and the strokes, live, to be turned about.
        theme::inset(ui)
            .inner_margin(egui::Margin::same(8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if self.scene_big {
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(caption_text(ui, "The picture is in its own window."));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::small(ui, "Put it back here").clicked() {
                                self.scene_big = false;
                            }
                        });
                    });
                } else if self.picture_out && !self.picture_wanted {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(6.0);
                        theme::pill(ui, "Picture off", p.orange);
                        ui.label(secondary(
                            ui,
                            "This computer takes long to draw the picture, so it is left out: the arm, the meter and everything else work the same.",
                        ));
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        if theme::button(ui, "Show it all the same").clicked() {
                            self.picture_wanted = true;
                            self.picture_out = false;
                        }
                    });
                } else {
                    let position = |id: u8| s.view(id).filter(|v| v.online).map(|v| v.position);
                    let size = Vec2::new(ui.available_width(), 330.0);
                    let live = crate::scene::Live {
                        position: &position,
                        at: s.spray_at,
                        stamp: s.stamp,
                        cover: s.spray_cover.clone(),
                        lidar: None,
                    };
                    if self.scene.show(ui, &s.config, &live, size, false) {
                        self.scene_big = true;
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    match &s.spraying {
                        Some(doing) => {
                            // (What state it is in is the dot's to say; the words are
                            // read, in the ink of all words.)
                            ui.horizontal_wrapped(|ui| {
                                theme::pill(ui, "Spraying", p.green);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(doing).text_style(theme::strong()),
                                    )
                                    .wrap(),
                                );
                            });
                        }
                        None => {
                            ui.label(caption_text(ui, "Drag to turn · wheel to zoom · double-click to reset"))
                                .on_hover_text("The arm is drawn from what its servos read, every frame. Shift-drag slides the view.");
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    let mut trail = self.scene.trail_on;
                    theme::toggle(ui, &mut trail, "Show the tool's path")
                        .on_hover_text("A fading line behind the tool, where it really went over the last few seconds: green where it kept within 5 mm of its mark, yellow within 12, red beyond.");
                    self.scene.set_trail(trail);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(6.0);
                        self.turn_object_button(ui, s.spray_at);
                    });
                });
                ui.add_space(2.0);
            });
        ui.add_space(10.0);

        self.forecast_group(ui, &s);
        self.painted_group(ui, &s);
        theme::group(ui, "Production", |ui| {
            let made = s.production;
            if made.objects == 0 {
                ui.label(caption_text(
                    ui,
                    "Every object the spray finishes is counted here and written as a line to production.csv, beside the settings: when, how long it took, how much of it is painted and how steady the arm was.",
                ));
            } else {
                ui.label(format!(
                    "{} object{} since the program was started · {} painted all over · {:.0} s each on the average",
                    made.objects,
                    if made.objects == 1 { "" } else { "s" },
                    made.all_over,
                    made.seconds / made.objects as f32
                ));
                ui.label(caption_text(
                    ui,
                    format!(
                        "Each is a line in {}.",
                        ArmConfig::folder().join("production.csv").display()
                    ),
                ));
            }
        });
        ui.add_space(10.0);
        if self.locked {
            return;
        }

        // The object: what is hung in front of the arm, and how it is turned.
        let object = (
            area.wide_cm,
            area.tall_cm,
            area.thick_cm,
            area.turn_s,
            area.turn_by_hand,
            area.turn_clockwise,
            area.line_s,
        );
        let (
            mut wide_cm,
            mut tall_cm,
            mut thick_cm,
            mut turn_s,
            mut turn_by_hand,
            mut turn_clockwise,
            mut line_s,
        ) = object;
        let hangs = self.scene.board();
        let mut placed = area.placed;
        let mut teach = false;
        theme::group(ui, "Object", |ui| {
            ui.add_enabled_ui(!spraying, |ui| {
                use crate::controller::{LINE_S, TALL_M, THICK_M, TURN_S, WIDE_M};
                let size_row = |ui: &mut Ui, label: &str, value: &mut f32, range: (f32, f32), hint: &str| {
                    theme::form_row(ui, label, |ui| {
                        ui.add_sized(
                            [84.0, theme::SMALL_H],
                            egui::DragValue::new(value)
                                .speed(0.1)
                                .range(range.0 * 100.0..=range.1 * 100.0)
                                .fixed_decimals(1)
                                .suffix(" cm"),
                        )
                        .on_hover_text(hint);
                    });
                };
                size_row(ui, "Width", &mut wide_cm, WIDE_M, "How wide the object is: its front and its back. Drag, or double-click to type.");
                size_row(ui, "Height", &mut tall_cm, TALL_M, "How tall the object is. If the arm cannot paint that much height at this width, it paints the middle of it and says so in the log.");
                size_row(ui, "Thickness", &mut thick_cm, THICK_M, "How thick the object is: its two sides. A thin side gets no strokes across, only as many up and down as its width calls for, so no paint is sprayed past it.");
                theme::form_row(ui, "Position", |ui| {
                    if let Some(i) = theme::segmented(
                        ui,
                        "spray_placed",
                        usize::from(placed),
                        &["Automatic", "Shown"],
                        &[
                            "The program hangs the object where this arm reaches it best, and says in the log how far out and how high that is: hang the real one there.",
                            "The object is painted where you showed the arm it hangs (Set from the tool).",
                        ],
                    ) {
                        placed = i == 1;
                    }
                });
                theme::form_row(ui, "", |ui| {
                    if theme::small(ui, "Set from the tool")
                        .on_hover_text("Calibrates the arm to the object. Drive the arm (keys, or by hand with the joints let go and held again) until the tip of the tool touches the middle of the object's front face, then click this. The arm then knows how far out the object is, how high, and which way the base faces it, and paints exactly that area.")
                        .clicked()
                    {
                        teach = true;
                    }
                });
                if let Some(board) = hangs {
                    ui.label(caption_text(
                        ui,
                        format!(
                            "It hangs {:.1} cm out from the base, from {:.1} to {:.1} cm above the arm's foot.",
                            board.centre * 100.0,
                            board.bottom() * 100.0,
                            board.top() * 100.0
                        ),
                    ));
                    ui.add_space(4.0);
                }
                theme::form_row(ui, "Moved", |ui| {
                    if let Some(i) = theme::segmented(
                        ui,
                        "spray_turned",
                        usize::from(turn_by_hand),
                        &["By itself", "By hand"],
                        &[
                            "The object turns a quarter of the way round between faces, and the conveyor brings the next object, in the times set below. The arm stands clear and waits that long.",
                            "You turn the object and bring the next one. The arm stands clear and waits until you press the button under the picture, however long that is.",
                        ],
                    ) {
                        turn_by_hand = i == 1;
                    }
                });
                let extra: Vec<(u8, String)> = s
                    .config
                    .servos
                    .iter()
                    .skip(6)
                    .map(|c| (c.id, c.name.clone()))
                    .collect();
                if !extra.is_empty() || area.turntable.is_some() {
                    theme::form_row(ui, "Turntable", |ui| {
                        let shown = match area.turntable {
                            Some(id) => extra
                                .iter()
                                .find(|e| e.0 == id)
                                .map(|e| e.1.clone())
                                .unwrap_or(format!("ID {id}")),
                            None => "None".to_string(),
                        };
                        egui::ComboBox::from_id_salt("spray_turntable")
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                if ui.selectable_label(area.turntable.is_none(), "None").clicked() {
                                    self.send(Command::SprayTurntable(None));
                                }
                                for (id, name) in &extra {
                                    if ui
                                        .selectable_label(area.turntable == Some(*id), name)
                                        .clicked()
                                    {
                                        self.send(Command::SprayTurntable(Some(*id)));
                                    }
                                }
                            })
                            .response
                            .on_hover_text("A motor on the arm's own bus that turns the object: a joint beyond the arm's six. It is turned a quarter of a turn each time the object is, in the time a turn takes, and back to its first place for the next object.");
                    });
                }
                ui.add_enabled_ui(!turn_by_hand, |ui| {
                    theme::form_row(ui, "A turn takes", |ui| {
                        ui.add_sized(
                            [84.0, theme::SMALL_H],
                            egui::DragValue::new(&mut turn_s)
                                .speed(0.1)
                                .range(TURN_S.0..=TURN_S.1)
                                .fixed_decimals(1)
                                .suffix(" s"),
                        )
                        .on_hover_text("How long the object takes to turn a quarter of the way round. The arm waits this long, standing clear, before it paints the next face.");
                    });
                    theme::form_row(ui, "Next object", |ui| {
                        ui.add_sized(
                            [84.0, theme::SMALL_H],
                            egui::DragValue::new(&mut line_s)
                                .speed(0.1)
                                .range(LINE_S.0..=LINE_S.1)
                                .fixed_decimals(1)
                                .suffix(" s"),
                        )
                        .on_hover_text("How long the conveyor takes to carry a finished object out and the next one in. The arm waits this long at rest: it does not start on an object that is not there yet.");
                    });
                });
                theme::form_row(ui, "Turns", |ui| {
                    if let Some(i) = theme::segmented(
                        ui,
                        "spray_turns",
                        usize::from(!turn_clockwise),
                        &["Clockwise", "Anticlockwise"],
                        &[
                            "Seen from above, the object turns clockwise: its front swings to the arm's left, and the side that was on the arm's right (the object's own left) comes round to face the arm.",
                            "Seen from above, the object turns anticlockwise: its front swings to the arm's right, and the side that was on the arm's left comes round to face the arm.",
                        ],
                    ) {
                        turn_clockwise = i == 0;
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(caption_text(ui, "Front, then a quarter turn: left side, back, right side, and round to the front again. Then the conveyor carries it out and brings the next of the five on the line. The arm waits while anything moves."));
        });
        if (
            wide_cm,
            tall_cm,
            thick_cm,
            turn_s,
            turn_by_hand,
            turn_clockwise,
            line_s,
        ) != object
        {
            self.send(Command::SprayObject {
                wide_cm,
                tall_cm,
                thick_cm,
                turn_s,
                turn_by_hand,
                turn_clockwise,
                line_s,
            });
        }
        if teach {
            self.send(Command::SprayTeach);
        } else if placed != area.placed {
            self.send(Command::SprayPlaced(placed));
        }

        let before = (
            area.strokes,
            area.speed,
            area.coats,
            area.swap_sides,
            area.swap_updown,
            area.pan_from,
            area.pan_to,
            area.roll_left,
            area.roll_right,
            area.grip_open,
        );
        let (
            mut strokes,
            mut speed,
            mut coats,
            mut swap_sides,
            mut swap_updown,
            mut pan_from,
            mut pan_to,
            mut roll_left,
            mut roll_right,
            mut grip_open,
        ) = before;
        // Where the fifth and the sixth joint (the wrist's roll and the gripper) are now, as
        // their cards show it.
        let stands_at = |index: usize| -> Option<f32> {
            let id = *s.config.ids().get(index)?;
            let cal = s.config.find(id)?;
            let view = s.view(id).filter(|v| v.online)?;
            Some((cal.degrees_of(view.position) * 10.0).round() / 10.0)
        };
        theme::group(ui, "Pattern", |ui| {
            ui.add_enabled_ui(!spraying, |ui| {
                theme::form_row(ui, "Coats", |ui| {
                    if let Some(i) = theme::segmented(
                        ui,
                        "spray_cross",
                        usize::from(area.cross),
                        &["One", "Two, crossed"],
                        &[
                            "One coat, the quick way: each wide face gets its strokes across and no more, each thin side one stroke down its middle. The tool is held as far off as makes its spray as wide as the strokes are apart, and the gripper opens and shuts on the way to a face and away from it.",
                            "Two coats, crossed: strokes across each wide face and then as many up and down it, the tool held 6 cm off, the gripper opened and shut with the arm standing. Slower by half again and more; the loop as it was before beta.52.",
                        ],
                    ) {
                        self.send(Command::SprayCross(i == 1));
                    }
                });
                theme::form_row(ui, "Strokes", |ui| {
                    if theme::small(ui, "−").clicked() && strokes > 1 {
                        strokes -= 1;
                    }
                    ui.add_sized(
                        [34.0, theme::SMALL_H],
                        egui::Label::new(RichText::new(format!("{strokes}")).text_style(theme::strong())),
                    );
                    if theme::small(ui, "+").clicked() && strokes < crate::controller::MOST_STROKES {
                        strokes += 1;
                    }
                    ui.label(caption_text(ui, if area.cross { "each way" } else { "across" }))
                        .on_hover_text("On the front and the back: so many strokes across, then as many up and down. The narrow sides get as many up and down as their width calls for at the same spacing, and none across.");
                });
                theme::form_row(ui, "Speed", |ui| {
                    if let Some(i) = theme::segmented(
                        ui,
                        "spray_speed",
                        speed.min(2),
                        &["Slow", "Medium", "Fast"],
                        &[
                            "14 cm a second over the work, and the gentlest with the joints.",
                            "25 cm a second over the work: the pace of a steady hand.",
                            "40 cm a second over the work, the joints driven hard. Less smooth than Medium.",
                        ],
                    ) {
                        speed = i;
                    }
                });
                theme::form_row(ui, "Objects", |ui| {
                    const COUNTS: [u32; 4] = [0, 1, 5, 10];
                    let chosen = COUNTS
                        .iter()
                        .rposition(|n| *n <= coats)
                        .unwrap_or(0);
                    if let Some(i) = theme::segmented(
                        ui,
                        "spray_coats",
                        chosen,
                        &["Until off", "1", "5", "10"],
                        &[
                            "Object after object until the Spray switch is clicked off.",
                            "One object, ending at rest; the switch then goes off by itself.",
                            "Five objects: once round the conveyor, every object on it painted once. Then the switch goes off by itself.",
                            "Ten objects: twice round the conveyor, a second coat on every object. Then the switch goes off by itself.",
                        ],
                    ) {
                        coats = COUNTS[i];
                    }
                });
            });
            // How far off the tool is held, and how wide its spray is there: with one coat
            // that follows from the strokes.
            let mut set = area.clone();
            set.strokes = strokes;
            let off = crate::controller::standoff_of(&set);
            let band = 2.0 * off * crate::controller::SPRAY_DEG.to_radians().tan();
            ui.add(
                egui::Label::new(caption_text(
                    ui,
                    if area.cross {
                        format!(
                            "The tool is held {:.0} cm off the face; its spray is about {:.0} cm wide there.",
                            off * 100.0,
                            band * 100.0
                        )
                    } else {
{
                        // The fewest strokes whose bands, from as far off as the tool is
                        // ever held, still meet over a face this tall.
                        let widest = 2.0 * 0.18 * crate::controller::SPRAY_DEG.to_radians().tan() / 1.07;
                        let fewest = (((tall_cm / 100.0 - 0.03) / widest - 0.02).ceil().max(1.0)
                            as usize)
                            + 1;
                        format!(
                            "The tool is held {:.0} cm off the face, where its spray is {:.0} cm wide: fewer strokes are painted from further off, in wider bands. {} is the fewest that cover a face {:.0} cm tall.",
                            off * 100.0,
                            band * 100.0,
                            match fewest {
                                2 => "Two".to_string(),
                                3 => "Three".to_string(),
                                4 => "Four".to_string(),
                                n => n.to_string(),
                            },
                            tall_cm
                        )
                    }
                    },
                ))
                .wrap(),
            );
            if spraying {
                ui.add_space(4.0);
                ui.label(caption_text(ui, "Switch Spray off to change the pattern."));
            }
        });
        theme::group(ui, "Base and hand", |ui| {
            ui.add_enabled_ui(!spraying, |ui| {
                let hand_row = |ui: &mut Ui, label: &str, value: &mut f32, index: usize, hint: &str| {
                    theme::form_row(ui, label, |ui| {
                        ui.add_sized(
                            [84.0, theme::SMALL_H],
                            egui::DragValue::new(value)
                                .speed(0.5)
                                .range(-180.0..=180.0)
                                .fixed_decimals(1)
                                .suffix("°"),
                        )
                        .on_hover_text(hint);
                        if theme::small(ui, "Use current")
                            .on_hover_text("Take the angle the joint's card shows at this moment.")
                            .clicked()
                        {
                            if let Some(now) = stands_at(index) {
                                *value = now;
                            }
                        }
                    });
                };
                // (The base faces the object half way between the two angles kept for it:
                // they are set to the one angle here.)
                let mut faces = ((pan_from + pan_to) / 2.0 * 10.0).round() / 10.0;
                let faced = faces;
                hand_row(ui, "Base faces", &mut faces, 0, "Which way the base is turned when the arm faces the object squarely, as its card shows it. Turn the base until the tool points straight at the middle of the object, then click Use current.");
                if faces != faced {
                    (pan_from, pan_to) = (faces, faces);
                }
                hand_row(ui, "Gripper open", &mut grip_open, 5, "Where the gripper is while the arm sprays, as its card shows it. It is shut (where it rests) the rest of the time.");
                hand_row(ui, "Roll, left side", &mut roll_left, 4, "Where the wrist's roll is turned to while the left side is painted, as its card shows it.");
                hand_row(ui, "Roll, right side", &mut roll_right, 4, "Where the wrist's roll is turned to while the right side is painted, as its card shows it.");
            });
        });
        theme::group(ui, "If it goes the wrong way", |ui| {
            ui.add_enabled_ui(!spraying, |ui| {
                theme::toggle(ui, &mut swap_sides, "It starts at the top right, not the top left")
                    .on_hover_text("Each face is painted from its top-left corner as the arm sees it. If your arm starts at the top right, its base servo counts the other way: switch this on.");
                ui.add_space(6.0);
                theme::toggle(ui, &mut swap_updown, "It reaches back or down, not out")
                    .on_hover_text("The arm should rise from rest, reach forwards and paint from just above the table to a hand's breadth above its own shoulder. If it leans back or dives instead, its shoulder, elbow and wrist servos count the other way: switch this on.");
            });
        });
        let after = (
            strokes,
            speed,
            coats,
            swap_sides,
            swap_updown,
            pan_from,
            pan_to,
            roll_left,
            roll_right,
            grip_open,
        );
        if after != before {
            self.send(Command::SpraySettings {
                strokes,
                speed,
                coats,
                swap_sides,
                swap_updown,
                pan_from,
                pan_to,
                roll_left,
                roll_right,
                grip_open,
            });
        }
        // How the goals are sent: these may be changed while it sprays.
        theme::group(ui, "Smoothness", |ui| {
            let mut glide = area.glide;
            theme::toggle(ui, &mut glide, "Glide between goals")
                .on_hover_text("A hundred times a second each joint is told where to be. With this on it is told how fast to go there as well, so the servo runs to each place where otherwise it jumps at it: the same road, less shudder. If your servos fall behind with it on, the program switches it off by itself and says so in the log.");
            if glide != area.glide {
                self.send(Command::SprayGlide(glide));
            }
            ui.add_space(6.0);
            let mut learn = area.learn;
            theme::toggle(ui, &mut learn, "Learn from each object")
                .on_hover_text("Every object is painted along the same road, so wherever the arm is off its mark, it is off the same way every time (its weight out at that reach, play in a gear at a turn). With this on, the arm notes where each joint was off on one object and asks that much more of it there on the next. What it learns is kept: the next spray of the same object, today or next week, begins as this one left off.");
            if learn != area.learn {
                self.send(Command::SprayLearn(learn));
            }
            ui.horizontal(|ui| {
                // (Under the words of the switch above, not under its knob.)
                ui.add_space(52.0);
                if theme::small(ui, "Forget what it learnt")
                    .on_hover_text("After the arm has been worked on (a servo changed, a screw tightened, another gripper, another nozzle), what it learnt before no longer fits it. This forgets it: the next objects are painted as the first ones were, and it learns again from each.")
                    .clicked()
                {
                    self.send(Command::SprayForget);
                }
            });
            ui.add_space(4.0);
            let mut touch_up = area.touch_up;
            theme::toggle(ui, &mut touch_up, "Go over bare patches by itself")
                .on_hover_text("When the strokes of a face are done and the meter finds some of it bare (a stroke the arm had to leave out, or one it was too far off its mark on), the arm goes over those patches itself before it leaves that face: up to six short strokes, the paint shut between them. Once for each face of each object. What it still cannot reach is left for By hand.");
            if touch_up != area.touch_up {
                self.send(Command::SprayTouchUp(touch_up));
            }
        });
        theme::group(ui, "Measured", |ui| {
            Self::spray_numbers(ui, s.spray_stats.as_ref());
            ui.add_space(8.0);
            let mut recording = s.recording.is_some();
            theme::toggle(ui, &mut recording, "Record this session")
                .on_hover_text("Write every tick to a CSV file: where each joint was asked to be and was, its load, temperature and voltage, and where the tool was and was meant to be. For finding out what the arm really does.");
            if recording != s.recording.is_some() {
                self.send(Command::Record(recording));
            }
            if let Some(path) = &s.recording {
                ui.add(egui::Label::new(caption_text(ui, format!("Writing to {path}"))).wrap());
            }
        });
        egui::CollapsingHeader::new(RichText::new("How the spray works").color(p.text2))
            .id_salt("spray_how")
            .show(ui, |ui| {
                ui.label(caption_text(
                    ui,
                    "Hang the object in front of the arm with its front towards it; the Object box says how far out and how high. Better: touch the tip of the tool to the middle of its front and click Set from the tool, and the arm paints it exactly where it is. The arm does not go round the object: the object is turned. From rest the arm paints the front, straight ahead; stands clear and waits while the object turns a quarter of the way round; paints the left side; and so on round: back, right side, and a last quarter turn to the front again. Then the arm rests while the conveyor carries that object out and brings the next of the five on the line: it never starts with no object in front of it. Every object the same.\n\nThe tool stays over the face it is painting: a stroke stops short of the edge and turns there, so nothing is sprayed past the object. The front and the back get strokes across, then strokes up and down the same distance apart. A thin side gets no strokes across and only the few up and down its width calls for.\n\nThe gripper opens while the arm sprays and shuts between faces, and the hand turns for the side being painted. Space (STOP) puts the spray on hold where it is, and Enter carries it on from there. If a motor lets go or the board is lost, the spray waits, and takes up again where the pass it was on began.\n\nThe picture and the arm are one. The mark on the picture does not go on without the arm: it slows as soon as a joint is behind and stands still for one that is far behind. Paint appears in the picture only where the arm's spray really falls (the tool's tip, as the servos read it, near enough to its mark for the cone to cover it); a pass the arm could not get to stays bare, and the Log says which joint gave up, how far short it was, how hard it was pushing and on what voltage.

An arm whose servos have less than their full supply is run at the share of the pace it keeps up with, found from the arm itself (Measured says how much): the same strokes more slowly, instead of an arm that falls behind and jolts. Strokes across a narrow face are slowed so that each has the time a long stroke takes.

Painted (above) counts where paint has landed, face by face; a face under 100% has a bare patch. By hand (M) makes the program wait while you take the tool over the face with the arrow keys, open and shut the paint with P, and turn the object with O; M again and the program goes on where it was.

The tool is held level, like a spray gun square to the work, 6 cm off the face. The strokes are worked out from the measurements of the SO-101; the first time, run it with nothing in the way and a finger on Space.",
                ));
            });
    }

    fn leader_tab(&mut self, ui: &mut Ui) {
        let s = self.snapshot.clone();
        let p = pal(ui);
        theme::section(
            ui,
            "Leader arm",
            "A second arm you move by hand. This arm copies it.",
        );
        let mut config = s.config.clone();
        let leader = config.ensure_leader().clone();

        theme::inset(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.step_header(ui, 1, "Plug it in", s.leader_connected, !s.leader_connected);
            ui.add_space(6.0);
            egui::ComboBox::from_id_salt("leader_port")
                .width(ui.available_width() - 8.0)
                .selected_text(if self.leader_port_choice.is_empty() {
                    "Same board as this arm".to_string()
                } else {
                    self.leader_port_choice.clone()
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.leader_port_choice,
                        String::new(),
                        "Same board as this arm (own servo IDs)",
                    );
                    for port in &s.ports {
                        ui.selectable_value(
                            &mut self.leader_port_choice,
                            port.name.clone(),
                            format!("{}  ·  {}", port.name, port.description),
                        );
                    }
                });
            ui.horizontal(|ui| {
                if theme::primary(ui, "Connect").clicked() {
                    self.send(Command::ConnectLeader {
                        port: self.leader_port_choice.clone(),
                    });
                }
                if theme::button(ui, "Scan")
                    .on_hover_text("List the servo IDs on the leader's bus.")
                    .clicked()
                {
                    self.send(Command::LeaderScan);
                }
                if s.leader_connected {
                    theme::pill(ui, "Connected", p.green);
                }
            });
            if let Some(scan) = &s.leader_scan {
                let ids: Vec<String> = scan.servos.iter().map(|x| x.id.to_string()).collect();
                ui.label(caption_text(ui, format!("Leader IDs: {}", ids.join(", "))));
            }
        });
        ui.add_space(10.0);

        theme::inset(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let ready = leader.pairs.iter().any(|pr| pr.leader.calibrated);
            self.step_header(ui, 2, "Pair the joints", ready, s.leader_connected && !ready);
            ui.label(secondary(ui, "Per joint: the leader servo's ID, then Set zero at the same pose, then Measure its travel."));
            ui.add_space(6.0);
            while self.leader_id_edit.len() < config.servos.len() {
                let i = self.leader_id_edit.len();
                self.leader_id_edit.push(leader.pairs.get(i).map(|pr| pr.leader.id.to_string()).unwrap_or_default());
            }
            let mut changed = false;
            let followers: Vec<ServoCal> = config.servos.clone();
            for (i, f) in followers.iter().enumerate() {
                let pair = leader.pairs.get(i).cloned().unwrap_or(LeaderPair { leader: ServoCal::new(0, &f.name), mode: PairMode::Degrees });
                let lv = s.leader.iter().find(|v| v.id == pair.leader.id && pair.leader.id != 0);
                ui.horizontal(|ui| {
                    ui.add(egui::Label::new(RichText::new(&f.name).text_style(theme::strong())).truncate());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut mode = pair.mode;
                        egui::ComboBox::from_id_salt(("mode", i))
                            .width(142.0)
                            .selected_text(if mode == PairMode::Degrees { "same angle" } else { "stretch to fit" })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut mode, PairMode::Degrees, "same angle");
                                ui.selectable_value(&mut mode, PairMode::Range, "stretch to fit (trigger → gripper)");
                            });
                        if mode != pair.mode {
                            if let Some(pr) = config.ensure_leader().pairs.get_mut(i) {
                                pr.mode = mode;
                            }
                            changed = true;
                        }
                        let edit = ui.add(egui::TextEdit::singleline(&mut self.leader_id_edit[i]).desired_width(40.0).margin(Vec2::new(8.0, 5.0)));
                        if edit.lost_focus() {
                            if let Ok(id) = self.leader_id_edit[i].trim().parse::<u8>() {
                                if id != pair.leader.id {
                                    if let Some(pr) = config.ensure_leader().pairs.get_mut(i) {
                                        pr.leader.id = id;
                                        pr.leader.calibrated = false;
                                    }
                                    changed = true;
                                }
                            }
                        }
                        ui.label(caption_text(ui, "ID"));
                    });
                });
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.label(RichText::new(lv.map(|v| format!("{:.1}°", pair.leader.degrees_of(v.position))).unwrap_or_else(|| "—".into())).monospace().color(p.text2));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pair.leader.calibrated {
                            theme::pill(ui, "Set", p.green);
                        }
                        let sweeping = lv.and_then(|v| v.sweep).is_some();
                        if !sweeping {
                            if theme::small(ui, "Measure").clicked() {
                                self.send(Command::LeaderSweep { index: i, on: true });
                            }
                        } else if theme::small(ui, "Save").clicked() {
                            let (lo, hi) = lv.and_then(|v| v.sweep).unwrap_or((0, POSITION_MAX));
                            self.send(Command::SaveLeaderLimits { index: i, min_counts: lo, max_counts: hi });
                        }
                        if theme::small(ui, "Set zero").clicked() {
                            self.send(Command::SetLeaderZero(i));
                        }
                    });
                });
                if i + 1 < followers.len() {
                    ui.separator();
                }
            }
            if changed {
                self.save_config(config);
            }
        });
        ui.add_space(10.0);
        theme::inset(ui).show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.step_header(ui, 3, "Switch it on", s.mode == Some(Mode::Teleop), false);
            ui.label(secondary(ui, "Press L, or choose Leader arm at the top."));
        });
    }

    fn lidar_tab(&mut self, ui: &mut Ui) {
        use crate::lidar::{Kind, Verdict, Why, Zone};
        let s = self.snapshot.clone();
        let p = pal(ui);
        theme::section(
            ui,
            "LiDAR",
            "A laser scanner at the arm's base. While anyone or anything is inside the arm's reach, the arm is held. Simulated for now.",
        );
        let mut on = s.config.lidar;
        theme::group(ui, "", |ui| {
            ui.horizontal(|ui| {
                if theme::toggle(ui, &mut on, "Simulated LiDAR").changed() {
                    self.send(Command::Lidar(LidarAsk::On(on)));
                }
                if let Some(l) = &s.lidar {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (word, colour) = lidar_word(&l.verdict, &p);
                        theme::pill(ui, word, colour);
                    });
                }
            });
            if s.lidar.is_none() {
                ui.add_space(6.0);
                ui.label(caption_text(
                    ui,
                    "Switched on, it watches the cell round the arm ten times a second, as a SLAMTEC RPLIDAR C1 would, and holds the arm whenever anyone or anything comes inside its reach. People and objects are put in the cell from here.",
                ));
            }
        });
        let Some(pic) = s.lidar.clone() else {
            return;
        };
        let f = pic.fields;

        // What it says, in a sentence.
        let said = match &pic.verdict {
            Verdict::Clear => format!(
                "Nothing within {:.2} m of the arm. It moves as it is asked.",
                f.warn
            ),
            Verdict::Warning { distance } => format!(
                "Something {distance:.2} m from the arm: near, not in its way. It moves as it is asked."
            ),
            Verdict::Stopped(Why::Inside { size, distance }) => format!(
                "{} {distance:.2} m from the arm, inside its danger zone. The arm is held where it is, and goes on by itself a second after the zone is clear.",
                if *size >= crate::lidar::PERSON_SIZED_M {
                    "Something person-sized"
                } else {
                    "A small object"
                }
            ),
            Verdict::Stopped(Why::Silent) => {
                "No scans are coming: the LiDAR has failed or is unplugged. The arm is held until it sees again.".to_string()
            }
        };
        ui.add(egui::Label::new(RichText::new(said).color(p.text)).wrap());
        ui.add_space(8.0);

        // The factory floor in three dimensions, at its real size, with the LiDAR in it.
        if self.lidar_big {
            ui.horizontal(|ui| {
                ui.label(caption_text(ui, "The picture is in its own window."));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::small(ui, "Put it back here").clicked() {
                        self.lidar_big = false;
                    }
                });
            });
        } else {
            let position = |id: u8| s.view(id).filter(|v| v.online).map(|v| v.position);
            let size = Vec2::new(ui.available_width(), 340.0);
            let live = crate::scene::Live {
                position: &position,
                at: s.spray_at,
                stamp: s.stamp,
                cover: s.spray_cover.clone(),
                lidar: Some(pic.clone()),
            };
            if self.lidar_scene.show(ui, &s.config, &live, size, false) {
                self.lidar_big = true;
            }
            ui.add_space(4.0);
            ui.label(caption_text(
                ui,
                format!(
                    "A factory floor at its real size. The arm is drawn the size of a FANUC floor arm ({:.2} m reach), people 1.7 m tall. Red floor: the danger zone. Amber: the warning zone. Dashed ring: the arm's reach. The pale fan is what the scanner sees, with the shadow of whoever stands in it. Drag to turn, wheel to zoom.",
                    f.reach
                ),
            ));
        }
        ui.add_space(8.0);

        // How far the danger zone goes: set by hand, for trying things in the simulation.
        theme::group(ui, "Danger zone", |ui| {
            ui.horizontal(|ui| {
                let wide = (ui.available_width() - 70.0).clamp(120.0, 360.0);
                self.zone_slider(ui, &f, wide);
            });
            ui.add_space(6.0);
            self.zone_recommended(ui, &f);
            ui.add_space(6.0);
            let nearer = f.protect + 0.005 < f.advised;
            let said = if nearer {
                format!(
                    "Nearer than the {:.2} m recommended for this arm: someone walking in could reach it before it has stopped. For trying things in the simulation only.",
                    f.advised
                )
            } else if f.protect > f.advised + 0.005 {
                format!(
                    "Further out than the {:.2} m recommended for this arm: it is held sooner, and for people who only pass by. The warning zone is always {:.1} m further out.",
                    f.advised,
                    crate::lidar::WARN_MORE_M
                )
            } else {
                format!(
                    "As recommended for this arm: its reach of {:.2} m, plus how far a person walks before it has stopped. Slide it to try other distances; the warning zone is always {:.1} m further out.",
                    f.reach,
                    crate::lidar::WARN_MORE_M
                )
            };
            let colour = if nearer { p.yellow } else { p.text2 };
            ui.add(egui::Label::new(RichText::new(said).text_style(theme::caption()).color(colour)).wrap());
        });
        ui.add_space(8.0);

        // What happens on the floor.
        let mut traffic = pic.traffic;
        let mut fault = pic.fault;
        theme::group(ui, "On the floor (simulation)", |ui| {
            ui.horizontal_wrapped(|ui| {
                self.floor_buttons(ui);
            });
            ui.add_space(8.0);
            if theme::toggle(ui, &mut traffic, "People come and go by themselves").changed() {
                self.send(Command::Lidar(LidarAsk::Traffic(traffic)));
            }
            ui.add_space(4.0);
            if theme::toggle(ui, &mut fault, "The LiDAR fails (no scans)").changed() {
                self.send(Command::Lidar(LidarAsk::Fault(fault)));
            }
        });

        // The floor from above, as the LiDAR sees it.
        ui.label(RichText::new("From above").text_style(theme::strong()).color(p.text));
        ui.add_space(4.0);
        let side = ui.available_width().min(440.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), side), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let held = matches!(pic.verdict, Verdict::Stopped(_));
        painter.rect_filled(rect, Rounding::same(theme::RADIUS), p.surface2);
        let site = &pic.site;
        let [x0, x1, y0, y1] = site.walls;
        let scale = ((rect.height() - 28.0) / (x1 - x0)).min((rect.width() - 28.0) / (y1 - y0));
        let middle = rect.center();
        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        // (Ahead of the arm is up the screen, its left is to the left.)
        let at = |q: [f32; 2]| {
            egui::pos2(
                middle.x - (q[1] - my) * scale,
                middle.y - (q[0] - mx) * scale,
            )
        };
        let base = at([0.0, 0.0]);
        let ring = |r: f32| -> Vec<egui::Pos2> {
            (0..96)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 96.0;
                    at([(r * a.cos()).clamp(x0, x1), (r * a.sin()).clamp(y0, y1)])
                })
                .collect()
        };
        // (A colour laid thinly over the page: mixed as the eye sees it, so that a thin tint is
        // thin. egui's own unmultiplied colours are mixed in linear light, which makes a tint of
        // a few percent look like a third.)
        let tint = |c: Color32, alpha: u8| {
            let k = |v: u8| (v as u16 * alpha as u16 / 255) as u8;
            Color32::from_rgba_premultiplied(k(c.r()), k(c.g()), k(c.b()), alpha)
        };
        // A metre grid, faint, so that sizes can be read off.
        let mut gx = x0.ceil();
        while gx < x1 {
            painter.line_segment([at([gx, y0]), at([gx, y1])], egui::Stroke::new(1.0_f32, tint(p.text3, 26)));
            gx += 1.0;
        }
        let mut gy = y0.ceil();
        while gy < y1 {
            painter.line_segment([at([x0, gy]), at([x1, gy])], egui::Stroke::new(1.0_f32, tint(p.text3, 26)));
            gy += 1.0;
        }
        // The fields, outside in: warning, stop; and the arm's reach.
        painter.add(egui::Shape::convex_polygon(
            ring(f.warn),
            tint(p.orange, if p.dark { 20 } else { 26 }),
            egui::Stroke::new(1.0_f32, tint(p.orange, 180)),
        ));
        painter.add(egui::Shape::convex_polygon(
            ring(f.protect),
            tint(p.red, if p.dark { 30 } else { 34 }),
            egui::Stroke::new(1.5_f32, tint(p.red, 210)),
        ));
        let mut reach = ring(f.reach);
        reach.push(reach[0]);
        painter.add(egui::Shape::dashed_line(
            &reach,
            egui::Stroke::new(1.0_f32, p.text2),
            4.0,
            4.0,
        ));
        // The walls, with a gap at every doorway.
        painter.rect_stroke(
            egui::Rect::from_two_pos(at([x0, y0]), at([x1, y1])),
            Rounding::ZERO,
            egui::Stroke::new(1.5_f32, p.text3),
        );
        for door in &site.doors {
            let (a, b) = match door.wall {
                0 => ([x0, door.from], [x0, door.to]),
                1 => ([x1, door.from], [x1, door.to]),
                2 => ([door.from, y0], [door.to, y0]),
                _ => ([door.from, y1], [door.to, y1]),
            };
            painter.line_segment([at(a), at(b)], egui::Stroke::new(3.5_f32, p.surface2));
            painter.line_segment([at(a), at(b)], egui::Stroke::new(1.5_f32, p.accent));
        }
        // What stands fixed on the floor: the booth (no field in it), the cabinet, the pallet,
        // the rack, the conveyor's posts.
        let boxed = |lo: [f32; 2], hi: [f32; 2], name: &str| {
            let r = egui::Rect::from_two_pos(at(lo), at(hi));
            painter.rect_filled(r, Rounding::ZERO, p.surface3);
            painter.rect_stroke(r, Rounding::ZERO, egui::Stroke::new(1.0_f32, p.text3));
            if !name.is_empty() && r.width() > 34.0 && r.height() > 12.0 {
                painter.text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    name,
                    egui::FontId::proportional(10.5),
                    p.text2,
                );
            }
        };
        if let Some([front, left, right]) = site.booth {
            boxed([front, -right], [front + site.booth_deep, left], "booth");
        }
        for (k, (lo, hi, _)) in site.fixed.iter().enumerate() {
            boxed(*lo, *hi, ["", "", "rack"].get(k).copied().unwrap_or(""));
        }
        // The arm's platform and the conveyor's line, in outline: where no one stands.
        for (lo, hi) in &site.keep_clear {
            painter.rect_stroke(
                egui::Rect::from_two_pos(at(*lo), at(*hi)),
                Rounding::ZERO,
                egui::Stroke::new(1.0_f32, tint(p.text3, 150)),
            );
        }
        // Who and what is really on the floor (it is a simulation): people as their shoulders
        // and their head, with the way they face; crates as they lie.
        for body in &pic.bodies {
            let points: Vec<egui::Pos2> = body.outline.iter().map(|q| at(*q)).collect();
            let edge = match body.zone {
                Zone::Protect | Zone::Own => p.red,
                Zone::Warn => p.orange,
                _ => p.text2,
            };
            match body.kind {
                Kind::Person => {
                    painter.add(egui::Shape::convex_polygon(
                        points,
                        tint(p.text, if p.dark { 70 } else { 50 }),
                        egui::Stroke::new(1.5_f32, edge),
                    ));
                    let (sin, cos) = body.heading.sin_cos();
                    let head = at(body.at);
                    painter.circle_filled(head, (0.1 * scale).max(2.5), p.text);
                    painter.line_segment(
                        [head, at([body.at[0] + cos * 0.45, body.at[1] + sin * 0.45])],
                        egui::Stroke::new(1.5_f32, p.text),
                    );
                }
                Kind::Object => {
                    painter.add(egui::Shape::convex_polygon(
                        points,
                        tint(p.text, if p.dark { 36 } else { 24 }),
                        egui::Stroke::new(1.5_f32, edge),
                    ));
                }
            }
        }
        // Every point of the last scan, in the colour of the field it is in.
        for (q, zone) in pic.points.iter() {
            let colour = match zone {
                Zone::Protect => p.red,
                Zone::Warn => p.orange,
                Zone::Own => continue,
                Zone::Outside | Zone::Booth => p.accent,
            };
            let at = at(*q);
            if rect.contains(at) {
                let near = matches!(zone, Zone::Protect | Zone::Warn);
                painter.circle_filled(at, if near { 2.2 } else { 1.2 }, colour);
            }
        }
        // The arm, from what its servos read: base to tip, as seen from above, at the size it
        // is drawn on the floor.
        let position = |id: u8| s.view(id).filter(|v| v.online).map(|v| v.position as f32);
        match self.lidar_scene.arm_from_above(&s.config, &position) {
            Some(joints) => {
                let k = crate::scene::factory_scale();
                let line: Vec<egui::Pos2> = joints.iter().map(|j| at([j[0] * k, j[1] * k])).collect();
                painter.add(egui::Shape::line(line.clone(), egui::Stroke::new(4.0_f32, p.accent)));
                for j in &line {
                    painter.circle_filled(*j, 3.0, p.surface);
                    painter.circle_stroke(*j, 3.0, egui::Stroke::new(1.5_f32, p.accent));
                }
            }
            None => {
                painter.line_segment([base, at([f.reach * 0.3, 0.0])], egui::Stroke::new(3.0_f32, p.accent));
            }
        }
        painter.circle_filled(base, 5.0, p.accent);
        if held {
            painter.rect_stroke(
                rect.shrink(1.0),
                Rounding::same(theme::RADIUS),
                egui::Stroke::new(2.0_f32, p.red),
            );
        }
        // The rings' figures: the danger zone's inside its ring behind the arm and to its left,
        // the warning zone's outside its ring behind the arm and to its right.
        for (r, degrees, text, anchor, nudge) in [
            (
                f.protect,
                135.0f32,
                format!("danger {:.2} m", f.protect),
                egui::Align2::LEFT_BOTTOM,
                Vec2::new(8.0, -6.0),
            ),
            (
                f.warn,
                225.0,
                format!("warn {:.2} m", f.warn),
                egui::Align2::LEFT_TOP,
                Vec2::new(4.0, 4.0),
            ),
        ] {
            let (sin, cos) = degrees.to_radians().sin_cos();
            painter.text(
                at([r * cos, r * sin]) + nudge,
                anchor,
                text,
                egui::FontId::proportional(11.0),
                p.text,
            );
        }
        painter.text(
            rect.left_top() + Vec2::new(10.0, 8.0),
            egui::Align2::LEFT_TOP,
            format!("ahead ↑   ·   scan {}   ·   10 a second", pic.scans),
            egui::FontId::proportional(11.0),
            p.text2,
        );
        // A bar a metre long, to read sizes by.
        let bar = rect.left_bottom() + Vec2::new(12.0, -12.0);
        painter.line_segment([bar, bar + Vec2::new(scale, 0.0)], egui::Stroke::new(2.0_f32, p.text2));
        painter.text(
            bar + Vec2::new(scale + 6.0, 0.0),
            egui::Align2::LEFT_CENTER,
            "1 m",
            egui::FontId::proportional(11.0),
            p.text2,
        );
        ui.add_space(6.0);
        ui.label(caption_text(
            ui,
            "Dots: what the LiDAR sees, red inside the danger zone, amber inside the warning zone. Grey shapes: who and what is really there (the simulation's own; a real LiDAR has only the dots). Blue line: the arm, as its servos read it. The grid is in metres.",
        ));
        ui.add_space(10.0);

        // The fields, and why they are as big as they are.
        theme::group(ui, "The zones", |ui| {
            ui.label(caption_text(
                ui,
                format!(
                    "Danger zone: {:.2} m from the arm's base. That is its reach ({:.2} m, the tool at full stretch), plus how far a person walking at {:.1} m/s gets in the {:.2} s it takes to see them in two scans and stop the arm ({:.2} m), plus the LiDAR's own error ({:.0} mm): ISO 13855's S = K × T + C. Someone walking in is stopped for before they can reach anything the arm can.",
                    f.protect,
                    f.reach,
                    crate::lidar::APPROACH_M_S,
                    f.response_s,
                    crate::lidar::APPROACH_M_S * f.response_s,
                    crate::lidar::ACCURACY_M * 1000.0
                ),
            ));
            ui.add_space(4.0);
            ui.label(caption_text(
                ui,
                format!(
                    "Warning zone: {:.2} m. Shown, and nothing else. A single stray point is not a thing: it takes three points side by side, in two scans running. The booth is a fixed part of the cell and has no zone. A LiDAR that stops sending scans holds the arm too.",
                    f.warn
                ),
            ));
        });
        ui.label(caption_text(
            ui,
            "A simulation. A real LiDAR takes the simulation's place here and is decided on the same way: see LIDAR.md in the source. Neither is a certified safety device; a cell people work in needs one that cuts the servos' power by itself.",
        ));
    }

    fn log_tab(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        // A column for the age, and the words in a column of their own beside it, so a line
        // that wraps stays clear of the ages.
        const AGE_W: f32 = 38.0;
        for line in self.snapshot.log.iter().rev() {
            let secs = line.at.elapsed().as_secs();
            let age = if secs < 60 {
                format!("{secs}s")
            } else if secs < 3600 {
                format!("{}m", secs / 60)
            } else {
                format!("{}h", secs / 3600)
            };
            ui.horizontal_top(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(AGE_W, 18.0), egui::Sense::hover());
                ui.painter().text(
                    rect.left_top() + Vec2::new(0.0, 2.0),
                    egui::Align2::LEFT_TOP,
                    age,
                    egui::FontId::new(12.5, egui::FontFamily::Monospace),
                    p.text3,
                );
                ui.add(
                    egui::Label::new(RichText::new(&line.text).color(if line.error {
                        p.red
                    } else {
                        p.text
                    }))
                    .wrap(),
                );
            });
            ui.add_space(4.0);
        }
    }

    // -- sheets ----------------------------------------------------------------------------

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        let Some(confirm) = self.confirm.clone() else {
            return;
        };
        let (title, body, yes) = match &confirm {
            Confirm::RemoveServo(id, name) => (
                "Remove this joint?",
                format!("{name} (ID {id}) leaves the arm. The servo keeps its calibration."),
                "Remove",
            ),
            Confirm::ClearCalibration(id, name) => (
                "Clear the calibration?",
                format!("{name} (ID {id}) goes back to offset 0 and a full turn."),
                "Clear",
            ),
            Confirm::ReleaseAll => (
                "Let go of every servo?",
                "The arm will fall under its own weight. Support it first.".to_string(),
                "Let go",
            ),
            Confirm::AssignId(from, to) => (
                "Give the servo a new ID?",
                format!(
                    "The servo on ID {from} becomes ID {to}. Only one servo may be on ID {from}."
                ),
                "Assign",
            ),
            Confirm::Doctor => (
                "Check the arm and fix what can be fixed?",
                "Each joint is checked in turn: its settings are repaired if they are wrong, then it moves about 3° and back to prove its motor works. A joint that is holding is let go for a moment while it is repaired, so keep a hand near the arm.".to_string(),
                "Check & fix",
            ),
            Confirm::SelfCalibrate => (
                "Let the arm calibrate itself?",
                if self.snapshot.config.servos.iter().any(|c| c.rest_counts.is_some()) {
                    "The arm goes to its rest pose first. Then each joint in turn moves slowly to one end, to the other, and back to rest, pressing gently on whatever stops it. That is how it learns its travel. About two minutes. Clear the space around the arm and keep your hands away. Space stops it at any moment.".to_string()
                } else {
                    "Put the arm in its rest pose first: folded down so it stays there by itself. The pose it is in now is taken as rest. Then each joint in turn moves slowly to one end, to the other, and back to rest, pressing gently on whatever stops it. About two minutes. Clear the space around the arm and keep your hands away. Space stops it at any moment.".to_string()
                },
                "Start",
            ),
            Confirm::HardwareReport => (
                "Make a hardware report?",
                "Put the arm at rest first. The program reads everything stored in each servo and times the bus. Then each joint in turn is let go for a moment and moved 3° and back, to record how it really behaves. It takes a few seconds and changes nothing. The result is a text file you can send.".to_string(),
                "Make the report",
            ),
        };
        let mut open = true;
        let mut decided: Option<bool> = None;
        egui::Window::new("confirm")
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.label(RichText::new(title).text_style(theme::title()).size(20.0));
                ui.add_space(8.0);
                ui.label(RichText::new(body).size(15.0).color(pal(ui).text2));
                ui.add_space(18.0);
                // A row of exactly one control's height: left to itself this layout takes all the height
                // it is offered and the sheet grows a hole in the middle.
                let row = Vec2::new(ui.available_width(), theme::CONTROL_H);
                ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
                    let p = pal(ui);
                    let destructive = !matches!(
                        confirm,
                        Confirm::AssignId(..)
                            | Confirm::Doctor
                            | Confirm::SelfCalibrate
                            | Confirm::HardwareReport
                    );
                    let b = egui::Button::new(RichText::new(yes).color(Color32::WHITE))
                        .fill(if destructive { p.red } else { p.accent })
                        .rounding(Rounding::same(theme::RADIUS))
                        .min_size(Vec2::new(110.0, theme::CONTROL_H));
                    if ui.add(b).clicked() {
                        decided = Some(true);
                    }
                    if theme::button(ui, "Cancel").clicked() {
                        decided = Some(false);
                    }
                });
            });
        if !open || ctx.input(|i| i.key_pressed(Key::Escape)) {
            decided = Some(false);
        }
        if let Some(yes) = decided {
            self.confirm = None;
            if yes {
                match confirm {
                    Confirm::RemoveServo(id, _) => {
                        let mut config = self.snapshot.config.clone();
                        config.remove_servo(id);
                        self.name_edits.remove(&id);
                        self.save_config(config);
                    }
                    Confirm::ClearCalibration(id, _) => {
                        self.free_rotation_edit.remove(&id);
                        self.send(Command::ClearCalibration(id));
                    }
                    Confirm::ReleaseAll => self.send(Command::ReleaseAll),
                    Confirm::AssignId(from, to) => self.send(Command::AssignId { from, to }),
                    Confirm::Doctor => {
                        self.health_at = std::time::Instant::now();
                        self.health_kind = ReportKind::Check;
                        self.show_health = true;
                        self.send(Command::Doctor(None));
                    }
                    Confirm::HardwareReport => {
                        self.send(Command::Note(
                            "Making the hardware report: each joint moves a little. A few seconds…"
                                .into(),
                            false,
                        ));
                        self.send(Command::HardwareReport { moving: true });
                    }
                    Confirm::SelfCalibrate => {
                        self.health_at = std::time::Instant::now();
                        self.health_kind = ReportKind::SelfCalibration;
                        self.show_health = true;
                        self.send(Command::KeysAlive);
                        self.send(Command::SelfCalibrate);
                    }
                }
            }
        }
    }

    fn help_window(&mut self, ctx: &egui::Context) {
        if !self.show_help {
            return;
        }
        let mut open = true;
        egui::Window::new("help")
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .open(&mut open)
            .show(ctx, |ui| {
                let p = pal(ui);
                // As wide as its table of keys, so the Close button sits at its right edge.
                ui.set_width(700.0);
                let max_h = ctx.screen_rect().height() - 140.0;
                egui::ScrollArea::vertical().max_height(max_h).min_scrolled_height(max_h).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Help").text_style(theme::title()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::small(ui, "Close").clicked() {
                            self.show_help = false;
                        }
                    });
                });
                ui.add_space(10.0);
                ui.label(RichText::new("Keys").text_style(TextStyle::Heading));
                ui.add_space(4.0);
                egui::Grid::new("help_keys").num_columns(2).spacing([16.0, 5.0]).show(ui, |ui| {
                    for (k, what) in [
                        ("Q A · W S · E D · R F · T G · Y H", "Hold to move joints 1–6 (+ / −). Several at once is fine."),
                        ("↑ ↓", "Move the selected card's joint. Tab selects the next."),
                        ("1  2  3", "Speed: slow, medium, fast."),
                        ("Shift", "Held with a move key: a quarter of the speed, for lining up."),
                        ("0  or  Home", "Hold: every joint goes to zero together."),
                        ("End", "Go to the saved rest pose, one press. Space stops it."),
                        ("Space", "STOP: hold everything where it is."),
                        ("Enter", "Resume after a stop."),
                        ("L", "Keyboard ↔ leader arm."),
                        ("M", "While spraying: take the tool by hand, and give it back."),
                        ("← → ↑ ↓", "By hand: move the tool over the object. Shift: slowly."),
                        ("P  ·  O", "By hand: open or shut the paint · turn the object."),
                        ("F11", "Full screen."),
                        ("F1", "This help. Esc closes it."),
                    ] {
                        theme::key_chip(ui, k);
                        ui.label(what);
                        ui.end_row();
                    }
                });
                ui.add_space(14.0);
                ui.label(RichText::new("Words").text_style(TextStyle::Heading));
                ui.add_space(4.0);
                egui::Grid::new("help_words").num_columns(2).spacing([16.0, 5.0]).show(ui, |ui| {
                    for (k, c, what) in [
                        ("Holding", p.green, "Powered; keeps its position."),
                        ("Free", p.text2, "Unpowered; moves by hand, holds no load."),
                        ("Not answering", p.red, "No reply. Check cable and power."),
                        ("Not calibrated", p.orange, "Zero and limits not set. Click Self-calibrate: the arm does it by itself."),
                    ] {
                        theme::pill(ui, k, c);
                        ui.label(what);
                        ui.end_row();
                    }
                });
                ui.add_space(14.0);
                theme::inset(ui).show(ui, |ui| {
                    ui.label(RichText::new("Anything wrong? Press Space. The arm holds until you press Enter.").color(p.text));
                });
                });
            });
        if !open {
            self.show_help = false;
        }
    }

    // -- loading screen ----------------------------------------------------------------------

    fn splash_screen(&mut self, ctx: &egui::Context) -> bool {
        if !self.splash {
            return false;
        }
        let t = self.started_at.elapsed().as_secs_f32();
        let s = &self.snapshot;
        let settled = s.connected || (s.connecting.is_empty() && s.log.iter().any(|l| l.error));
        if (t >= SPLASH_MIN && settled) || t >= SPLASH_MAX {
            self.splash = false;
            return false;
        }
        let dark = ctx.style().visuals.dark_mode;
        let p = theme::palette(dark);
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.bg))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let centre = rect.center() - Vec2::new(0.0, 40.0);
                let needle = -40.0 + (t * 2.2).sin() * 35.0;
                let a = (t / 0.35).clamp(0.0, 1.0);
                let alpha = |c: Color32| {
                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
                };
                theme::paint_mark(
                    ui.painter(),
                    centre - Vec2::new(0.0, 70.0),
                    150.0,
                    needle,
                    dark,
                );
                ui.painter().text(
                    centre + Vec2::new(0.0, 40.0),
                    egui::Align2::CENTER_CENTER,
                    "servoctl",
                    egui::FontId::new(44.0, theme::semibold()),
                    alpha(p.text),
                );
                ui.painter().text(
                    centre + Vec2::new(0.0, 76.0),
                    egui::Align2::CENTER_CENTER,
                    format!("Servo arm controller  ·  v{VERSION}"),
                    egui::FontId::new(15.0, egui::FontFamily::Proportional),
                    alpha(p.text2),
                );
                let status = if s.connected {
                    format!("Connected to {}", s.port)
                } else if !s.connecting.is_empty() {
                    s.connecting.clone()
                } else if self.mock {
                    "Starting the simulated bus…".to_string()
                } else {
                    "Looking for the servo board…".to_string()
                };
                ui.painter().text(
                    centre + Vec2::new(0.0, 122.0),
                    egui::Align2::CENTER_CENTER,
                    status,
                    egui::FontId::new(16.0, theme::medium()),
                    alpha(if s.connected { p.green } else { p.text }),
                );
                if t > 2.5 {
                    let b = egui::Rect::from_center_size(
                        centre + Vec2::new(0.0, 176.0),
                        Vec2::new(150.0, theme::CONTROL_H),
                    );
                    if ui
                        .put(
                            b,
                            egui::Button::new("Continue").rounding(Rounding::same(theme::RADIUS)),
                        )
                        .clicked()
                    {
                        self.splash = false;
                    }
                }
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
        true
    }

    fn status_line(&mut self, ui: &mut Ui) {
        let p = pal(ui);
        ui.horizontal(|ui| {
            // What is said is cut short where it would run under what stands on its right (the
            // version, the Log button, and Check & fix when there is a problem); the whole of
            // it is in the Log, and shows when the pointer rests on it.
            let problem = self.snapshot.log.back().map(|l| l.error).unwrap_or(false);
            let kept = if problem && self.snapshot.connected {
                360.0
            } else {
                240.0
            };
            let room = Vec2::new(
                (ui.available_width() - kept).max(120.0),
                ui.available_height(),
            );
            ui.set_min_height(34.0);
            let mut to_log = false;
            ui.allocate_ui_with_layout(room, Layout::left_to_right(Align::Center), |ui| {
                match self.snapshot.log.back() {
                    Some(line) => {
                        if line.error {
                            theme::pill(ui, "Problem", p.red);
                        }
                        let color = if line.error { p.text } else { p.text2 };
                        // Nothing is cut off in the middle. A line that fits is shown as it
                        // is; a longer one in two rows of smaller letters; and of one longer
                        // than that, as many whole sentences as fit, with the way to the rest.
                        let wide = ui.available_width() - 8.0;
                        let body = egui::TextStyle::Body.resolve(ui.style());
                        let small = theme::caption().resolve(ui.style());
                        let rows = |text: &str, font: &egui::FontId, wide: f32| {
                            ui.fonts(|f| {
                                f.layout(text.to_owned(), font.clone(), color, wide)
                                    .rows
                                    .len()
                            })
                        };
                        let (shown, font, more) = if rows(&line.text, &body, wide) <= 1 {
                            (line.text.as_str(), body, false)
                        } else if rows(&line.text, &small, wide) <= 2 {
                            (line.text.as_str(), small, false)
                        } else {
                            let room = wide - 120.0;
                            let ends: Vec<usize> = line
                                .text
                                .match_indices(['.', ';', ':'])
                                .filter(|(i, _)| {
                                    line.text[i + 1..].starts_with(' ') || i + 1 == line.text.len()
                                })
                                .map(|(i, _)| i + 1)
                                .collect();
                            let fits = ends
                                .iter()
                                .rev()
                                .find(|end| rows(&line.text[..**end], &small, room) <= 2)
                                .copied();
                            match fits {
                                Some(end) => (&line.text[..end], small, true),
                                None => (line.text.as_str(), small, true),
                            }
                        };
                        let mut job = egui::text::LayoutJob::simple(
                            shown.to_owned(),
                            font,
                            color,
                            if more { wide - 120.0 } else { wide },
                        );
                        job.wrap.max_rows = 2;
                        // (Laid out here: a label in a row would not wrap it.)
                        let laid = ui.fonts(|f| f.layout_job(job));
                        let said = ui
                            .add(egui::Label::new(laid).sense(egui::Sense::click()))
                            .on_hover_text(&line.text);
                        if more {
                            let rest = ui
                                .add(
                                    egui::Label::new(
                                        RichText::new("More in the Log")
                                            .text_style(theme::caption())
                                            .color(p.accent),
                                    )
                                    .sense(egui::Sense::click()),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(&line.text);
                            to_log |= rest.clicked();
                        }
                        to_log |= said.double_clicked();
                    }
                    None => {
                        ui.label(secondary(ui, "Ready."));
                    }
                }
            });
            if to_log {
                self.tab = Tab::Log;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if theme::small(ui, "Log").clicked() {
                    self.tab = Tab::Log;
                }
                if problem
                    && self.snapshot.connected
                    && theme::small(ui, "Check & fix")
                        .on_hover_text("Checks every joint, repairs what can be repaired, and says plainly what cannot.")
                        .clicked()
                {
                    self.confirm = Some(Confirm::Doctor);
                }
                ui.label(caption_text(ui, concat!("v", env!("CARGO_PKG_VERSION"))))
                    .on_hover_text("The version of this program. Say it when reporting a problem.");
                if self.snapshot.connected {
                    let s = &self.snapshot;
                    let healthy = s.loop_hz > 90.0 && s.late_ms < 5.0;
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("{:.0} Hz", s.loop_hz))
                            .text_style(theme::caption())
                            .color(if healthy { p.text3 } else { p.orange }),
                    )
                    .on_hover_text(format!(
                        "Control loop: {:.0} ticks a second (100 is normal), {:.1} ms on the bus, worst start {:.1} ms late.\nMuch under 100 Hz means the USB adapter's latency setting — see the guide.",
                        s.loop_hz, s.bus_ms, s.late_ms
                    ));
                }
            });
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let began = std::time::Instant::now();
        self.snapshot = Arc::new(
            self.shared
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone_for_ui(),
        );
        self.glide.take_in(
            self.snapshot.stamp,
            self.snapshot
                .servos
                .iter()
                .filter(|v| v.online)
                .map(|v| (v.id, v.position)),
        );
        self.selected = self
            .selected
            .min(self.snapshot.config.servos.len().saturating_sub(1));
        // (While it is on its way into full screen or out of it, the desktop's word is a
        // frame or two behind: the program's own is kept meanwhile.)
        if self.full_step.is_none() && self.full_asked.is_none() {
            self.fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(self.fullscreen));
        }
        if let Some(left) = self.start_full {
            ctx.request_repaint();
            if left == 0 {
                self.start_full = None;
                self.set_fullscreen(ctx, true);
            } else {
                self.start_full = Some(left - 1);
            }
        }
        self.full_screen_steps(ctx);

        let scale = self
            .snapshot
            .config
            .ui_scale
            .clamp(SCALE_STEPS[0], SCALE_STEPS[SCALE_STEPS.len() - 1]);
        // A screen with less room than the window needs: shrink the window as a whole, once, by the
        // least that makes it fit (title bar and task bar allowed for). Never enlarged.
        // Decided once, on the first frame that knows the screen, while no zoom is applied yet: the
        // reported size is in egui points, which a zoom would change under us.
        if !self.fit_known {
            if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
                if monitor.x > 100.0 && monitor.y > 100.0 {
                    self.fit = ((monitor.x - 16.0) / WINDOW[0])
                        .min((monitor.y - 90.0) / WINDOW[1])
                        .clamp(0.6, 1.0);
                    self.fit_known = true;
                    self.applied_scale = 0.0;
                }
            }
        }
        // Full screen: the whole window is enlarged until it fills the screen one way (the
        // other way it has room to spare, which the cards and the panel take up), so that
        // what was readable in the window is larger on a larger screen, not lost in it.
        if self.fullscreen {
            let native = ctx.native_pixels_per_point().unwrap_or(1.0).max(0.1);
            let pixels = ctx.screen_rect().size() * ctx.pixels_per_point();
            if pixels.x > 300.0 && pixels.y > 300.0 {
                let fill = (pixels.x / native / WINDOW[0])
                    .min(pixels.y / native / WINDOW[1])
                    .clamp(0.6, 3.0);
                let want = fill * scale;
                if (ctx.zoom_factor() - want).abs() > 0.01 {
                    ctx.set_zoom_factor(want);
                }
                self.full_zoomed = true;
            }
        } else if self.full_zoomed {
            // Back in its window: at the size it had there.
            self.full_zoomed = false;
            self.applied_scale = 0.0;
        }
        if !self.fullscreen && (scale - self.applied_scale).abs() > 0.001 {
            ctx.set_zoom_factor(scale * self.fit);
            self.applied_scale = scale;
            self.resize_pending = true;
        }
        // Viewport sizes are in points, and the zoom only applies from the next frame: so the window is
        // re-pinned to its fixed size on screen once the new zoom is in effect.
        if self.resize_pending
            && !self.fullscreen
            && (ctx.pixels_per_point() / ctx.native_pixels_per_point().unwrap_or(1.0)
                - scale * self.fit)
                .abs()
                < 0.01
        {
            self.resize_pending = false;
            let logical = Vec2::new(WINDOW[0] / scale, WINDOW[1] / scale);
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(logical));
            ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(logical));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(logical));
        }
        let light = self.snapshot.config.light_theme;
        if self.applied_light != Some(light) {
            theme::apply(ctx, !light);
            self.applied_light = Some(light);
        }

        if OWN_TITLE_BAR {
            self.title_bar(ctx, !light);
        }
        if self.splash_screen(ctx) {
            return;
        }
        self.handle_keys(ctx);

        let p = theme::palette(!light);
        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::none()
                    .fill(p.surface)
                    .inner_margin(egui::Margin {
                        left: 16.0,
                        right: 16.0,
                        top: 10.0,
                        bottom: 10.0,
                    }),
            )
            .show(ctx, |ui| self.toolbar(ui));
        if self.snapshot.estop {
            egui::TopBottomPanel::top("stop-banner")
                .frame(egui::Frame::none())
                .show(ctx, |ui| self.stop_banner(ui));
        }
        if let Some(auto) = self.snapshot.auto_calibration.clone() {
            egui::TopBottomPanel::top("new-motor-banner")
                .frame(egui::Frame::none())
                .show(ctx, |ui| self.new_motor_banner(ui, &auto));
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::none()
                    .fill(p.surface)
                    .inner_margin(egui::Margin::symmetric(16.0, 6.0)),
            )
            .show(ctx, |ui| self.status_line(ui));
        let cards_margin = if self.cards_tight { 8.0 } else { 16.0 };
        egui::SidePanel::right("inspector")
            .frame(
                egui::Frame::none()
                    .fill(p.surface)
                    .inner_margin(egui::Margin::symmetric(16.0, 16.0)),
            )
            .exact_width(INSPECTOR_W)
            .resizable(false)
            .show(ctx, |ui| self.inspector(ui));
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(20.0, cards_margin)),
            )
            .show(ctx, |ui| {
                self.cards_room = ui.available_height() + 2.0 * cards_margin;
                let page = egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let locked = self.locked;
                        ui.add_enabled_ui(!locked, |ui| self.cards(ui));
                    });
                theme::scroll_fades(ui, &page, p.bg);
            });
        if self.confirm.is_some()
            || self.show_help
            || self.wizard.is_some()
            || self.show_health
            || self.show_report
        {
            // A scrim under the sheet: dims the screen, swallows hovers and clicks beneath it.
            let close_help = self.confirm.is_none() && self.wizard.is_none() && !self.show_health;
            let screen = ctx.screen_rect();
            egui::Area::new(egui::Id::new("scrim"))
                .order(egui::Order::Middle)
                .fixed_pos(screen.min)
                .interactable(true)
                .show(ctx, |ui| {
                    let (rect, r) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                    ui.painter().rect_filled(
                        rect,
                        0.0,
                        Color32::from_black_alpha(if light { 60 } else { 110 }),
                    );
                    if r.clicked() && close_help {
                        self.show_help = false;
                    }
                });
        }
        // A report that has just been made is shown.
        if let Some(report) = self.snapshot.hardware_report.as_ref() {
            let stamp = format!("{}{}", report.path, report.text.len());
            if stamp != self.report_seen {
                self.report_seen = stamp;
                self.show_report = true;
            }
        }
        self.wizard_window(ctx);
        self.report_window(ctx);
        self.scene_window(ctx);
        self.lidar_window(ctx);
        self.health_window(ctx);
        self.confirm_dialog(ctx);
        self.help_window(ctx);

        // The mouse came up somewhere the button did not see it (off the window, over a sheet).
        if let Some(id) = self.mouse_jog {
            if !ctx.input(|i| i.pointer.primary_down()) {
                self.mouse_jog = None;
                self.sent_jog.insert(id, 0);
                self.send(Command::Jog { id, direction: 0 });
            }
        }
        // A dance only goes on while this window is alive to stop it.
        if self.snapshot.dancing.is_some()
            || self.snapshot.spraying.is_some()
            || self.snapshot.calibrating
        {
            self.send(Command::KeysAlive);
        }
        // A self-calibration always has its sheet up: that is where it says what it is doing.
        if self.snapshot.calibrating {
            self.health_kind = ReportKind::SelfCalibration;
            self.show_health = true;
        }
        // While the arm is on the move the window redraws at the control loop's own rate, so a reply is
        // on screen within a tick; standing still it idles at a third of that and leaves the processor
        // alone. A key or a click redraws at once either way.
        // (And while anyone walks in the LiDAR's picture, when it is on show: they are to walk
        // as smoothly as the arm moves.)
        let lidar_shown = self.lidar_big || self.tab == Tab::Lidar;
        let walking = lidar_shown
            && self
                .snapshot
                .lidar
                .as_ref()
                .is_some_and(|l| l.bodies.iter().any(|b| b.walking));
        let moving = walking
            || self.snapshot.dancing.is_some()
            || self.snapshot.spraying.is_some()
            || self.snapshot.calibrating
            || self.snapshot.resting
            || self.sent_home
            || self.sent_jog.values().any(|d| *d != 0)
            || self.snapshot.servos.iter().any(|v| v.active);
        // How long this computer takes to make a frame: the time from one frame to the next,
        // less the wait that was asked for. The window then waits at least two and a half times
        // that before the next, so that drawing never takes more than a part of the processor
        // and the loop that talks to the servos is never kept waiting for it. A fast computer
        // draws sixty times a second while the arm moves; a slow one as often as it can afford.
        let now = std::time::Instant::now();
        let gap = now.duration_since(self.frame_began).as_secs_f32();
        self.frame_began = now;
        if gap < 1.5 {
            let busy = (gap - self.frame_wait).max(0.0);
            self.frame_cost += (busy - self.frame_cost) * 0.1;
        }
        // While something moves, the frames come at one even gap, from a short ladder of them,
        // timed from the start of each frame: what moves on the screen then moves evenly. (A gap
        // that followed every frame's cost wandered from frame to frame, and the arm, its cards
        // and the paint juddered with it.)
        let wait = if moving {
            self.frame_step = frame_step(self.frame_step, 3.0 * self.frame_cost);
            let due = began + std::time::Duration::from_secs_f32(FRAME_STEPS[self.frame_step]);
            due.saturating_duration_since(std::time::Instant::now())
                .as_secs_f32()
                .max(0.001)
        } else {
            (3.0 * self.frame_cost).clamp(0.1, 0.5)
        };
        self.frame_wait = wait;
        ctx.request_repaint_after(std::time::Duration::from_secs_f32(wait));
        // The control loop is told how often to expect to hear from this window.
        let pace = wait + self.frame_cost;
        if (pace - self.pace_told).abs() > 0.2 * self.pace_told.max(0.05) {
            self.pace_told = pace;
            let _ = self.tx.send(Command::WindowPace(pace));
        }
        // A computer that takes a twentieth of a second or more over a frame with the picture
        // in it is given the Spray tab without the picture (it can be asked for all the same).
        if self.frame_cost > 0.05 && self.tab == Tab::Spray && !self.picture_wanted {
            self.picture_out = true;
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.tx.send(Command::Shutdown);
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
}

/// The LiDAR's verdict in a word or two, and the colour of that state.
fn lidar_word(verdict: &crate::lidar::Verdict, p: &theme::Palette) -> (&'static str, Color32) {
    use crate::lidar::{Verdict, Why};
    match verdict {
        Verdict::Clear => ("Clear", p.green),
        Verdict::Warning { .. } => ("Someone near", p.orange),
        Verdict::Stopped(Why::Inside { .. }) => ("Arm held", p.red),
        Verdict::Stopped(Why::Silent) => ("No scans", p.red),
    }
}

/// The gaps between frames the window keeps to while something moves (seconds): 60, 45, 30,
/// 20, 15, 10 and 5 frames a second.
const FRAME_STEPS: [f32; 7] = [
    1.0 / 60.0,
    1.0 / 45.0,
    1.0 / 30.0,
    1.0 / 20.0,
    1.0 / 15.0,
    1.0 / 10.0,
    1.0 / 5.0,
];

/// Which of `FRAME_STEPS` to keep to, from the one kept so far and the gap this computer can
/// afford (`want`, seconds): a longer gap at once when it cannot keep up, a shorter one only a step
/// at a time and only when it is well within it, so that the gap does not swap back and forth.
fn frame_step(kept: usize, want: f32) -> usize {
    let kept = kept.min(FRAME_STEPS.len() - 1);
    let need = FRAME_STEPS
        .iter()
        .position(|gap| *gap >= want)
        .unwrap_or(FRAME_STEPS.len() - 1);
    if need > kept {
        need
    } else if need < kept && want <= 0.7 * FRAME_STEPS[kept - 1] {
        kept - 1
    } else {
        kept
    }
}

impl Shared {
    pub fn clone_for_ui(&self) -> Shared {
        Shared {
            port: self.port.clone(),
            connected: self.connected,
            connecting: self.connecting.clone(),
            config: self.config.clone(),
            servos: self.servos.clone(),
            leader: self.leader.clone(),
            leader_connected: self.leader_connected,
            leader_port: self.leader_port.clone(),
            scan: self.scan.clone(),
            leader_scan: self.leader_scan.clone(),
            loop_hz: self.loop_hz,
            bus_ms: self.bus_ms,
            late_ms: self.late_ms,
            access_problem: self.access_problem.clone(),
            watching: self.watching,
            estop: self.estop,
            mode: self.mode,
            speed_index: self.speed_index,
            log: self.log.clone(),
            ports: self.ports.clone(),
            resting: self.resting,
            dancing: self.dancing.clone(),
            spraying: self.spraying.clone(),
            spray_station: self.spray_station,
            spray_at: self.spray_at,
            stamp: self.stamp,
            spray_stats: self.spray_stats,
            spray_painted: self.spray_painted,
            forecast: self.forecast.clone(),
            production: self.production,
            link: self.link,
            spray_cover: self.spray_cover.clone(),
            recording: self.recording.clone(),
            calibrating: self.calibrating,
            auto_calibration: self.auto_calibration.clone(),
            hardware_report: self.hardware_report.clone(),
            lidar: self.lidar.clone(),
            reporting: self.reporting,
            health: self.health.clone(),
            strength_pending: self.strength_pending.clone(),
        }
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    #[test]
    fn the_gap_between_frames_holds_steady_while_a_frame_costs_a_little_more_or_less() {
        // A frame that costs 6 to 9 ms (what it was asked for wanders 18 to 27 ms): one gap, kept.
        let mut kept = 0;
        let mut seen = Vec::new();
        let mut seed = 3u32;
        for _ in 0..600 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let cost = 0.006 + 0.003 * ((seed >> 8) % 1000) as f32 / 1000.0;
            kept = frame_step(kept, 3.0 * cost);
            seen.push(kept);
        }
        let settled = &seen[10..];
        assert!(settled.iter().all(|k| *k == settled[0]), "{seen:?}");
        assert_eq!(FRAME_STEPS[settled[0]], 1.0 / 30.0);
    }

    #[test]
    fn a_computer_that_cannot_keep_up_gets_a_longer_gap_at_once_and_a_shorter_one_slowly() {
        assert_eq!(frame_step(0, 0.010), 0);
        assert_eq!(frame_step(0, 0.040), 3);
        // Well within the next step down: one step down, not all the way.
        assert_eq!(frame_step(3, 0.010), 2);
        // Only just within it: kept.
        assert_eq!(frame_step(3, 0.032), 3);
        // Far too slow for any: the longest.
        assert_eq!(frame_step(0, 1.0), FRAME_STEPS.len() - 1);
    }
}
