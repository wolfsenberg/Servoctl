//! The Spray tab's picture: the arm, the thing in front of it and the strokes over it, in three
//! dimensions, drawn afresh every frame from what the servos last said.
//!
//! It only draws. It is given the arm's settings and what the control loop last gave out (where
//! every servo is, and how far along its loop the spray is), and works the rest out for itself
//! with the very functions the spray lays its trails with. It asks the loop for nothing and can
//! never hold it up. Nothing in it is a recording, or an animation of what ought to happen: the
//! arm in the picture is where the servos said the arm was, a hundredth of a second ago.
//!
//! **What is drawn.** A floor ruled in 5 cm squares. The thing, as a mesh: the tool's path goes
//! round it a little way off its skin. The roads the tool takes over each of the three places,
//! thin: red for the strokes across, yellow for the strokes up and down. What has been sprayed
//! so far, laid on the skin of the thing in bands that overlap. The arm, from its servos, with
//! its gripper and the turn of its wrist. And the spray: a cone out of the tool, the way the tool
//! really points.
//!
//! **The tool points where it points.** The arm cannot turn the tool sideways, so at the sides
//! the cone does not meet the flank square on, and may miss it. The picture shows that as it is.

use crate::arm::ArmConfig;
use crate::controller::{picture, skeleton, Picture, SprayAt, Thing};
use crate::theme::{self, Palette};
use egui::{epaint::Mesh, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use std::collections::VecDeque;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Instant;

type P3 = [f32; 3];
/// A layout as it comes out of being worked out: the picture, or why there is none.
type Made = Result<Arc<Picture>, String>;

fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: P3, k: f32) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: P3, b: P3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn length(a: P3) -> f32 {
    dot(a, a).sqrt()
}
fn unit(a: P3) -> P3 {
    mul(a, 1.0 / length(a).max(1e-9))
}
fn between(a: P3, b: P3, t: f32) -> P3 {
    add(a, mul(sub(b, a), t))
}

fn faint(c: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}
/// A colour laid on so thick (0 to 1), to be mixed with what is under it as paint is: so much
/// of the one and the rest of the other. (`faint` lets a bright colour shine through more than
/// its share, which suits a thin line and not a coat of paint.)
fn coat(c: Color32, thick: f32) -> Color32 {
    let a = thick.clamp(0.0, 1.0);
    let part = |x: u8| (x as f32 * a).round() as u8;
    Color32::from_rgba_premultiplied(part(c.r()), part(c.g()), part(c.b()), (a * 255.0) as u8)
}
fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Where the picture is looked at from: so far round the scene and so far up (degrees; round
/// 0 is from behind the arm, and more is round to its right), so far away from the point looked
/// at (metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub round: f32,
    pub up: f32,
    pub far: f32,
    pub aim: P3,
}

impl Camera {
    fn eye(&self) -> P3 {
        let (r, u) = (self.round.to_radians(), self.up.to_radians());
        add(
            self.aim,
            mul([-u.cos() * r.cos(), -u.cos() * r.sin(), u.sin()], self.far),
        )
    }
}

/// The views to choose from: its name, and from where.
const VIEWS: [(&str, f32, f32); 5] = [
    ("Corner", 34.0, 24.0),
    ("Behind", 0.0, 22.0),
    ("Side", 90.0, 12.0),
    ("Top", 0.0, 86.0),
    ("Facing", 180.0, 16.0),
];
const NEAREST: f32 = 0.22;
const FURTHEST: f32 = 2.4;

/// The camera with what it needs to put a point of the scene on the screen.
pub struct Lens {
    eye: P3,
    ahead: P3,
    right: P3,
    above: P3,
    focal: f32,
    centre: Pos2,
}

impl Lens {
    pub fn new(camera: &Camera, rect: Rect) -> Lens {
        let eye = camera.eye();
        let ahead = unit(sub(camera.aim, eye));
        let right = unit(cross(ahead, [0.0, 0.0, 1.0]));
        Lens {
            eye,
            ahead,
            right,
            above: cross(right, ahead),
            // (As much of the scene in a tall narrow picture as in a wide low one.)
            focal: 1.2 * rect.height().min(rect.width() * 0.72),
            centre: rect.center(),
        }
    }

    /// How far in front of the camera a point is (metres).
    pub fn depth(&self, p: P3) -> f32 {
        dot(sub(p, self.eye), self.ahead)
    }

    /// Where on the screen a point is; none if it is behind the camera.
    pub fn see(&self, p: P3) -> Option<Pos2> {
        let v = sub(p, self.eye);
        let depth = dot(v, self.ahead);
        if depth < 0.02 {
            return None;
        }
        Some(Pos2::new(
            self.centre.x + self.focal * dot(v, self.right) / depth,
            self.centre.y - self.focal * dot(v, self.above) / depth,
        ))
    }

    /// A line of the scene on the screen, cut off where it goes behind the camera.
    fn line(&self, a: P3, b: P3) -> Option<[Pos2; 2]> {
        let (da, db) = (self.depth(a), self.depth(b));
        let near = 0.03;
        if da < near && db < near {
            return None;
        }
        let (a, b) = if da < near {
            (between(a, b, (near - da) / (db - da)), b)
        } else if db < near {
            (a, between(b, a, (near - db) / (da - db)))
        } else {
            (a, b)
        };
        Some([self.see(a)?, self.see(b)?])
    }

    /// How many points of the screen so many metres are, that far from the camera.
    fn points(&self, metres: f32, depth: f32) -> f32 {
        self.focal * metres / depth.max(0.05)
    }
}

/// What the picture is given of the arm as it is now.
pub struct Live<'a> {
    /// Where a servo is, in its own counts, if it is answering.
    pub position: &'a dyn Fn(u8) -> Option<i32>,
    /// Where the spray is on its loop, while it is on.
    pub at: Option<SprayAt>,
    /// When the control loop gave these out.
    pub stamp: Option<Instant>,
}

/// What the control loop gave out at one moment, as far as the picture goes by it.
struct Sample {
    when: Instant,
    positions: Vec<(u8, f32)>,
    at: Option<SprayAt>,
}

/// The picture on the Spray tab, and what it keeps from frame to frame.
pub struct Scene {
    camera: Camera,
    /// Where the camera is being taken, after a click on one of the views.
    going: Option<Camera>,
    /// The layout, and the settings it was worked out for.
    worked_out: Option<(String, Made)>,
    /// A layout being worked out for other settings: which, and where it will arrive.
    working: Option<(String, Receiver<Made>)>,
    /// How far along each road of each place the tool has been in this loop (metres).
    painted: [[f32; 2]; 3],
    coat: u32,
    /// A loop before this one has been over all of it.
    under: bool,
    spraying: bool,
    /// The last two things the control loop gave out. It gives out a hundred a second and the
    /// screen is drawn when it is drawn, so a frame mostly falls between two of them: the arm
    /// and the mark are drawn where they are at the moment of the frame, by going on from the
    /// last sample at the rate of the last step. Both by the same clock, so they keep pace.
    samples: VecDeque<Sample>,
}

impl Default for Scene {
    fn default() -> Self {
        Scene {
            camera: Scene::home(),
            going: None,
            worked_out: None,
            working: None,
            painted: [[0.0; 2]; 3],
            coat: 0,
            under: false,
            spraying: false,
            samples: VecDeque::new(),
        }
    }
}

/// What is written in place of the picture while the first layout is being worked out.
const WORKING: &str = "Working out what this arm can reach…";
/// All there is of a road.
const WHOLE: f32 = f32::MAX;
/// How far off its skin the tool goes round the thing, as a share of the path's depth.
const STAND_OFF: f32 = 0.45;
/// A stroke that ends within this of the edge of its place is painted up to the edge (metres).
const MEETS_M: f32 = 0.03;
/// How far the spray carries, if it meets nothing (metres), and half the angle of its cone.
const THROW_M: f32 = 0.07;
const CONE_DEG: f32 = 15.0;

impl Scene {
    fn home() -> Camera {
        Camera {
            round: VIEWS[0].1,
            up: VIEWS[0].2,
            far: 0.56,
            aim: [0.2, 0.0, 0.135],
        }
    }

    /// The layout for these settings. Working one out takes a sixth of a second or so (it looks
    /// for the biggest thing the arm can go round), which is too long to make a frame wait: it is
    /// done on a thread of its own when the settings change, and until it is ready the picture
    /// goes on being drawn from the one before.
    fn picture(&mut self, ui: &Ui, config: &ArmConfig) -> Made {
        let key = serde_json::to_string(&(&config.servos, &config.spray)).unwrap_or_default();
        if let Some((asked, answer)) = &self.working {
            if let Ok(made) = answer.try_recv() {
                self.worked_out = Some((asked.clone(), made));
                self.working = None;
                // Another layout: what was painted on the last one is not on this one.
                self.painted = [[0.0; 2]; 3];
                self.under = false;
            }
        }
        let kept = self.worked_out.as_ref();
        if kept.is_some_and(|(k, _)| *k == key) {
            return kept.unwrap().1.clone();
        }
        if !self
            .working
            .as_ref()
            .is_some_and(|(asked, _)| *asked == key)
        {
            let (tx, rx) = std::sync::mpsc::channel();
            let config = config.clone();
            std::thread::spawn(move || {
                let _ = tx.send(picture(&config).map(Arc::new).map_err(|e| e.to_string()));
            });
            self.working = Some((key, rx));
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(20));
        match kept {
            Some((_, picture)) => picture.clone(),
            None => Err(WORKING.into()),
        }
    }

    /// The same, at once: for the tests, which do not wait for frames.
    #[cfg(test)]
    pub fn work_out(&mut self, config: &ArmConfig) {
        let key = serde_json::to_string(&(&config.servos, &config.spray)).unwrap_or_default();
        self.worked_out = Some((
            key,
            picture(config).map(Arc::new).map_err(|e| e.to_string()),
        ));
        self.working = None;
    }

    /// Take in what the control loop last gave out, if it is new.
    fn take_in(&mut self, ids: &[u8], live: &Live) {
        let Some(when) = live.stamp else {
            self.samples.clear();
            return;
        };
        if self.samples.back().is_some_and(|last| last.when == when) {
            return;
        }
        self.samples.push_back(Sample {
            when,
            positions: ids
                .iter()
                .filter_map(|id| (live.position)(*id).map(|at| (*id, at as f32)))
                .collect(),
            at: live.at,
        });
        while self.samples.len() > 2 {
            self.samples.pop_front();
        }
    }

    /// Where every servo is and where the spray is on its loop at the moment `now`: the last
    /// sample, carried on by as much of the last step as has gone by since (never more than a
    /// step and a half; and not at all if the samples have stopped coming or are oddly spaced).
    fn present(&self, ids: &[u8], live: &Live, now: Instant) -> (Vec<(u8, f32)>, Option<SprayAt>) {
        let plain = || -> Vec<(u8, f32)> {
            ids.iter()
                .filter_map(|id| (live.position)(*id).map(|at| (*id, at as f32)))
                .collect()
        };
        let (Some(before), Some(last), 2) = (
            self.samples.front(),
            self.samples.back(),
            self.samples.len(),
        ) else {
            return (plain(), live.at);
        };
        let step = last.when.duration_since(before.when).as_secs_f32();
        let since = now.saturating_duration_since(last.when).as_secs_f32();
        if !(0.004..=0.05).contains(&step) || since > 0.05 {
            return (plain(), live.at);
        }
        let on = (since / step).min(1.5);
        let positions = last
            .positions
            .iter()
            .map(|(id, at)| {
                let was = before.positions.iter().find(|p| p.0 == *id).map(|p| p.1);
                // (A reading that leaps is a servo read afresh, not one that flew.)
                match was {
                    Some(was) if (at - was).abs() < 300.0 => (*id, at + (at - was) * on),
                    _ => (*id, *at),
                }
            })
            .collect();
        let at = match (before.at, last.at) {
            (Some(a), Some(mut b)) => {
                if let (Some((road, was)), Some((same, along))) = (a.along, b.along) {
                    if a.coat == b.coat && a.place == b.place && road == same {
                        let gone = (along - was).clamp(0.0, 0.02);
                        b.along = Some((road, along + gone * on));
                    }
                }
                Some(b)
            }
            (_, at) => at,
        };
        (positions, at)
    }

    /// Keep up with the spray: what it has been over stays painted.
    fn keep_up(&mut self, at: Option<SprayAt>) {
        let Some(at) = at else {
            // Switched off: what was painted stays to be looked at, until the next one begins.
            self.spraying = false;
            return;
        };
        if !self.spraying || at.coat < self.coat {
            self.painted = [[0.0; 2]; 3];
            self.under = false;
        } else if at.coat > self.coat {
            self.painted = [[0.0; 2]; 3];
            self.under = true;
        }
        self.spraying = true;
        self.coat = at.coat;
        if let Some(place) = at.place.filter(|p| *p < 3) {
            // The places before this one are done, whether the picture was looked at or not.
            for done in 0..place {
                self.painted[done] = [WHOLE; 2];
            }
            if let Some((road, along)) = at.along {
                let road = road.min(1);
                if road == 1 {
                    self.painted[place][0] = WHOLE;
                }
                self.painted[place][road] = self.painted[place][road].max(along);
            }
        }
    }

    /// How much of the picture has been painted, for the tests: a road of a place.
    #[cfg(test)]
    pub fn painted(&self, place: usize, road: usize) -> f32 {
        self.painted[place][road]
    }

    /// Turn, slide and zoom the camera as the pointer asks.
    fn steer(&mut self, ui: &mut Ui, response: &egui::Response, rect: Rect) {
        let shift = ui.input(|i| i.modifiers.shift);
        let slide = response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
            || (shift && response.dragged_by(egui::PointerButton::Primary));
        let moved = response.drag_delta();
        if slide {
            let lens = Lens::new(&self.camera, rect);
            let k = self.camera.far / lens.focal;
            self.camera.aim = add(
                self.camera.aim,
                add(mul(lens.right, -moved.x * k), mul(lens.above, moved.y * k)),
            );
            self.going = None;
        } else if response.dragged_by(egui::PointerButton::Primary) {
            self.camera.round -= moved.x * 0.45;
            self.camera.up = (self.camera.up + moved.y * 0.35).clamp(-8.0, 88.0);
            self.going = None;
        }
        if response.hovered() {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            let pinch = ui.input(|i| i.zoom_delta());
            if wheel != 0.0 || pinch != 1.0 {
                self.camera.far =
                    (self.camera.far * (-wheel * 0.0018).exp() / pinch).clamp(NEAREST, FURTHEST);
                // The wheel is the picture's while the pointer is on it, not the page's.
                ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
                self.going = None;
            }
        }
        if response.double_clicked() {
            self.going = Some(Scene::home());
        }
        if let Some(to) = self.going {
            let k = 1.0 - (-ui.input(|i| i.stable_dt).min(0.05) * 9.0).exp();
            // (The short way round.)
            let turn = (to.round - self.camera.round + 180.0).rem_euclid(360.0) - 180.0;
            self.camera.round += turn * k;
            self.camera.up += (to.up - self.camera.up) * k;
            self.camera.far += (to.far - self.camera.far) * k;
            self.camera.aim = between(self.camera.aim, to.aim, k);
            if turn.abs() < 0.2
                && (to.up - self.camera.up).abs() < 0.2
                && (to.far - self.camera.far).abs() < 0.003
                && length(sub(to.aim, self.camera.aim)) < 0.002
            {
                self.camera = Camera {
                    round: to.round.rem_euclid(360.0),
                    ..to
                };
                self.going = None;
            }
            ui.ctx().request_repaint();
        }
    }

    /// Draw it, so many points wide and high. Says whether it was asked to be made bigger (or,
    /// if it is the big one, smaller).
    pub fn show(
        &mut self,
        ui: &mut Ui,
        config: &ArmConfig,
        live: &Live,
        size: Vec2,
        big: bool,
    ) -> bool {
        let p = theme::pal(ui);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let response = response.on_hover_cursor(egui::CursorIcon::Grab);
        self.steer(ui, &response, rect);
        let picture = self.picture(ui, config);
        self.keep_up(live.at);
        let ids = config.ids();
        self.take_in(&ids, live);
        let (positions, at_now) = self.present(&ids, live, Instant::now());
        let position = |id: u8| positions.iter().find(|p| p.0 == id).map(|p| p.1);

        let painter = ui.painter().with_clip_rect(rect);
        let ground = if p.dark {
            blend(p.bg, Color32::BLACK, 0.35)
        } else {
            blend(p.bg, Color32::WHITE, 0.4)
        };
        painter.rect_filled(rect, 6.0, ground);
        let lens = Lens::new(&self.camera, rect);
        let pen = Pen {
            painter: &painter,
            lens: &lens,
            p: &p,
            ground,
            far: self.camera.far,
        };
        pen.floor();
        let small = theme::caption().resolve(ui.style());
        let mut readout = (String::new(), String::new());
        match &picture {
            Ok(picture) => {
                let arm = Arm::read(config, picture, &position);
                let thing = skin_of(&picture.thing);
                pen.swing(picture, arm.as_ref());
                if let Some(arm) = &arm {
                    pen.shadow(arm);
                }
                // The further of the two first: the arm, or the thing with all that is on it.
                let arm_behind = arm
                    .as_ref()
                    .map(|arm| {
                        lens.depth(arm.joints[3])
                            > lens.depth([picture.thing.centre(), 0.0, picture.thing.high / 2.0])
                    })
                    .unwrap_or(false);
                if let (true, Some(arm)) = (arm_behind, &arm) {
                    pen.arm(arm);
                }
                pen.thing(&thing, &picture.thing, || {
                    pen.paint(picture, &thing, &self.painted, self.under)
                });
                pen.corners(picture, &thing);
                pen.roads(picture, &self.painted, at_now, &small);
                if let (false, Some(arm)) = (arm_behind, &arm) {
                    pen.arm(arm);
                }
                if let (Some(arm), Some(at)) = (&arm, at_now) {
                    let time = ui.input(|i| i.time);
                    if let Some(mark) = pen.spray(picture, &thing, arm, at, time) {
                        readout.1 = format!(
                            "{:.0} mm from where it is asked to be",
                            length(sub(mark, arm.joints[4])) * 1000.0
                        );
                    }
                }
                if let Some(arm) = &arm {
                    let tip = arm.joints[4];
                    readout.0 = if arm.answering {
                        format!(
                            "tool  {:.1} cm out  ·  {:.1} cm {}  ·  {:.1} cm up",
                            tip[0] * 100.0,
                            tip[1].abs() * 100.0,
                            if tip[1] >= 0.0 { "left" } else { "right" },
                            tip[2] * 100.0,
                        )
                    } else {
                        "The servos are not answering: the arm is drawn where it rests.".into()
                    };
                }
            }
            Err(why) => {
                let galley = painter.layout(
                    if why == WORKING {
                        why.clone()
                    } else {
                        format!("No picture yet.  {why}")
                    },
                    small.clone(),
                    p.text2,
                    (rect.width() - 80.0).max(120.0),
                );
                painter.galley(rect.center() - galley.size() / 2.0, galley, p.text2);
            }
        }

        // What is written over it: where the tool is, bottom left; and the views, top right.
        let inside = rect.shrink(10.0);
        let mut line = inside.left_bottom();
        for (text, colour) in [(&readout.0, p.text2), (&readout.1, p.green)] {
            if !text.is_empty() {
                let drawn = painter.text(line, Align2::LEFT_BOTTOM, text, small.clone(), colour);
                line.y = drawn.top() - 2.0;
            }
        }
        let mut asked_for_size = false;
        let mut right = inside.right();
        let chips = VIEWS
            .iter()
            .map(|(name, round, up)| (*name, Some((*round, *up))))
            .chain([(if big { "Smaller" } else { "Bigger" }, None)]);
        for (index, (name, view)) in chips.enumerate().collect::<Vec<_>>().into_iter().rev() {
            let galley = painter.layout_no_wrap(name.to_string(), small.clone(), p.text2);
            let chip = Rect::from_min_size(
                Pos2::new(right - galley.size().x - 14.0, inside.top() - 2.0),
                Vec2::new(galley.size().x + 14.0, galley.size().y + 8.0),
            );
            right = chip.left() - 4.0;
            let click = ui
                .interact(chip, response.id.with(("view", index)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = match view {
                Some((round, up)) => {
                    let off = (self.camera.round - round + 180.0).rem_euclid(360.0) - 180.0;
                    self.going.is_none() && off.abs() < 0.5 && (self.camera.up - up).abs() < 0.5
                }
                None => false,
            };
            painter.rect(
                chip,
                chip.height() / 2.0,
                if on {
                    p.accent_soft
                } else if click.hovered() {
                    p.surface3
                } else {
                    p.surface2
                },
                Stroke::new(
                    1.0_f32,
                    if on || view.is_none() {
                        p.accent
                    } else {
                        p.separator
                    },
                ),
            );
            painter.galley(
                chip.center() - galley.size() / 2.0,
                galley,
                if on || view.is_none() {
                    p.text
                } else {
                    p.text2
                },
            );
            if click.clicked() {
                match view {
                    Some((round, up)) => {
                        self.going = Some(Camera {
                            round,
                            up,
                            ..Scene::home()
                        })
                    }
                    None => asked_for_size = true,
                }
            }
        }
        asked_for_size
    }
}

/// The skin of the thing: a little inside the path the tool takes round it.
fn skin_of(path: &Thing) -> Thing {
    let off = (path.radius * STAND_OFF).clamp(0.004, 0.03);
    let radius = (path.radius - off).max(0.003);
    Thing {
        near: path.near + off,
        radius,
        wide: ((path.radius * path.wide - off) / radius).max(0.1),
        low: 0.0,
        high: path.high + 0.03,
    }
}

/// Which way the skin faces at a turn round it (level, pointing out of it).
fn facing(thing: &Thing, turn: f32) -> P3 {
    let (sin, cos) = turn.to_radians().sin_cos();
    unit([-cos / thing.radius, sin / (thing.radius * thing.wide), 0.0])
}

/// The arm as it is: where its joints are in space, and what its hand is doing.
pub struct Arm {
    /// The foot of the base's axis, the shoulder's axis, the elbow, the wrist, the tool's tip.
    pub joints: [P3; 5],
    /// The base, as the model has it (degrees, positive to the right).
    pub base_deg: f32,
    /// The wrist's roll from where it rests (degrees), and how far open the gripper is (0 to 1).
    pub roll_deg: f32,
    pub open: f32,
    /// The servos are answering; if not, it is drawn where it rests.
    pub answering: bool,
}

impl Arm {
    pub fn read(
        config: &ArmConfig,
        picture: &Picture,
        position: &dyn Fn(u8) -> Option<f32>,
    ) -> Option<Arm> {
        let ids = picture.geometry.ids();
        let rest = config.rest_targets();
        let rests = |id: u8| rest.iter().find(|t| t.0 == id).map(|t| t.1);
        let read: Vec<Option<f32>> = ids.iter().map(|id| position(*id)).collect();
        let answering = read.iter().all(|r| r.is_some());
        let mut at = [0.0f32; 4];
        for (k, id) in ids.iter().enumerate() {
            let got = if answering {
                read[k]
            } else {
                rests(*id).map(|at| at as f32)
            };
            at[k] = got?;
        }
        let angles = picture.geometry.angles(at);
        // The hand, as far as this arm has one: the fifth joint its roll, the sixth its gripper.
        let order = config.ids();
        let degrees = |index: usize| -> Option<(f32, f32)> {
            let id = *order.get(index)?;
            let cal = config.find(id).filter(|c| c.calibrated)?;
            let rest = cal.degrees_of(rests(id)?);
            let now = match position(id) {
                Some(at) if answering => cal.degrees_of(at.round() as i32),
                _ => rest,
            };
            Some((now, rest))
        };
        let roll_deg = degrees(4).map(|(now, rest)| now - rest).unwrap_or(0.0);
        let open = degrees(5)
            .map(|(now, rest)| {
                let whole = config.spray.grip_open - rest;
                if whole.abs() < 1.0 {
                    0.0
                } else {
                    ((now - rest) / whole).clamp(0.0, 1.2)
                }
            })
            .unwrap_or(0.0);
        Some(Arm {
            joints: skeleton(angles),
            base_deg: angles[0],
            roll_deg,
            open,
            answering,
        })
    }

    /// Which way the tool points, and two directions square to it: across the hand, and the way
    /// its jaw opens. The wrist's roll turns the two about the first.
    fn hand(&self) -> (P3, P3, P3) {
        let tool = unit(sub(self.joints[4], self.joints[3]));
        let side = unit(cross([0.0, 0.0, 1.0], tool));
        let over = cross(tool, side);
        let (sin, cos) = self.roll_deg.to_radians().sin_cos();
        (
            tool,
            add(mul(side, cos), mul(over, sin)),
            add(mul(over, cos), mul(side, -sin)),
        )
    }
}

struct Pen<'a> {
    painter: &'a egui::Painter,
    lens: &'a Lens,
    p: &'a Palette,
    ground: Color32,
    far: f32,
}

impl Pen<'_> {
    /// A colour as it looks that far off: further things sink into the ground.
    fn haze(&self, colour: Color32, depth: f32) -> Color32 {
        let t = ((depth - self.far + 0.25) / 0.9).clamp(0.0, 1.0) * 0.6;
        let c = blend(colour, self.ground, t);
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), colour.a())
    }

    fn line(&self, a: P3, b: P3, width: f32, colour: Color32) {
        if let Some(ends) = self.lens.line(a, b) {
            let depth = self.lens.depth(between(a, b, 0.5));
            self.painter
                .line_segment(ends, Stroke::new(width, self.haze(colour, depth)));
        }
    }

    /// A line through many points; it is left out where it goes behind the camera.
    fn path(&self, points: &[P3], width: f32, colour: Color32) {
        let mut run: Vec<Pos2> = Vec::with_capacity(points.len());
        let mut depth = 0.0;
        let flush = |run: &mut Vec<Pos2>, depth: f32| {
            if run.len() > 1 {
                let stroke = Stroke::new(width, self.haze(colour, depth / run.len() as f32));
                self.painter.add(Shape::line(std::mem::take(run), stroke));
            }
            run.clear();
        };
        for point in points {
            match self.lens.see(*point) {
                Some(seen) => {
                    run.push(seen);
                    depth += self.lens.depth(*point);
                }
                None => {
                    flush(&mut run, depth);
                    depth = 0.0;
                }
            }
        }
        flush(&mut run, depth);
    }

    /// An arrowhead on the screen at `tip`, pointing the way from `from` to it.
    fn arrowhead(&self, from: P3, tip: P3, size: f32, colour: Color32) {
        let (Some(a), Some(b)) = (self.lens.see(from), self.lens.see(tip)) else {
            return;
        };
        let way = b - a;
        if way.length() < 0.5 {
            return;
        }
        let way = way.normalized();
        let across = Vec2::new(-way.y, way.x);
        self.painter.add(Shape::convex_polygon(
            vec![
                b + way * size * 0.5,
                b - way * size + across * size * 0.6,
                b - way * size - across * size * 0.6,
            ],
            colour,
            Stroke::NONE,
        ));
    }

    /// The floor, ruled in 5 cm squares, fading away from the middle of things.
    fn floor(&self) {
        let middle = [0.2f32, 0.0];
        let rule = |a: P3, b: P3| {
            let mid = between(a, b, 0.5);
            let away = (mid[0] - middle[0]).hypot(mid[1] - middle[1]);
            let alpha = (1.0 - away / 0.6).clamp(0.0, 1.0).powi(2) * 0.9;
            if alpha > 0.01 {
                self.line(a, b, 1.0, faint(self.p.text3, alpha));
            }
        };
        for i in -8..=16 {
            let x = i as f32 * 0.05;
            for j in -5..5 {
                let y = j as f32 * 0.1;
                rule([x, y, 0.0], [x, y + 0.1, 0.0]);
            }
        }
        for j in -10..=10 {
            let y = j as f32 * 0.05;
            for i in -4..8 {
                let x = i as f32 * 0.1;
                rule([x, y, 0.0], [x + 0.1, y, 0.0]);
            }
        }
    }

    /// On the floor: how far the base swings over the loop, and where it is turned to now.
    fn swing(&self, picture: &Picture, arm: Option<&Arm>) {
        let most = picture.thing.base_turns();
        let out = picture.thing.centre() + 0.01;
        let ray = |degrees: f32, r: f32| -> P3 {
            let (sin, cos) = degrees.to_radians().sin_cos();
            [r * cos, r * sin, 0.001]
        };
        let colour = faint(self.p.green, 0.32);
        self.line(ray(most, 0.05), ray(most, out), 1.0, colour);
        self.line(ray(-most, 0.05), ray(-most, out), 1.0, colour);
        let arc: Vec<P3> = (0..=32)
            .map(|k| ray(-most + 2.0 * most * k as f32 / 32.0, out))
            .collect();
        self.path(&arc, 1.0, colour);
        if let Some(arm) = arm {
            // (The model's base turns to the right for a positive angle; left is positive here.)
            self.line(
                ray(-arm.base_deg, 0.05),
                ray(-arm.base_deg, out),
                1.5,
                faint(self.p.green, 0.8),
            );
        }
    }

    /// The thing, as a mesh: an upright body, as wide for its depth as the tool's path round it.
    /// `paint` is called when its body is drawn and its wires are not yet.
    fn thing(&self, skin: &Thing, path: &Thing, paint: impl FnOnce()) {
        const ROUND: usize = 56;
        let turn = |k: usize| 360.0 * k as f32 / ROUND as f32;
        let towards = |k: f32| -> bool {
            let at = skin.point(k, skin.high / 2.0);
            dot(facing(skin, k), sub(self.lens.eye, at)) > 0.0
        };
        // Each strip of its side that faces the camera, filled: lit from over the arm's left
        // shoulder, so that it has a shape.
        let light = unit([-0.45, 0.5, 0.7]);
        let body = if self.p.dark {
            blend(self.p.surface3, self.p.text3, 0.5)
        } else {
            blend(self.p.surface3, self.p.text3, 0.8)
        };
        let mut mesh = Mesh::default();
        let mut seen = [false; ROUND];
        for (k, seen) in seen.iter_mut().enumerate() {
            let mid = turn(k) + 180.0 / ROUND as f32;
            *seen = towards(mid);
            if !*seen {
                continue;
            }
            let corners = [
                skin.point(turn(k), 0.0),
                skin.point(turn(k + 1), 0.0),
                skin.point(turn(k + 1), skin.high),
                skin.point(turn(k), skin.high),
            ];
            let on_screen: Vec<Pos2> = corners.iter().filter_map(|c| self.lens.see(*c)).collect();
            if on_screen.len() < 4 {
                continue;
            }
            let lit = 0.35 + 0.65 * dot(facing(skin, mid), light).max(0.0);
            let colour = faint(blend(self.ground, body, lit), 0.5);
            let first = mesh.vertices.len() as u32;
            for at in on_screen {
                mesh.colored_vertex(at, colour);
            }
            mesh.add_triangle(first, first + 1, first + 2);
            mesh.add_triangle(first, first + 2, first + 3);
        }
        self.painter.add(Shape::mesh(mesh));
        // What has been sprayed lies on its body, and the wires of the mesh over that.
        paint();
        let wire = if self.p.dark {
            self.p.text2
        } else {
            self.p.text3
        };
        // The side of it that is towards the camera is one run of strips, and the side that
        // is away another: where each begins, and how many strips it is.
        let run_of = |want: bool| -> (usize, usize) {
            let count = seen.iter().filter(|s| **s == want).count();
            if count == 0 || count == ROUND {
                return (0, count);
            }
            let start = (0..ROUND)
                .find(|k| seen[*k] == want && seen[(*k + ROUND - 1) % ROUND] != want)
                .unwrap_or(0);
            (start, count)
        };
        let runs = [(run_of(false), 0.28), (run_of(true), 1.0)];
        let ring = |z: f32, width: f32, alpha: f32| {
            for ((start, count), share) in runs {
                if count > 0 {
                    let run: Vec<P3> = (0..=count)
                        .map(|k| skin.point(turn(start + k), z))
                        .collect();
                    self.path(&run, width, faint(wire, alpha * share));
                }
            }
        };
        // Its top, if the camera is above it.
        if self.lens.eye[2] > skin.high {
            let rim: Vec<Pos2> = (0..ROUND)
                .filter_map(|k| self.lens.see(skin.point(turn(k), skin.high)))
                .collect();
            if rim.len() == ROUND {
                self.painter.add(Shape::convex_polygon(
                    rim,
                    faint(blend(self.ground, body, 0.9), 0.5),
                    Stroke::NONE,
                ));
            }
            for k in (0..ROUND / 2).step_by(4) {
                self.line(
                    skin.point(turn(k), skin.high),
                    skin.point(-turn(k), skin.high),
                    1.0,
                    faint(wire, 0.22),
                );
            }
        }
        let rings = ((skin.high / 0.025).round() as usize).max(2);
        for n in 0..=rings {
            let z = skin.high * n as f32 / rings as f32;
            let edge = n == 0 || n == rings;
            ring(
                z,
                if edge { 1.5 } else { 1.0 },
                if edge { 0.85 } else { 0.38 },
            );
        }
        for k in (0..ROUND).step_by(2) {
            let alpha = if seen[k] || seen[(k + ROUND - 1) % ROUND] {
                0.38
            } else {
                0.1
            };
            self.line(
                skin.point(turn(k), 0.0),
                skin.point(turn(k), skin.high),
                1.0,
                faint(wire, alpha),
            );
        }
        // The heights it is painted between, marked on it.
        for z in [path.low, path.high] {
            ring(z, 1.0, 0.75);
        }
    }

    /// The two edges of the thing where its front meets its sides: an upright line down each.
    /// The front of the path and its two side parts are the front of the thing and its two
    /// sides; this arm cannot go round a corner, so the three lie along one face of the mesh,
    /// and the lines are where the corners are.
    fn corners(&self, picture: &Picture, skin: &Thing) {
        let Some(front) = picture.places.first() else {
            return;
        };
        let wire = if self.p.dark {
            self.p.text
        } else {
            self.p.text2
        };
        for across in [0.0, front.sheet.across] {
            let turn = front.sheet.turn(across);
            let towards = dot(
                facing(skin, turn),
                sub(self.lens.eye, skin.point(turn, skin.high / 2.0)),
            ) > 0.0;
            self.line(
                skin.point(turn, 0.0),
                skin.point(turn, skin.high),
                1.6,
                faint(wire, if towards { 0.85 } else { 0.25 }),
            );
        }
    }

    /// What has been sprayed: each stroke a band on the skin of the thing, thick in its middle
    /// and thin at its edges, twice as wide as the strokes are apart, so that each overlaps the
    /// one before by half, as a painter lays them.
    fn paint(&self, picture: &Picture, skin: &Thing, painted: &[[f32; 2]; 3], under: bool) {
        let mut mesh = Mesh::default();
        for (index, place) in picture.places.iter().enumerate().take(3) {
            for (which, road) in place.roads.iter().enumerate() {
                let colour = if which == 0 {
                    self.p.red
                } else {
                    self.p.yellow
                };
                // Half the width of a band: how far apart the strokes of this road are here.
                let strokes = road.stretches.iter().filter(|s| s.stroke).count();
                let mut ups = road.stretches.iter().filter(|s| s.stroke);
                let gap = if which == 0 {
                    picture.gap
                } else {
                    match (ups.next(), ups.next()) {
                        (Some(a), Some(b)) => (b.points[0].0 - a.points[0].0).abs(),
                        _ => place.sheet.across / (strokes.max(2) - 1) as f32,
                    }
                }
                .clamp(0.004, 0.06);
                // (On a light ground a coat has to be thicker to show as much.)
                let thicker = if self.p.dark { 1.0 } else { 1.3 };
                for (so_far, strength) in [
                    (if under { WHOLE } else { 0.0 }, 0.15 * thicker),
                    (painted[index][which], 0.32 * thicker),
                ] {
                    for stretch in road.stretches.iter().filter(|s| s.stroke) {
                        if so_far <= stretch.from {
                            break;
                        }
                        let to = so_far.min(stretch.to);
                        let share = (to - stretch.from) / (stretch.to - stretch.from).max(1e-9);
                        // Every centimetre or so along the stroke, a rib across the band.
                        let steps = (((to - stretch.from) / 0.01).ceil() as usize).clamp(1, 80);
                        let mut before: Option<u32> = None;
                        for k in 0..=steps {
                            let mut at = stretch
                                .at(stretch.from + (to - stretch.from) * k as f32 / steps as f32);
                            // (Where a place meets its neighbour a stroke across stops a little
                            // short of the edge and its turn takes the tool the rest of the way:
                            // the paint is laid right up to the edge, and no further.)
                            if which == 0 && (k == 0 || (k == steps && share >= 1.0)) {
                                let across = place.sheet.across;
                                if at.0 < MEETS_M {
                                    at.0 = 0.0;
                                } else if across - at.0 < MEETS_M {
                                    at.0 = across;
                                }
                            }
                            let turn = place.sheet.turn(at.0);
                            let away = dot(
                                facing(skin, turn),
                                sub(self.lens.eye, skin.point(turn, at.1)),
                            ) <= 0.0;
                            let rib: [P3; 3] = if which == 0 {
                                [
                                    skin.point(turn, (at.1 - gap).max(0.0)),
                                    skin.point(turn, at.1),
                                    skin.point(turn, (at.1 + gap).min(skin.high)),
                                ]
                            } else {
                                [
                                    // (A band keeps to its own place: at the edge it is half a band.)
                                    skin.point(place.sheet.turn((at.0 - gap).max(0.0)), at.1),
                                    skin.point(turn, at.1),
                                    skin.point(
                                        place.sheet.turn((at.0 + gap).min(place.sheet.across)),
                                        at.1,
                                    ),
                                ]
                            };
                            let seen: Vec<Pos2> =
                                rib.iter().filter_map(|c| self.lens.see(*c)).collect();
                            if seen.len() < 3 {
                                before = None;
                                continue;
                            }
                            // (The end of a stroke that is under way is soft too.)
                            let end = if share < 1.0 && k == steps { 0.0 } else { 1.0 };
                            let thick = strength * if away { 0.3 } else { 1.0 } * end;
                            let first = mesh.vertices.len() as u32;
                            mesh.colored_vertex(seen[0], Color32::TRANSPARENT);
                            mesh.colored_vertex(seen[1], coat(colour, thick));
                            mesh.colored_vertex(seen[2], Color32::TRANSPARENT);
                            if let Some(b) = before {
                                for side in 0..2 {
                                    mesh.add_triangle(b + side, b + side + 1, first + side);
                                    mesh.add_triangle(b + side + 1, first + side + 1, first + side);
                                }
                            }
                            before = Some(first);
                        }
                    }
                }
            }
        }
        if !mesh.vertices.is_empty() {
            self.painter.add(Shape::mesh(mesh));
        }
    }

    /// The roads the tool takes: thin, with an arrowhead where each stroke ends; what is done
    /// fainter than what is to come; and the names of the three places over them.
    fn roads(
        &self,
        picture: &Picture,
        painted: &[[f32; 2]; 3],
        at: Option<SprayAt>,
        font: &FontId,
    ) {
        let here = at.and_then(|at| at.place);
        for (index, place) in picture.places.iter().enumerate().take(3) {
            let lit = match (at, here) {
                (None, _) => 0.75,
                (Some(_), Some(now)) if now == index => 1.0,
                _ => 0.3,
            };
            for (which, road) in place.roads.iter().enumerate() {
                let colour = if which == 0 {
                    self.p.red
                } else {
                    self.p.yellow
                };
                for stretch in &road.stretches {
                    let done = stretch.to <= painted[index][which];
                    let alpha = lit
                        * match (done, stretch.stroke) {
                            (true, _) => 0.14,
                            (false, true) => 0.62,
                            (false, false) => 0.3,
                        };
                    let points: Vec<P3> = stretch
                        .points
                        .iter()
                        .map(|pt| place.sheet.point(*pt))
                        .collect();
                    self.path(&points, 1.0, faint(colour, alpha));
                    if stretch.stroke && !done && lit > 0.5 && points.len() > 1 {
                        let last = points.len() - 1;
                        self.arrowhead(
                            points[last - 1],
                            points[last],
                            3.5,
                            faint(colour, (alpha + 0.2).min(1.0)),
                        );
                    }
                }
            }
            // Where its first stroke begins.
            if let Some(first) = place.roads[0].stretches.first() {
                if let Some(seen) = self.lens.see(place.sheet.point(first.points[0])) {
                    self.painter.circle_stroke(
                        seen,
                        3.5,
                        Stroke::new(1.5_f32, faint(self.p.red, lit)),
                    );
                }
            }
            // Its name, over the middle of it.
            let middle = place
                .sheet
                .point((place.sheet.across / 2.0, picture.thing.high + 0.055));
            if let Some(seen) = self.lens.see(middle) {
                let name = ["front", "1  left side", "2  right side"][index];
                self.painter.text(
                    seen,
                    Align2::CENTER_CENTER,
                    name,
                    font.clone(),
                    if here == Some(index) {
                        self.p.green
                    } else {
                        self.p.text2
                    },
                );
            }
        }
    }

    /// A round bar of the arm from one point to another: an outline with the ground showing
    /// through it, like the rest of the mesh.
    fn bar(&self, a: P3, b: P3, radius: f32, edge: Color32) {
        let Some(ends) = self.lens.line(a, b) else {
            return;
        };
        let depth = self.lens.depth(between(a, b, 0.5));
        let width = (2.0 * self.lens.points(radius, depth)).max(2.5);
        let edge = self.haze(edge, depth);
        self.painter
            .line_segment(ends, Stroke::new(width + 2.4, edge));
        self.painter
            .line_segment(ends, Stroke::new(width, blend(self.ground, edge, 0.2)));
    }

    fn knuckle(&self, at: P3, radius: f32, edge: Color32) {
        if let Some(seen) = self.lens.see(at) {
            let depth = self.lens.depth(at);
            let r = self.lens.points(radius, depth).max(2.5);
            let edge = self.haze(edge, depth);
            self.painter.circle(
                seen,
                r,
                blend(self.ground, edge, 0.2),
                Stroke::new(1.3_f32, edge),
            );
            self.painter.circle_filled(seen, (r * 0.3).max(1.0), edge);
        }
    }

    /// The arm's shadow on the floor, straight down.
    fn shadow(&self, arm: &Arm) {
        let dark = faint(Color32::BLACK, if self.p.dark { 0.35 } else { 0.12 });
        for pair in arm.joints.windows(2).skip(1) {
            let (a, b) = ([pair[0][0], pair[0][1], 0.0], [pair[1][0], pair[1][1], 0.0]);
            if let Some(ends) = self.lens.line(a, b) {
                let width = self
                    .lens
                    .points(0.03, self.lens.depth(between(a, b, 0.5)))
                    .max(2.0);
                self.painter.line_segment(ends, Stroke::new(width, dark));
            }
        }
    }

    /// The arm: its base (which turns), its three links, and its hand with the jaw as far open
    /// and the wrist as far round as they are.
    fn arm(&self, arm: &Arm) {
        let edge = if arm.answering {
            self.p.text
        } else {
            self.p.text3
        };
        let [foot, shoulder, elbow, wrist, tip] = arm.joints;
        // The base: a drum on the floor, with marks on it that go round as it turns.
        let (drum, tall) = (0.046f32, 0.058f32);
        let turned = -arm.base_deg.to_radians();
        let rim = |z: f32| -> Vec<P3> {
            (0..=28)
                .map(|k| {
                    let a = turned + std::f32::consts::TAU * k as f32 / 28.0;
                    [drum * a.cos(), drum * a.sin(), z]
                })
                .collect()
        };
        let (low, high) = (rim(0.0), rim(tall));
        self.path(&low, 1.3, faint(edge, 0.8));
        for k in (0..28).step_by(4) {
            self.line(low[k], high[k], 1.0, faint(edge, 0.55));
        }
        self.path(&high, 1.3, faint(edge, 0.8));
        self.line(
            [0.0, 0.0, tall],
            [drum * turned.cos(), drum * turned.sin(), tall],
            1.5,
            self.p.green,
        );
        // The links, the further ones first when the arm points at the camera.
        let mut bars = [
            ([foot[0], foot[1], tall], shoulder, 0.02f32),
            (shoulder, elbow, 0.016),
            (elbow, wrist, 0.014),
        ];
        bars.sort_by(|a, b| {
            let depth = |bar: &(P3, P3, f32)| self.lens.depth(between(bar.0, bar.1, 0.5));
            depth(b).total_cmp(&depth(a))
        });
        for (a, b, radius) in bars {
            self.bar(a, b, radius, edge);
        }
        for (at, radius) in [(shoulder, 0.016), (elbow, 0.014), (wrist, 0.012)] {
            self.knuckle(at, radius, if arm.answering { self.p.accent } else { edge });
        }
        // The hand: its body, and two jaws. The fixed one runs out to the tool's tip; the other
        // is hinged where the body ends and stands as far off it as the gripper is open. Both
        // are flat, so that the turn of the wrist shows.
        let (tool, across, opens) = arm.hand();
        let reach = length(sub(tip, wrist));
        let root = add(wrist, mul(tool, reach * 0.56));
        self.bar(wrist, root, 0.012, edge);
        let jaw = |from: P3, to: P3, colour: Color32| {
            let outline = [
                add(from, mul(across, 0.011)),
                add(to, mul(across, 0.005)),
                add(to, mul(across, -0.005)),
                add(from, mul(across, -0.011)),
                add(from, mul(across, 0.011)),
            ];
            self.path(&outline, 1.4, colour);
            self.line(from, to, 1.0, faint(colour, 0.5));
        };
        jaw(add(root, mul(opens, -0.007)), tip, edge);
        let swung = (arm.open * 62.0).to_radians();
        let way = add(mul(tool, swung.cos()), mul(opens, swung.sin()));
        let hinge = add(root, mul(opens, 0.007));
        jaw(
            hinge,
            add(hinge, mul(way, reach * 0.42)),
            if arm.open > 0.5 { self.p.green } else { edge },
        );
        self.knuckle(root, 0.008, edge);
    }

    /// The spray itself: a cone out of the tool the way the tool points, as far as the skin of
    /// the thing if it meets it, with drops flying down it; the stretch of road just behind the
    /// tool and just ahead of it, bright, with an arrowhead the way it is going; and a ring where
    /// the tool is asked to be at this moment. Gives that last point back.
    fn spray(
        &self,
        picture: &Picture,
        skin: &Thing,
        arm: &Arm,
        at: SprayAt,
        time: f64,
    ) -> Option<P3> {
        let place = picture.places.get(at.place?)?;
        let (which, along) = at.along?;
        let road = place.roads.get(which)?;
        let colour = if which == 0 {
            self.p.red
        } else {
            self.p.yellow
        };
        let on_road = |along: f32| -> Option<P3> { road.at(along).map(|pt| place.sheet.point(pt)) };
        let mark = on_road(along)?;
        // Behind it, fading; ahead of it, bright.
        let tail: Vec<P3> = (0..=12)
            .filter_map(|k| on_road((along - 0.10 + 0.10 * k as f32 / 12.0).max(0.0)))
            .collect();
        for (k, pair) in tail.windows(2).enumerate() {
            let t = (k + 1) as f32 / 12.0;
            self.line(
                pair[0],
                pair[1],
                1.0 + 2.0 * t,
                faint(self.p.text, 0.75 * t),
            );
        }
        let ahead: Vec<P3> = (0..=8)
            .filter_map(|k| on_road((along + 0.05 * k as f32 / 8.0).min(road.length)))
            .collect();
        self.path(&ahead, 2.0, faint(self.p.green, 0.9));
        if ahead.len() > 1 && length(sub(ahead[ahead.len() - 1], ahead[0])) > 0.004 {
            self.arrowhead(
                ahead[ahead.len() - 2],
                ahead[ahead.len() - 1],
                8.0,
                self.p.green,
            );
        }
        if let Some(seen) = self.lens.see(mark) {
            self.painter
                .circle_stroke(seen, 5.0, Stroke::new(1.5_f32, self.p.green));
        }
        // (On hold, or waiting for a joint: the mark is there, and nothing is being sprayed.)
        if at.waiting {
            return Some(mark);
        }
        // The cone, from the tip of the tool as the servos have it.
        let tip = arm.joints[4];
        let (tool, across, opens) = arm.hand();
        let (a, b) = (skin.radius, skin.radius * skin.wide);
        let (ox, oy) = (tip[0] - skin.centre(), tip[1]);
        let (qa, qb, qc) = (
            tool[0] * tool[0] / (a * a) + tool[1] * tool[1] / (b * b),
            2.0 * (ox * tool[0] / (a * a) + oy * tool[1] / (b * b)),
            ox * ox / (a * a) + oy * oy / (b * b) - 1.0,
        );
        let root = qb * qb - 4.0 * qa * qc;
        let meets = if root >= 0.0 && qa > 1e-9 {
            Some((-qb - root.sqrt()) / (2.0 * qa)).filter(|s| *s > 0.0 && *s < 0.14)
        } else {
            None
        };
        let throw = meets.unwrap_or(THROW_M);
        let wide = throw * CONE_DEG.to_radians().tan() + 0.003;
        let end = add(tip, mul(tool, throw));
        let rim: Vec<P3> = (0..=20)
            .map(|k| {
                let (sin, cos) = (std::f32::consts::TAU * k as f32 / 20.0).sin_cos();
                add(end, add(mul(across, wide * cos), mul(opens, wide * sin)))
            })
            .collect();
        let mist = blend(colour, Color32::WHITE, 0.55);
        if let Some(apex) = self.lens.see(tip) {
            let seen: Vec<Pos2> = rim.iter().filter_map(|c| self.lens.see(*c)).collect();
            if seen.len() == rim.len() {
                let mut mesh = Mesh::default();
                mesh.colored_vertex(apex, faint(mist, 0.55));
                for at in &seen {
                    mesh.colored_vertex(*at, faint(mist, if meets.is_some() { 0.10 } else { 0.0 }));
                }
                for k in 1..seen.len() as u32 {
                    mesh.add_triangle(0, k, k + 1);
                }
                self.painter.add(Shape::mesh(mesh));
                if meets.is_some() {
                    self.painter.add(Shape::closed_line(
                        seen,
                        Stroke::new(1.0_f32, faint(mist, 0.55)),
                    ));
                }
            }
        }
        // Drops: each on its own line down the cone, over and over.
        for n in 0..34u32 {
            let chance = |salt: u32| -> f32 {
                let x = (n
                    .wrapping_mul(2654435761)
                    .wrapping_add(salt.wrapping_mul(40503)))
                    >> 8;
                (x % 10007) as f32 / 10007.0
            };
            let gone = ((time * 3.2) as f32 * (0.7 + 0.6 * chance(1)) + chance(2)).fract();
            let (sin, cos) = (std::f32::consts::TAU * chance(3)).sin_cos();
            let off = wide * chance(4).sqrt();
            let to = add(end, add(mul(across, off * cos), mul(opens, off * sin)));
            if let Some(seen) = self.lens.see(between(tip, to, gone)) {
                let fade = if meets.is_some() { 1.0 } else { 1.0 - gone };
                self.painter
                    .circle_filled(seen, 1.0 + 0.8 * gone, faint(mist, 0.85 * fade));
            }
        }
        Some(mark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_puts_what_it_looks_at_in_the_middle_and_the_left_on_the_left() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 400.0));
        // From behind the arm, a little up.
        let camera = Camera {
            round: 0.0,
            up: 20.0,
            far: 0.8,
            aim: [0.2, 0.0, 0.1],
        };
        let lens = Lens::new(&camera, rect);
        let middle = lens.see(camera.aim).unwrap();
        assert!((middle - rect.center()).length() < 0.01);
        assert!((lens.depth(camera.aim) - 0.8).abs() < 1e-4);
        // The arm's left is on the left of the screen, and up is up.
        assert!(lens.see([0.2, 0.1, 0.1]).unwrap().x < middle.x - 20.0);
        assert!(lens.see([0.2, 0.0, 0.2]).unwrap().y < middle.y - 20.0);
        // Something further off is drawn smaller.
        let near = lens.see([0.1, 0.1, 0.1]).unwrap().x - lens.see([0.1, 0.0, 0.1]).unwrap().x;
        let far = lens.see([0.5, 0.1, 0.1]).unwrap().x - lens.see([0.5, 0.0, 0.1]).unwrap().x;
        assert!(near.abs() > far.abs() * 1.3);
        // Seen from the arm's right, what is in front of the arm is on the right.
        let side = Lens::new(
            &Camera {
                round: 90.0,
                ..camera
            },
            rect,
        );
        assert!(side.see([0.4, 0.0, 0.1]).unwrap().x > side.see([0.0, 0.0, 0.1]).unwrap().x);
        // Behind the camera there is nothing to see; a line that goes there is cut short.
        assert!(lens.see([-2.0, 0.0, 0.1]).is_none());
        assert!(lens.line([-2.0, 0.0, 0.1], [0.2, 0.0, 0.1]).is_some());
        assert!(lens.line([-2.0, 0.0, 0.1], [-3.0, 0.0, 0.1]).is_none());
    }

    #[test]
    fn what_the_spray_has_been_over_stays_painted_until_the_next_one_begins() {
        let mut scene = Scene::default();
        let at = |coat, place, along| {
            Some(SprayAt {
                coat,
                place,
                along,
                waiting: false,
            })
        };
        scene.keep_up(at(1, Some(0), Some((0, 0.30))));
        scene.keep_up(at(1, Some(0), Some((0, 0.45))));
        assert_eq!(scene.painted(0, 0), 0.45);
        // Gone back to take a pass up again: what was painted is still painted.
        scene.keep_up(at(1, Some(0), Some((0, 0.20))));
        assert_eq!(scene.painted(0, 0), 0.45);
        // On to the strokes up and down: the strokes across are all done. And at the next place,
        // so is all of this one, though the picture never saw it done.
        scene.keep_up(at(1, Some(0), Some((1, 0.10))));
        assert_eq!(scene.painted(0, 0), WHOLE);
        scene.keep_up(at(1, Some(2), None));
        assert_eq!((scene.painted(1, 1), scene.painted(2, 0)), (WHOLE, 0.0));
        // Switched off: it stays to be looked at.
        scene.keep_up(None);
        assert_eq!(scene.painted(1, 1), WHOLE);
        // The next loop goes over a coat that is there; a new spray starts from nothing.
        scene.keep_up(at(1, Some(0), Some((0, 0.05))));
        assert_eq!(
            (scene.painted(0, 0), scene.painted(1, 1), scene.under),
            (0.05, 0.0, false)
        );
        scene.keep_up(at(2, Some(0), Some((0, 0.02))));
        assert_eq!((scene.painted(0, 0), scene.under), (0.02, true));
    }

    #[test]
    fn between_two_samples_the_arm_and_the_mark_go_on_at_the_same_rate() {
        let at = |along| {
            Some(SprayAt {
                coat: 1,
                place: Some(0),
                along: Some((0, along)),
                waiting: false,
            })
        };
        let first = Instant::now();
        let tick = std::time::Duration::from_millis(10);
        let mut scene = Scene::default();
        let one = |_: u8| Some(1000);
        let two = |_: u8| Some(1012);
        scene.take_in(
            &[1, 2],
            &Live {
                position: &one,
                at: at(0.100),
                stamp: Some(first),
            },
        );
        let live = Live {
            position: &two,
            at: at(0.1025),
            stamp: Some(first + tick),
        };
        // (The same sample handed in twice, as it is when a frame comes before the next one,
        // counts once.)
        scene.take_in(&[1, 2], &live);
        scene.take_in(&[1, 2], &live);
        // Half a step after the last sample: half a step further on, both of them.
        let (positions, mark) = scene.present(&[1, 2], &live, first + tick + tick / 2);
        assert_eq!(positions, vec![(1, 1018.0), (2, 1018.0)]);
        let (_, along) = mark.unwrap().along.unwrap();
        assert!((along - 0.10375).abs() < 1e-6, "{along}");
        // At the moment of the sample itself, exactly the sample.
        let (positions, mark) = scene.present(&[1, 2], &live, first + tick);
        assert_eq!(positions[0], (1, 1012.0));
        assert_eq!(mark.unwrap().along, Some((0, 0.1025)));
        // Never more than a step and a half on; and if the samples have stopped coming, or
        // the spray has gone to another road, nothing is made up.
        let (positions, _) = scene.present(&[1, 2], &live, first + tick * 3);
        assert_eq!(positions[0], (1, 1030.0));
        let (positions, mark) = scene.present(&[1, 2], &live, first + tick * 20);
        assert_eq!(positions[0], (1, 1012.0));
        assert_eq!(mark.unwrap().along, Some((0, 0.1025)));
        let other = Live {
            position: &two,
            at: Some(SprayAt {
                coat: 1,
                place: Some(0),
                along: Some((1, 0.0)),
                waiting: false,
            }),
            stamp: Some(first + tick * 2),
        };
        scene.take_in(&[1, 2], &other);
        let (_, mark) = scene.present(&[1, 2], &other, first + tick * 2 + tick / 2);
        assert_eq!(mark.unwrap().along, Some((1, 0.0)));
    }
}
