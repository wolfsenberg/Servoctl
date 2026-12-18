//! The Spray tab's picture: the arm, the object hung in front of it and the strokes over it, in
//! three dimensions, drawn afresh every frame from what the servos last said.
//!
//! It only draws. It is given the arm's settings and what the control loop last gave out (where
//! every servo is, and how far along its loop the spray is), and works the rest out for itself
//! with the very functions the spray lays its trails with. It asks the loop for nothing and can
//! never hold it up. Nothing in it is a recording, or an animation of what ought to happen: the
//! arm in the picture is where the servos said the arm was, a few hundredths of a second ago.
//!
//! **What is drawn.** A spray cell laid out after the one the team modelled ("Powder arm"), in a
//! bright, even light whatever the app's own appearance, at the size of this arm: a hall with
//! corrugated walls, a band of green glass, black columns and orange beams; a concrete floor; a
//! white booth on a concrete footing with a wide door towards the arm framed dark, the panel
//! hanging in the doorway from just under its top to just over the booth's floor, filter panels
//! behind it either side and two more let into the booth's right side, and DANGER and CAUTION
//! signs; an orange overhead conveyor right through the booth on black frames, the next part (a
//! white box) waiting on it outside; a raised, taped platform running up to the booth with the
//! arm's low pedestal on it; and things about the shop. **The arm is the arm as it has
//! always been drawn here** (grey printed links, dark servo blocks, blue rings, shaded hard):
//! the cell is the team's, the arm is the SO-101. The work is a board hung from the conveyor,
//! as wide, tall and thick as it is set, drawn where the spray lands: it turns a quarter of the
//! way round between faces, as the spray says it has, and the paint stays on each face as the
//! strokes laid it. The spray is a cone the way the tool really points. Every solid face is laid
//! down far to near in one pass, so what is nearer covers what is further; what the camera is
//! beyond (a wall, a frame, the roof) is cut away so the work stays in sight.

use crate::arm::ArmConfig;
use crate::controller::{
    picture, skeleton, Board, Coverage, FaceCover, Picture, SprayAt, BY_HAND, COVERS_M, PLACES,
};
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
    ("Corner", 14.0, 20.0),
    ("Behind", 0.0, 22.0),
    ("Side", 90.0, 12.0),
    ("Top", 0.0, 86.0),
    ("Facing", 180.0, 16.0),
];
const NEAREST: f32 = 0.22;
const FURTHEST: f32 = 2.4;

/// The camera with what it needs to put a point of the scene on the screen.
#[derive(Clone, PartialEq)]
pub struct Lens {
    eye: P3,
    ahead: P3,
    right: P3,
    above: P3,
    focal: f32,
    centre: Pos2,
    /// How many of the camera's figures one of the drawing's is: 1 as a rule. In the LiDAR's
    /// room the camera and the cell are in the Spray tab's figures, and the room and its people
    /// are drawn in metres, `1 / factory_scale` of a figure each.
    unit: std::cell::Cell<f32>,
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
            unit: std::cell::Cell::new(1.0),
        }
    }

    /// Where the camera is, in the drawing's figures.
    pub fn eye(&self) -> P3 {
        mul(self.eye, 1.0 / self.unit.get())
    }

    /// What is drawn next is in figures `unit` of the camera's metres each.
    pub fn set_unit(&self, unit: f32) {
        self.unit.set(unit);
    }

    pub fn unit(&self) -> f32 {
        self.unit.get()
    }

    /// How far in front of the camera a point is (metres).
    pub fn depth(&self, p: P3) -> f32 {
        dot(sub(mul(p, self.unit.get()), self.eye), self.ahead)
    }

    /// Where on the screen a point is; none if it is behind the camera.
    pub fn see(&self, p: P3) -> Option<Pos2> {
        let v = sub(mul(p, self.unit.get()), self.eye);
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
    /// What is painted of the object in front of the arm, square by square (see `touch.rs`).
    pub cover: Option<Arc<Coverage>>,
    /// What the LiDAR sees, while it is on: drawn in the cell with everything else.
    pub lidar: Option<Arc<crate::lidar::Picture>>,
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
    /// The objects on the conveyor, each with what has been painted on it.
    objects: [Coat; LINE_OBJECTS],
    /// And what was painted on each by hand, square by square: the last that was heard of it
    /// while it was the one in front of the arm.
    covers: [Option<Arc<Coverage>>; LINE_OBJECTS],
    /// The squares of each object as they were last laid (see `paint_shapes`).
    paint: [Option<PaintMemo>; LINE_OBJECTS],
    /// The settings the layout was last asked for, and their key, so that the key is not made
    /// again every frame.
    settings: Option<(Vec<crate::arm::ServoCal>, crate::arm::SprayConfig, String)>,
    /// Which of them the spray is painting (or last painted).
    current: usize,
    /// What the plan went over without the spray painting it (see `Bare`).
    bare: Vec<Bare>,
    /// Where the mark last was on a road (face, road, metres along), and whether the spray
    /// was painting there; and whether it has been off the road since.
    laid: Option<(usize, usize, f32, bool)>,
    broke: bool,
    /// How many objects the conveyor has carried through the booth in all, as it is drawn
    /// (between two whole numbers while it moves); and how many it had carried when the spray
    /// that is on was switched on.
    moved: f32,
    carried: f32,
    /// How far round the object is drawn, in quarter turns from its front facing the arm; and,
    /// while the spray is off, how far round it has been asked to be shown ("Turn object").
    facing: f32,
    facing_to: f32,
    coat: u32,
    spraying: bool,
    /// The last two things the control loop gave out. It gives out a hundred a second and the
    /// screen is drawn when it is drawn, so a frame mostly falls between two of them: the arm
    /// and the mark are drawn where they are at the moment of the frame, by going on from the
    /// last sample at the rate of the last step. Both by the same clock, so they keep pace.
    samples: VecDeque<Sample>,
    /// Where the tool's tip has really been these last few seconds, for the fading ribbon,
    /// and how far it was from its mark there (metres; NaN when there was no mark).
    trail: VecDeque<(Instant, P3, f32)>,
    /// Whether the ribbon is drawn at all (the Spray tab's "Show the tool's path").
    pub trail_on: bool,
    /// The LiDAR's picture: the arm at a factory arm's size on a factory floor at its real
    /// size, with people about it (see `factory_site`), in place of the hall.
    pub room: bool,
}

impl Default for Scene {
    fn default() -> Self {
        Scene {
            camera: Scene::home(),
            going: None,
            worked_out: None,
            working: None,
            objects: [Coat::default(); LINE_OBJECTS],
            covers: Default::default(),
            paint: Default::default(),
            settings: None,
            current: 0,
            bare: Vec::new(),
            laid: None,
            broke: false,
            moved: 0.0,
            carried: 0.0,
            facing: 0.0,
            facing_to: 0.0,
            coat: 0,
            spraying: false,
            samples: VecDeque::new(),
            trail: VecDeque::new(),
            trail_on: true,
            room: false,
        }
    }
}

/// How far behind the moment of the frame the picture is drawn: two of the control loop's ticks
/// and a half, so a frame always falls between two samples already in hand.
const SHOWN_LATE: std::time::Duration = crate::glide::SHOWN_LATE;
/// How many of the control loop's samples are kept to draw from (an eighth of a second).
const KEPT_SAMPLES: usize = 12;
/// What is written in place of the picture while the first layout is being worked out.
const WORKING: &str = "Working out what this arm can reach…";
/// All there is of a road.
const WHOLE: f32 = f32::MAX;
/// A stroke that ends within this of the edge of its place is painted up to the edge (metres).
const MEETS_M: f32 = 0.03;
/// How far the spray carries, if it meets nothing (metres), and half the angle of its cone.
const THROW_M: f32 = 0.07;
const CONE_DEG: f32 = 15.0;
/// How long the ribbon of where the tool's tip has really been lasts (seconds).
const RIBBON_S: f32 = 2.5;
/// The one light everything solid is shaded by (towards it), unit length.
const LIGHT: P3 = [-0.4635, 0.515, 0.7211];
/// The base drum.
const DRUM_R: f32 = 0.046;
const DRUM_TALL: f32 = 0.058;

impl Scene {
    /// Draw the tool's path or not; switched off, what there was of it is forgotten.
    pub fn set_trail(&mut self, on: bool) {
        if self.trail_on != on {
            self.trail_on = on;
            if !on {
                self.trail.clear();
            }
        }
    }

    fn home() -> Camera {
        Camera {
            round: VIEWS[0].1,
            up: VIEWS[0].2,
            far: 0.9,
            aim: [0.22, -0.02, 0.12],
        }
    }

    /// The LiDAR's picture: the factory floor round the arm, at its real size (see `room`).
    pub fn factory() -> Scene {
        Scene {
            room: true,
            camera: Scene::room_home(),
            ..Default::default()
        }
    }

    /// (In the cell's figures, as every camera is: the floor is `factory_scale` metres to
    /// one.) From behind the arm and to one side, a little above head height: the arm, whoever
    /// walks up to it, and the fields on the floor round it.
    fn room_home() -> Camera {
        Camera {
            round: 28.0,
            up: 20.0,
            far: 2.3,
            aim: [0.1, 0.0, 0.22],
        }
    }

    fn home_camera(&self) -> Camera {
        if self.room {
            Scene::room_home()
        } else {
            Scene::home()
        }
    }

    /// The layout for these settings. Working one out takes a sixth of a second or so (it looks
    /// for the biggest thing the arm can go round), which is too long to make a frame wait: it is
    /// done on a thread of its own when the settings change, and until it is ready the picture
    /// goes on being drawn from the one before.
    fn picture(&mut self, ui: &Ui, config: &ArmConfig) -> Made {
        // The key is made again only when the settings have changed, not on every frame.
        let settled = self.settings.as_ref().is_some_and(|(servos, spray, _)| {
            *servos == config.servos && *spray == config.spray
        });
        if !settled {
            let key = serde_json::to_string(&(&config.servos, &config.spray)).unwrap_or_default();
            self.settings = Some((config.servos.clone(), config.spray.clone(), key));
        }
        let key = self.settings.as_ref().map(|s| s.2.clone()).unwrap_or_default();
        if let Some((asked, answer)) = &self.working {
            if let Ok(made) = answer.try_recv() {
                self.worked_out = Some((asked.clone(), made));
                self.working = None;
                // Another layout: what was painted on the last one is not on this one.
                self.objects = [Coat::default(); LINE_OBJECTS];
                self.covers = Default::default();
                self.bare.clear();
                self.laid = None;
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
        while self.samples.len() > KEPT_SAMPLES {
            self.samples.pop_front();
        }
    }

    /// Where every servo is and where the spray is on its loop, as the picture shows them at the
    /// moment `now`: as they were `SHOWN_LATE` before it, found between the two samples either
    /// side of that moment. Drawing a little in the past is what makes it smooth: every frame
    /// falls between two real samples, so nothing is guessed and nothing has to be taken back
    /// when the next sample says otherwise, however unevenly the samples and the frames come.
    /// The arm and the mark are found at the same moment the same way, so they keep pace 1:1.
    /// If the samples have stopped, the last is shown as it is.
    fn present(&self, ids: &[u8], live: &Live, now: Instant) -> (Vec<(u8, f32)>, Option<SprayAt>) {
        let plain = || -> Vec<(u8, f32)> {
            ids.iter()
                .filter_map(|id| (live.position)(*id).map(|at| (*id, at as f32)))
                .collect()
        };
        let (Some(first), Some(last)) = (self.samples.front(), self.samples.back()) else {
            return (plain(), live.at);
        };
        let Some(shown) = now.checked_sub(SHOWN_LATE) else {
            return (last.positions.clone(), last.at);
        };
        if shown >= last.when || self.samples.len() < 2 {
            return (last.positions.clone(), last.at);
        }
        if shown <= first.when {
            return (first.positions.clone(), first.at);
        }
        let k = self
            .samples
            .iter()
            .position(|s| s.when > shown)
            .unwrap_or(self.samples.len() - 1)
            .max(1);
        let (a, b) = (&self.samples[k - 1], &self.samples[k]);
        let step = b.when.duration_since(a.when).as_secs_f32();
        let f = if step > 1e-6 {
            (shown.duration_since(a.when).as_secs_f32() / step).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // (A gap of more than a tenth of a second is a stall, not a motion: no sliding over it.)
        if step > 0.1 {
            let s = if f < 0.5 { a } else { b };
            return (s.positions.clone(), s.at);
        }
        let positions = b
            .positions
            .iter()
            .map(|(id, at)| {
                let was = a.positions.iter().find(|p| p.0 == *id).map(|p| p.1);
                // (A reading that leaps is a servo read afresh, not one that flew.)
                match was {
                    Some(was) if (at - was).abs() < 300.0 => (*id, was + (at - was) * f),
                    _ => (*id, *at),
                }
            })
            .collect();
        // (The object turning: found between the two samples as everything else is.)
        let turned = |x: SprayAt, y: SprayAt| -> SprayAt {
            let mut shown = if f < 0.5 { x } else { y };
            if (y.facing - x.facing).abs() < 0.5 {
                shown.facing = x.facing + (y.facing - x.facing) * f;
            }
            if (y.moved - x.moved).abs() < 0.5 {
                shown.moved = x.moved + (y.moved - x.moved) * f;
            }
            shown
        };
        let at = match (a.at, b.at) {
            (Some(x), Some(y)) if x.along.is_none() && y.along.is_none() => Some(turned(x, y)),
            (Some(x), Some(mut y)) => match (x.along, y.along) {
                (Some((road, was)), Some((same, along)))
                    if x.coat == y.coat && x.place == y.place && road == same && along >= was =>
                {
                    y.along = Some((road, was + (along - was) * f));
                    y.waiting = if f < 0.5 { x.waiting } else { y.waiting };
                    Some(y)
                }
                _ => Some(if f < 0.5 { x } else { y }),
            },
            (x, y) => {
                if f < 0.5 {
                    x
                } else {
                    y
                }
            }
        };
        (positions, at)
    }

    /// Keep up with the spray: what it has been over stays painted, on the object it was
    /// painted on, wherever the conveyor has since carried that.
    fn keep_up(&mut self, at: Option<SprayAt>) {
        let Some(at) = at else {
            // Switched off: what was painted stays to be looked at, and the conveyor comes to
            // stand with an object in the booth (the nearest: see `turn_shown`).
            if self.spraying {
                self.carried = self.moved.round();
                self.current = self.in_booth();
            }
            self.spraying = false;
            return;
        };
        let object = |carried: f32, coat: u32| -> usize {
            ((carried.round() as i64 + coat.max(1) as i64 - 1).rem_euclid(LINE_OBJECTS as i64))
                as usize
        };
        if !self.spraying || at.coat < self.coat {
            // Switched on: it begins on the object that is in the booth, afresh.
            self.carried = self.moved.round();
            self.current = object(self.carried, at.coat);
            self.objects[self.current] = Coat::default();
            self.covers[self.current] = None;
            let now = self.current;
            self.bare.retain(|b| b.object != now);
            self.laid = None;
        } else if at.coat > self.coat {
            // The next object. One that has been round already has a coat on it.
            self.current = object(self.carried, at.coat);
            let had = &self.objects[self.current];
            let under = had.under || had.done.iter().flatten().any(|d| *d > 0.0);
            self.objects[self.current] = Coat {
                done: [[0.0; 2]; PLACES],
                under,
            };
            self.covers[self.current] = None;
            let now = self.current;
            self.bare.retain(|b| b.object != now);
            self.laid = None;
        }
        self.spraying = true;
        self.coat = at.coat;
        // The object is as far round as the spray says it is, and the conveyor as far on.
        self.facing = at.facing;
        self.facing_to = at.facing.round();
        self.moved = self.carried + at.moved;
        // By hand: the program's strokes are where they were; what is painted meanwhile is
        // kept square by square (see `covers`).
        if at.by_hand {
            self.broke = true;
            return;
        }
        let painted = &mut self.objects[self.current].done;
        // The conveyor carrying it away: it is done, all of it.
        if at.moving {
            *painted = [[WHOLE; 2]; PLACES];
        }
        // The object being turned: the face that was towards the arm is done, and those before.
        if at.turning {
            for done in 0..=(at.facing.floor().max(0.0) as usize).min(PLACES - 1) {
                painted[done] = [WHOLE; 2];
            }
        }
        if let Some(place) = at.place.filter(|p| *p < PLACES) {
            // The faces before this one are done, whether the picture was looked at or not.
            for done in 0..place {
                painted[done] = [WHOLE; 2];
            }
            if let Some((road, along)) = at.along {
                let road = road.min(1);
                if road == 1 {
                    painted[place][0] = WHOLE;
                }
                painted[place][road] = painted[place][road].max(along);
                // The paint is where the arm's spray really falls. The tool's tip is where the
                // servos read it to be; the spray covers its mark only while the tip is within
                // the cone's reach of it, and not while the spray is held. What the plan goes
                // over meanwhile is left bare; so is what it leaves out altogether (a pass the
                // arm could not get to). Gone over again with the spray on it, it is painted.
                let on = !at.waiting && at.off.is_none_or(|off| off <= COVERS_M);
                if let Some((p, r, was, was_on)) = self.laid.filter(|l| l.0 == place && l.1 == road)
                {
                    let _ = (p, r);
                    if along > was + 1e-4 {
                        if was_on && on && !self.broke {
                            self.painted_over(place, road, was, along);
                        } else {
                            self.left_bare(place, road, was, along);
                        }
                    }
                }
                self.laid = Some((place, road, along, on));
                self.broke = false;
            } else {
                self.broke = true;
            }
        } else {
            self.broke = true;
        }
    }

    /// The plan went over this much of a road of the object it is on without painting it.
    fn left_bare(&mut self, place: usize, road: usize, from: f32, to: f32) {
        let object = self.current;
        // (Joined to one it runs on from.)
        if let Some(last) = self.bare.iter_mut().rev().find(|b| {
            b.object == object
                && b.place == place
                && b.road == road
                && from <= b.to + 1e-4
                && to >= b.from - 1e-4
        }) {
            last.from = last.from.min(from);
            last.to = last.to.max(to);
            return;
        }
        if self.bare.len() >= 600 {
            self.bare.remove(0);
        }
        self.bare.push(Bare {
            object,
            place,
            road,
            from,
            to,
        });
    }

    /// And this much of it has been painted: it is bare no longer.
    fn painted_over(&mut self, place: usize, road: usize, from: f32, to: f32) {
        let object = self.current;
        let mut kept: Vec<Bare> = Vec::with_capacity(self.bare.len());
        for b in self.bare.drain(..) {
            if b.object != object
                || b.place != place
                || b.road != road
                || b.to <= from
                || b.from >= to
            {
                kept.push(b);
                continue;
            }
            if b.from < from {
                kept.push(Bare { to: from, ..b });
            }
            if b.to > to {
                kept.push(Bare { from: to, ..b });
            }
        }
        self.bare = kept;
    }

    /// (For the tests: as if the plan had gone over that much of a road without the spray.)
    #[cfg(test)]
    pub fn leave_bare(&mut self, place: usize, road: usize, from: f32, to: f32) {
        self.left_bare(place, road, from, to);
    }

    /// What of the object the spray is on was left bare, for the tests: of a road of a face,
    /// from where to where along it (metres).
    #[cfg(test)]
    fn bare_on(&self, place: usize, road: usize) -> Vec<(f32, f32)> {
        self.bare
            .iter()
            .filter(|b| b.object == self.current && b.place == place && b.road == road)
            .map(|b| (b.from, b.to))
            .collect()
    }

    /// Which of the objects on the conveyor is in the booth (or nearest to it).
    fn in_booth(&self) -> usize {
        (self.moved.round() as i64).rem_euclid(LINE_OBJECTS as i64) as usize
    }

    /// How much of the object the spray is on has been painted, for the tests: a road of a face.
    #[cfg(test)]
    pub fn painted(&self, place: usize, road: usize) -> f32 {
        self.objects[self.current].done[place][road]
    }

    /// The object as it is laid out for the arm as it is set now: where it hangs, and the
    /// heights it is painted between. None until that has been worked out.
    pub fn board(&self) -> Option<Board> {
        self.worked_out
            .as_ref()
            .and_then(|(_, made)| made.as_ref().ok())
            .map(|picture| picture.board)
    }

    /// Which face of the object the picture shows towards the arm (0 the front, 1 the left side,
    /// 2 the back, 3 the right side), once it has finished turning there.
    pub fn shown_face(&self) -> usize {
        (self.facing_to.round().max(0.0) as usize) % PLACES
    }

    /// The arm seen from above, from its base to the tool's tip, joint by joint (its own frame,
    /// metres), as the picture draws it from what its servos read: for the LiDAR's map. None
    /// until the layout is worked out.
    pub fn arm_from_above(
        &self,
        config: &ArmConfig,
        position: &dyn Fn(u8) -> Option<f32>,
    ) -> Option<Vec<[f32; 2]>> {
        let picture = self.worked_out.as_ref()?.1.as_ref().ok()?;
        let arm = Arm::read(config, picture, position)?;
        Some(arm.joints.iter().map(|j| [j[0], j[1]]).collect())
    }

    /// Turn the object in the picture a quarter of the way round, to look at the next face and
    /// the strokes it will get. (With the spray on, the object is where the spray says it is.)
    pub fn turn_object(&mut self) {
        if !self.spraying {
            self.facing_to = self.facing_to.round() + 1.0;
        }
    }

    /// The spray is off: the object in the picture goes round to where it was asked to be shown.
    fn turn_shown(&mut self, ui: &Ui) {
        if self.spraying {
            return;
        }
        // (And the conveyor, switched off part of the way, brings the nearest object in.)
        let short = self.carried - self.moved;
        if short.abs() > 1e-3 {
            let step = ui.input(|i| i.stable_dt).min(0.05) / 4.0;
            self.moved += short.clamp(-step, step);
            ui.ctx().request_repaint();
        } else {
            self.moved = self.carried;
        }
        let left = self.facing_to - self.facing;
        if left.abs() > 1e-3 {
            let step = ui.input(|i| i.stable_dt).min(0.05) / 0.9;
            self.facing += left.clamp(-step, step);
            ui.ctx().request_repaint();
        } else {
            // (Round it goes, and the count starts again.)
            self.facing_to = self.facing_to.rem_euclid(PLACES as f32);
            self.facing = self.facing_to;
        }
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
                    (self.camera.far * (-wheel * 0.0018).exp() / pinch)
                        .clamp(NEAREST, if self.room { 5.0 } else { FURTHEST });
                // The wheel is the picture's while the pointer is on it, not the page's.
                ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
                self.going = None;
            }
        }
        if response.double_clicked() {
            self.going = Some(self.home_camera());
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
        let ids = config.ids();
        self.take_in(&ids, live);
        let now = Instant::now();
        let (positions, at_now) = self.present(&ids, live, now);
        // (What is painted keeps step with the tool as it is drawn, not ahead of it.)
        self.keep_up(at_now);
        if let (Some(at), Some(cover)) = (at_now, &live.cover) {
            if cover.object == at.coat {
                self.covers[self.current] = Some(cover.clone());
            }
        }
        self.turn_shown(ui);
        let position = |id: u8| positions.iter().find(|p| p.0 == id).map(|p| p.1);

        let painter = ui.painter().with_clip_rect(rect);
        // The shop beyond: bright and even, a little warmer and darker towards the floor.
        let ground = STUDIO.horizon;
        painter.rect_filled(rect, 6.0, STUDIO.sky);
        {
            let mut mesh = Mesh::default();
            mesh.colored_vertex(rect.left_top(), STUDIO.sky);
            mesh.colored_vertex(rect.right_top(), STUDIO.sky);
            mesh.colored_vertex(rect.right_bottom(), STUDIO.horizon);
            mesh.colored_vertex(rect.left_bottom(), STUDIO.horizon);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(Shape::mesh(mesh));
        }
        let small = theme::caption().resolve(ui.style());
        // The controls over the picture are laid out before anything is drawn, so that what is
        // written in the picture can keep clear of them: the views as one segmented bar in the
        // top right, and beside it the button that gives the picture a window of its own.
        let inside = rect.shrink(10.0);
        let bar_font = FontId::new(12.5, theme::medium());
        let bar_h = 26.0;
        let size_button = Rect::from_min_size(
            Pos2::new(inside.right() - bar_h, inside.top()),
            Vec2::splat(bar_h),
        );
        let widths: Vec<f32> = VIEWS
            .iter()
            .map(|(name, _, _)| {
                painter
                    .layout_no_wrap(name.to_string(), bar_font.clone(), p.text)
                    .size()
                    .x
                    + 18.0
            })
            .collect();
        let bar = Rect::from_min_size(
            Pos2::new(
                size_button.left() - 6.0 - widths.iter().sum::<f32>() - 4.0,
                inside.top(),
            ),
            Vec2::new(widths.iter().sum::<f32>() + 4.0, bar_h),
        );
        let lens = Lens::new(&self.camera, rect);
        let pen = Pen {
            painter: &painter,
            lens: &lens,
            p: &p,
            ground,
            far: self.camera.far,
            queue: Default::default(),
            deferring: Default::default(),
            bias: Default::default(),
            fixed: Default::default(),
            stark: Default::default(),
            recording: Default::default(),
        };
        let mut readout = (String::new(), String::new(), p.green);
        let mut progress: Option<(u32, String, f32)> = None;
        match &picture {
            Ok(picture) => {
                let arm = Arm::read(config, picture, &position);
                let booth = Booth::around(&picture.board);
                let line = Line::of(&booth);
                // The objects on the conveyor: each where the conveyor has carried it, hanging
                // flat to the rail; the one in the booth turned as far as the spray has it.
                let hung: Vec<(usize, f32, Work)> = (0..LINE_OBJECTS)
                    .map(|k| {
                        let slot = (k as f32 - self.moved + LINE_OBJECTS as f32 / 2.0)
                            .rem_euclid(LINE_OBJECTS as f32)
                            - LINE_OBJECTS as f32 / 2.0;
                        let (at, heading) = line.at(slot * line.long() / LINE_OBJECTS as f32);
                        let work = Work {
                            board: picture.board,
                            facing: if slot.abs() < 0.02 { self.facing } else { 0.0 },
                            clockwise: config.spray.turn_clockwise,
                            at,
                            heading,
                        };
                        (k, slot, work)
                    })
                    .collect();
                // (The one the arm works on: in the booth, or the nearest to it.)
                let (here, _, work) = hung
                    .iter()
                    .copied()
                    .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                    .unwrap_or((0, 0.0, Work::in_booth(picture.board, self.facing, true)));
                // Both pictures are of the same factory floor, at its real size; the LiDAR's
                // has its fields, its scan and whoever is on the floor in it as well.
                let lidar = if self.room { live.lidar.as_deref() } else { None };
                let cell = Cell::of(&booth);
                let own_site;
                let site = match lidar {
                    Some(l) => &l.site,
                    None => {
                        own_site = factory_site(Some(&picture.board));
                        &own_site
                    }
                };
                pen.in_metres(|| {
                    pen.factory_floor(site);
                    if let Some(l) = lidar {
                        pen.lidar_fields(l);
                    }
                });
                let others: Vec<Work> = hung
                    .iter()
                    .filter(|h| {
                        // (One inside the booth has its shadow on the booth's floor.)
                        (h.2.at.1 > booth.left || h.2.at.1 < -booth.right || h.2.at.0 > booth.back)
                            && !line.hidden(h.2.at, lens.eye())
                    })
                    .map(|h| h.2)
                    .collect();
                pen.grounding(&booth, &line, &others);
                pen.in_metres(|| {
                    pen.shop_shadows(&cell, site.floor_z);
                    // (The walls are the back of the picture: under everything solid.)
                    pen.factory_walls(site);
                });
                // Where the tool's tip has really been: kept a few seconds, drawn as a ribbon.
                // Each point is one real reading, taken once: the in-between frames the screen
                // extrapolates are never kept, so the ribbon cannot saw back and forth where a
                // guessed point was contradicted by the reading after it.
                if let (true, Some(at)) = (
                    self.trail_on && arm.as_ref().is_some_and(|a| a.answering),
                    at_now,
                ) {
                    if at.along.is_some() && !at.waiting {
                        // (From the readings as drawn: found between two real samples, never
                        // guessed past the last, and in step with the tool as it is drawn.)
                        if let Some(real) = &arm {
                            let tip = real.joints[4];
                            let mark = at
                                .place
                                .and_then(|p| picture.places.get(p))
                                .zip(at.along)
                                .and_then(|(place, (road, along))| {
                                    place
                                        .roads
                                        .get(road)
                                        .and_then(|r| r.at(along))
                                        .map(|pt| place.sheet.point(pt))
                                });
                            let off = mark.map(|m| length(sub(tip, m))).unwrap_or(f32::NAN);
                            if self
                                .trail
                                .back()
                                .map(|(_, was, _)| length(sub(tip, *was)) > 0.0012)
                                .unwrap_or(true)
                            {
                                self.trail.push_back((now, tip, off));
                            }
                        }
                    }
                }
                while self
                    .trail
                    .front()
                    .map(|(t, _, _)| now.saturating_duration_since(*t).as_secs_f32() > RIBBON_S)
                    .unwrap_or(false)
                    || self.trail.len() > 400
                {
                    self.trail.pop_front();
                }
                // The solid world, every face of it laid down far to near at once: the booth,
                // the arm, the work and the paint on it, and the roads over the paint.
                pen.deferring.set(true);
                pen.in_metres(|| pen.factory_things(&cell, site.floor_z));
                pen.platform(arm.as_ref(), booth.platform);
                pen.booth(&booth, &work);
                pen.conveyor(&booth, &line);
                if let Some(l) = lidar {
                    pen.in_metres(|| pen.lidar_things(l));
                }
                // The arm; and how near and how far from the camera it comes.
                let mut arm_span: Option<(f32, f32)> = None;
                if let Some(arm) = &arm {
                    let before = pen.queue.borrow().len();
                    pen.stark.set(true);
                    for part in arm_parts(arm) {
                        pen.part(&part, arm);
                    }
                    pen.stark.set(false);
                    for (depth, _) in pen.queue.borrow().iter().skip(before) {
                        let (near, far) = arm_span.unwrap_or((*depth, *depth));
                        arm_span = Some((near.min(*depth), far.max(*depth)));
                    }
                }
                // The object, the paint on it and the roads over it are laid down together, in
                // that order, at one place among everything else: where its middle is, but
                // always beyond the whole arm when the camera is on the arm's side of it and
                // always before the whole arm when the camera is on the other. The arm never
                // reaches past the object's face, so that is always right; going by the depth
                // of each piece alone, a hand close to the face was now and then drawn under it.
                let b = &work.board;
                let own = lens.depth([work.at.0, work.at.1, (b.bottom() + b.top()) / 2.0]);
                let key = match arm_span {
                    Some((_, far)) if lens.eye()[0] < b.centre - b.swept() - 0.01 => {
                        own.max(far + 0.002).min(own + 0.15)
                    }
                    Some((near, _)) => own.min(near - 0.002).max(own - 0.15),
                    None => own,
                };
                let rail_z = booth.top - 0.021;
                let coat = self.objects[here];
                pen.fixed.set(Some(key));
                let holes = |object: usize| -> Vec<Bare> {
                    self.bare
                        .iter()
                        .filter(|b| b.object == object && b.to - b.from >= 0.003)
                        .copied()
                        .collect()
                };
                let bare = holes(here);
                let by_hand = at_now.is_some_and(|at| at.by_hand);
                // (One coat: the squares are the paint, laid where the tool really was. They
                // are drawn as they are, and nothing is drawn from the plan.)
                let real = self.covers[here].as_ref().is_some_and(|c| c.real);
                let squares = match self.covers[here].clone() {
                    Some(cover) => paint_shapes(&mut self.paint, here, &pen, &work, &cover, by_hand),
                    None => Vec::new(),
                };
                pen.thing(&work, rail_z, || {
                    if !real {
                        pen.paint(picture, &work, &coat, &bare);
                    }
                    for (depth, shape) in &squares {
                        pen.emit(shape.clone(), *depth);
                    }
                });
                pen.roads(picture, &work, &coat.done, at_now);
                pen.fixed.set(None);
                // The others on the line, each laid down as one thing where its middle is.
                for (k, _, other) in hung
                    .iter()
                    .filter(|h| h.0 != here && !line.hidden(h.2.at, lens.eye()))
                {
                    let middle = [other.at.0, other.at.1, (b.bottom() + b.top()) / 2.0];
                    pen.fixed.set(Some(lens.depth(middle)));
                    let real = self.covers[*k].as_ref().is_some_and(|c| c.real);
                    let squares = match self.covers[*k].clone() {
                        Some(cover) => paint_shapes(&mut self.paint, *k, &pen, other, &cover, false),
                        None => Vec::new(),
                    };
                    pen.thing(other, rail_z, || {
                        if !real {
                            pen.paint(picture, other, &self.objects[*k], &holes(*k));
                        }
                        for (depth, shape) in &squares {
                            pen.emit(shape.clone(), *depth);
                        }
                    });
                    pen.fixed.set(None);
                }
                pen.flush();
                if self.trail_on {
                    pen.ribbon(&self.trail, now);
                }
                if let Some(l) = lidar {
                    pen.in_metres(|| pen.lidar_scan(l, rect));
                }
                let mut marked = None;
                if let (Some(arm), Some(at)) = (&arm, at_now) {
                    let time = ui.input(|i| i.time);
                    if let Some(mark) = pen.spray(picture, &work, arm, at, time) {
                        let off = length(sub(mark, arm.joints[4])) * 1000.0;
                        readout.1 = format!("{off:.0} mm off its mark");
                        readout.2 = if off < 5.0 {
                            p.green
                        } else if off < 12.0 {
                            p.yellow
                        } else {
                            p.red
                        };
                        marked = Some(mark);
                    }
                }
                let _ = marked;
                pen.vignette(rect);
                // How much of this loop is painted, for the corner of the picture.
                if let Some(at) = at_now {
                    let (mut done, mut total) = (0.0f32, 0.0f32);
                    for (i, place) in picture.places.iter().enumerate().take(PLACES) {
                        for (r, road) in place.roads.iter().enumerate().take(2) {
                            total += road.length;
                            done += self.objects[self.current].done[i][r].min(road.length);
                        }
                    }
                    if total > 0.0 {
                        let doing = match (at.waiting, at.place) {
                            _ if at.wants_turn && at.moving => {
                                "Bring the next object, then press Next object".to_string()
                            }
                            _ if at.wants_turn => {
                                "Turn the object, then press Turn object".to_string()
                            }
                            (true, _) => "On hold".to_string(),
                            (false, _) if at.moving => {
                                "Done  ·  the next one is coming".to_string()
                            }
                            (false, _) if at.turning => "Turning the object".to_string(),
                            (false, Some(k)) => format!(
                                "Painting side {} of {PLACES}  ·  {}",
                                k.min(PLACES - 1) + 1,
                                ["front", "left side", "back", "right side"][k.min(PLACES - 1)]
                            ),
                            (false, None) if at.facing > 0.5 => "Standing clear".to_string(),
                            (false, None) => "Between faces".to_string(),
                        };
                        progress = Some((at.coat, doing, done / total));
                    }
                }
                if let Some(arm) = &arm {
                    let tip = arm.joints[4];
                    readout.0 = if arm.answering {
                        format!(
                            "Tool  {:.1} out · {:.1} {} · {:.1} up cm",
                            tip[0] * 100.0,
                            tip[1].abs() * 100.0,
                            if tip[1] >= 0.0 { "left" } else { "right" },
                            tip[2] * 100.0,
                        )
                    } else {
                        "Servos not answering · drawn at rest".into()
                    };
                }
            }
            Err(why) => {
                let site = factory_site(None);
                pen.in_metres(|| {
                    pen.factory_floor(&site);
                    pen.factory_walls(&site);
                });
                let galley = painter.layout(
                    if why == WORKING {
                        why.clone()
                    } else {
                        format!("No picture yet.  {why}")
                    },
                    small.clone(),
                    Color32::WHITE,
                    (rect.width() - 80.0).max(120.0),
                );
                // (On a dark tag, as everything written over the bright booth is.)
                let box_ =
                    Rect::from_center_size(rect.center(), galley.size() + Vec2::new(24.0, 16.0));
                painter.rect_filled(box_, 8.0, faint(STUDIO.ink, 0.85));
                painter.galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
            }
        }

        // What is written over it, as in the team's model: white pills with dark words. Its
        // name at the top in the middle (when there is room); what the cell is doing at the
        // bottom in the middle, with how far the loop has come under it; how far the tool is
        // from its mark at the bottom left; the views at the top right.
        let pill_fill = faint(Color32::WHITE, 0.94);
        let pill_edge = Stroke::new(1.0_f32, Color32::from_rgb(0xD6, 0xD6, 0xD2));
        let pill = |painter: &egui::Painter, rect: Rect| {
            painter.rect_filled(
                rect.translate(Vec2::new(0.0, 1.5)),
                rect.height() / 2.0,
                faint(Color32::BLACK, 0.12),
            );
            painter.rect(rect, rect.height() / 2.0, pill_fill, pill_edge);
        };
        let strong_font = FontId::new(12.5, theme::semibold());
        let plain_font = FontId::new(12.5, egui::FontFamily::Proportional);
        let roomy = rect.width() > 600.0;
        if roomy {
            let galley = painter.layout_no_wrap(
                if self.room { "FACTORY FLOOR" } else { "SPRAY ARM (SO-101, LIVE)" }.into(),
                FontId::new(11.5, theme::medium()),
                STUDIO.ink,
            );
            let tag = Rect::from_center_size(
                Pos2::new(rect.center().x, inside.top() + bar_h / 2.0),
                galley.size() + Vec2::new(22.0, 10.0),
            );
            pill(&painter, tag);
            painter.galley(tag.center() - galley.size() / 2.0, galley, STUDIO.ink);
        }
        // What the cell is doing (on the factory floor: who and what is on it).
        let room_words = self.room.then(|| {
            use crate::lidar::Kind;
            let bodies = live.lidar.as_deref().map(|l| l.bodies.as_slice()).unwrap_or(&[]);
            let people = bodies.iter().filter(|b| b.kind == Kind::Person).count();
            let things = bodies.iter().filter(|b| b.kind == Kind::Object).count();
            let mut rest = match people {
                0 => "No one on the floor".to_string(),
                1 => "1 person on the floor".to_string(),
                n => format!("{n} people on the floor"),
            };
            rest += &match things {
                0 => String::new(),
                1 => "  ·  1 crate".to_string(),
                n => format!("  ·  {n} crates"),
            };
            (format!("Arm's reach {FACTORY_REACH_M:.2} m"), rest)
        });
        let (head, rest) = match &progress {
            _ if room_words.is_some() => room_words.clone().unwrap_or_default(),
            Some((coat, doing, share)) => (
                format!("Object {} of {LINE_OBJECTS}", self.current + 1),
                format!(
                    "{doing}  ·  {:.0}%{}",
                    (share * 100.0).min(100.0),
                    match coat.saturating_sub(1) {
                        0 => String::new(),
                        done => format!("  ·  {done} done"),
                    }
                ),
            ),
            None => (
                format!("Object {} of {LINE_OBJECTS}", self.in_booth() + 1),
                format!(
                    "Spray off  ·  {} towards the arm",
                    ["front", "left side", "back", "right side"][self.shown_face()]
                ),
            ),
        };
        let g_head = painter.layout_no_wrap(head, strong_font.clone(), STUDIO.ink);
        let g_rest = painter.layout_no_wrap(rest, plain_font.clone(), faint(STUDIO.ink, 0.85));
        let status_w = (g_head.size().x + g_rest.size().x + 44.0).min(inside.width());
        let status = Rect::from_center_size(
            Pos2::new(rect.center().x, inside.bottom() - 15.0),
            Vec2::new(status_w, 30.0),
        );
        pill(&painter, status);
        let y = status.center().y;
        painter.galley(
            Pos2::new(status.left() + 16.0, y - g_head.size().y / 2.0),
            g_head.clone(),
            STUDIO.ink,
        );
        painter.galley(
            Pos2::new(
                status.left() + 16.0 + g_head.size().x + 12.0,
                y - g_rest.size().y / 2.0,
            ),
            g_rest,
            STUDIO.ink,
        );
        if let Some((_, _, share)) = progress.filter(|_| !self.room) {
            let track = Rect::from_min_size(
                Pos2::new(status.left() + 16.0, status.bottom() - 6.0),
                Vec2::new(status.width() - 32.0, 2.0),
            );
            painter.rect_filled(track, 1.0, faint(STUDIO.ink, 0.12));
            painter.rect_filled(
                Rect::from_min_size(
                    track.min,
                    Vec2::new(track.width() * share.clamp(0.0, 1.0), 2.0),
                ),
                1.0,
                p.green,
            );
        }
        // How far the tool is from its mark (or, standing, where it is).
        let (words, dot_colour) = if !readout.1.is_empty() {
            (readout.1.clone(), Some(readout.2))
        } else {
            (readout.0.clone(), None)
        };
        if !words.is_empty() && !self.room {
            let galley = painter.layout_no_wrap(words, plain_font.clone(), STUDIO.ink);
            let size =
                galley.size() + Vec2::new(if dot_colour.is_some() { 40.0 } else { 32.0 }, 12.0);
            // (Where there is room, at the bottom left beside the middle pill; else over it.)
            let beside = inside.left() + size.x + 8.0 < status.left();
            let tag = if beside {
                Rect::from_min_size(
                    Pos2::new(inside.left(), status.center().y - size.y / 2.0),
                    size,
                )
            } else {
                Rect::from_min_size(Pos2::new(inside.left(), status.top() - 6.0 - size.y), size)
            };
            // (A rounded box, as the model's "Load" tag is, not a full pill.)
            painter.rect_filled(
                tag.translate(Vec2::new(0.0, 1.5)),
                7.0,
                faint(Color32::BLACK, 0.12),
            );
            painter.rect(tag, 7.0, pill_fill, pill_edge);
            // A small triangle, as the model's "▸".
            let t = Pos2::new(tag.left() + 13.0, tag.center().y);
            painter.add(Shape::convex_polygon(
                vec![
                    t + Vec2::new(-3.0, -4.0),
                    t + Vec2::new(3.5, 0.0),
                    t + Vec2::new(-3.0, 4.0),
                ],
                faint(STUDIO.ink, 0.6),
                Stroke::NONE,
            ));
            let mut x = tag.left() + 24.0;
            if let Some(c) = dot_colour {
                painter.circle_filled(Pos2::new(x + 3.0, tag.center().y), 4.0, c);
                x += 12.0;
            }
            painter.galley(
                Pos2::new(x, tag.center().y - galley.size().y / 2.0),
                galley,
                STUDIO.ink,
            );
        }
        // The views, as one segmented bar.
        pill(&painter, bar);
        let mut x = bar.left() + 2.0;
        for (index, ((name, round, up), w)) in VIEWS.iter().zip(widths.iter()).enumerate() {
            let at = Rect::from_min_size(Pos2::new(x, bar.top() + 2.0), Vec2::new(*w, bar_h - 4.0));
            x += w;
            let click = ui
                .interact(at, response.id.with(("view", index)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(match index {
                    0 => "From behind and to the right, a little above: the whole cell at once.",
                    1 => "From behind the arm, the way it looks out.",
                    2 => "From the arm's right.",
                    3 => "From above.",
                    _ => "From behind the booth, looking back at the arm through it.",
                });
            let off = (self.camera.round - round + 180.0).rem_euclid(360.0) - 180.0;
            let on = self.going.is_none() && off.abs() < 0.5 && (self.camera.up - up).abs() < 0.5;
            if on {
                painter.rect_filled(at, (bar_h - 4.0) / 2.0, STUDIO.ink);
            } else if click.hovered() {
                painter.rect_filled(at, (bar_h - 4.0) / 2.0, faint(STUDIO.ink, 0.08));
            }
            painter.text(
                at.center(),
                Align2::CENTER_CENTER,
                *name,
                bar_font.clone(),
                if on { Color32::WHITE } else { STUDIO.ink },
            );
            if click.clicked() {
                self.going = Some(Camera {
                    round: *round,
                    up: *up,
                    ..self.home_camera()
                });
            }
        }
        // And the button that gives the picture a window of its own (or puts it back).
        let click = ui
            .interact(size_button, response.id.with("size"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if big {
                "Put the picture back in the Spray tab."
            } else {
                "Open the picture in a window of its own, as big as you like."
            });
        pill(&painter, size_button);
        if click.hovered() {
            painter.rect_filled(
                size_button.shrink(2.0),
                bar_h / 2.0,
                faint(STUDIO.ink, 0.08),
            );
        }
        {
            // Two corners pointing out (or in): the sign everybody knows for "bigger".
            let c = size_button.center();
            let ink = Stroke::new(1.5_f32, STUDIO.ink);
            let (o, i) = (6.0, 2.0);
            for (sx, sy) in [(1.0, -1.0), (-1.0, 1.0)] {
                let corner = if big {
                    c + Vec2::new(sx * i, sy * i)
                } else {
                    c + Vec2::new(sx * o, sy * o)
                };
                let back = if big { 1.0 } else { -1.0 };
                painter.line_segment([corner, corner + Vec2::new(back * sx * 4.0, 0.0)], ink);
                painter.line_segment([corner, corner + Vec2::new(0.0, back * sy * 4.0)], ink);
                let far = c + Vec2::new(sx * if big { o } else { i }, sy * if big { o } else { i });
                painter.line_segment([corner, far], ink);
            }
        }
        let asked_for_size = click.clicked();
        asked_for_size
    }
}

/// The colours of the spray cell the picture shows, the same whatever the app's own appearance:
/// a bright, even factory light, as in the cell the team modelled ("Powder arm"): a grey hall of
/// black columns and orange beams with a band of green glass high up, a concrete floor, a white
/// booth on a concrete footing, a white cobot on a white pedestal on a raised platform.
struct Studio {
    sky: Color32,
    horizon: Color32,
    floor: Color32,
    joint_line: Color32,
    hall_wall: Color32,
    hall_rib: Color32,
    glass: Color32,
    glass_bar: Color32,
    column: Color32,
    concrete: Color32,
    wall: Color32,
    inner: Color32,
    booth_floor: Color32,
    trim: Color32,
    filter: Color32,
    filter_line: Color32,
    beam: Color32,
    steel: Color32,
    plate: Color32,
    tape: Color32,
    tape_dark: Color32,
    arm: Color32,
    work: Color32,
    ink: Color32,
    danger: Color32,
    caution: Color32,
    cabinet: Color32,
    drum: Color32,
    wood: Color32,
    carton: Color32,
    hung: Color32,
    floor_line: Color32,
    navy: Color32,
    platform: Color32,
    lid: Color32,
    sheet: Color32,
    cardboard: Color32,
    red: Color32,
}

const STUDIO: Studio = Studio {
    // (The hall as the team's model has it: dark sheet walls and a dark concrete floor, with
    // the booth, the arm and the hazard markings the bright things in it.)
    sky: Color32::from_rgb(0x5C, 0x5A, 0x57),
    horizon: Color32::from_rgb(0x45, 0x44, 0x42),
    floor: Color32::from_rgb(0x84, 0x84, 0x80),
    joint_line: Color32::from_rgb(0x74, 0x74, 0x70),
    hall_wall: Color32::from_rgb(0x4B, 0x48, 0x44),
    hall_rib: Color32::from_rgb(0x66, 0x62, 0x5D),
    glass: Color32::from_rgb(0x3D, 0x86, 0x78),
    glass_bar: Color32::from_rgb(0x2E, 0x33, 0x36),
    // (The pedestal's bolts: the arm's own, and left as they were.)
    column: Color32::from_rgb(0x2A, 0x2E, 0x33),
    concrete: Color32::from_rgb(0x8F, 0x90, 0x8D),
    wall: Color32::from_rgb(0xC9, 0xCB, 0xCC),
    inner: Color32::from_rgb(0x3E, 0x42, 0x47),
    booth_floor: Color32::from_rgb(0x34, 0x37, 0x3B),
    trim: Color32::from_rgb(0x2C, 0x2F, 0x35),
    filter: Color32::from_rgb(0xD9, 0xC8, 0x9C),
    filter_line: Color32::from_rgb(0xB3, 0xA0, 0x74),
    beam: Color32::from_rgb(0xE2, 0x62, 0x26),
    steel: Color32::from_rgb(0x8E, 0x93, 0x9A),
    plate: Color32::from_rgb(0x8C, 0x90, 0x96),
    tape: Color32::from_rgb(0xF0, 0xC1, 0x2E),
    tape_dark: Color32::from_rgb(0x2B, 0x2B, 0x2B),
    arm: Color32::from_rgb(0xF1, 0xF2, 0xF4),
    work: Color32::from_rgb(0xF4, 0xF4, 0xF1),
    ink: Color32::from_rgb(0x34, 0x37, 0x3C),
    danger: Color32::from_rgb(0xD9, 0x3A, 0x2F),
    caution: Color32::from_rgb(0xF2, 0xD3, 0x3A),
    cabinet: Color32::from_rgb(0x24, 0x62, 0xB4),
    drum: Color32::from_rgb(0xE4, 0x72, 0x22),
    wood: Color32::from_rgb(0xC7, 0x9A, 0x62),
    carton: Color32::from_rgb(0xC6, 0xC8, 0xC8),
    hung: Color32::from_rgb(0xA8, 0xAC, 0xB0),
    floor_line: Color32::from_rgb(0xD8, 0xB2, 0x2E),
    navy: Color32::from_rgb(0x27, 0x30, 0x40),
    platform: Color32::from_rgb(0x4F, 0x51, 0x55),
    lid: Color32::from_rgb(0x1D, 0x1E, 0x21),
    sheet: Color32::from_rgb(0x9C, 0x9F, 0xA2),
    cardboard: Color32::from_rgb(0xC0, 0x98, 0x6A),
    red: Color32::from_rgb(0xC0, 0x34, 0x2C),
};

/// The arm stands on a low pedestal (a steel plate and a collar) on a raised platform, so the
/// hall's floor is this far below its foot: a pedestal of `PEDESTAL_M` on a platform of
/// `PLATFORM_M`. (In the team's model the cobot stands on a tall column, because a cobot works
/// about its own shoulder and the panel reaches down past its foot. An SO-101 paints from 8 cm
/// above its foot up: for the panel to fill the doorway down to the booth's floor as it does
/// there, the booth's floor is about level with the arm's foot, and a tall column would have
/// put the whole booth up on a block as tall again.)
const PEDESTAL_M: f32 = 0.04;
const PLATFORM_M: f32 = 0.05;
const GROUND_Z: f32 = -(PEDESTAL_M + PLATFORM_M);
const PLATFORM_TOP: f32 = -PEDESTAL_M;
/// How big the hall and what stands about in it are drawn: the team's cell is a cobot's, a
/// couple of metres across, and this is that cell at the size of an SO-101's booth.
const CELL: f32 = 0.55;

/// The booth the work hangs in, laid out round it as the booth of the team's model is round
/// its panel: a white cabin on a concrete footing; a wide door towards the arm, framed dark,
/// about three times as wide as the panel and a little taller, set left of the middle of the
/// front; the panel hanging in the doorway from just under its top to just over the booth's
/// floor; slatted filter panels on the back wall, seen either side of the panel, and two more
/// let into its right side; a roof with the conveyor's dark housing on it, and the orange rail
/// of the conveyor running through under the roof.
#[derive(Clone, Copy, Debug)]
struct Booth {
    /// Its front wall (towards the arm) and its back wall, metres out from the base's axis.
    front: f32,
    back: f32,
    /// Half the width of its door; and how far the booth goes to the arm's left of the middle
    /// of the door, and to its right.
    door: f32,
    left: f32,
    right: f32,
    /// Its floor inside (the top of its footing), the top of its door, and its roof.
    base: f32,
    door_top: f32,
    top: f32,
    /// Where across the booth the rail runs.
    rail_x: f32,
    /// The platform the arm stands on: from behind the arm up to the booth's footing, and so
    /// far to either side.
    platform: [f32; 4],
}

/// The thickness of the booth's walls.
const WALL_M: f32 = 0.012;

impl Booth {
    fn around(board: &Board) -> Booth {
        // The object turns in the doorway: the door plane stands clear of its corners as they
        // come round. The door is 2.9 times as wide as the object's widest face, as the
        // model's is, which is also room for the tool's turns beyond the edges of that face.
        let swept = board.swept();
        let door = (board.wide.max(board.thick) * 1.45).max(swept + 0.045);
        // (The floor is just under the object, and never under the hall's.)
        let base = (board.bottom() - 0.03).max(GROUND_Z + 0.04);
        let door_top = board.top() + 0.03;
        let [front, left, right] = board.booth();
        Booth {
            front,
            back: board.centre + swept + 0.14,
            door,
            left,
            right,
            base,
            door_top,
            top: door_top + 0.085,
            rail_x: board.centre,
            platform: [
                -0.2,
                front - 0.02,
                -(door + 0.07).max(0.15),
                (door + 0.07).max(0.15),
            ],
        }
    }
}

/// The arm the LiDAR's factory floor is drawn round: how far it reaches (metres). A FANUC
/// paint robot's (the P-250iB reaches 2.80 m): folded at rest it stands about four and a half
/// feet off the floor on its base, at work about as tall as the people round it or taller, and
/// straight up more than three and a half metres. The arm, its platform, the booth and the conveyor are
/// drawn that much bigger than the Spray tab draws them; people and the factory round them are
/// their own size.
pub const FACTORY_REACH_M: f32 = 2.80;

/// How many times bigger the LiDAR's factory floor draws the cell than the Spray tab does.
pub fn factory_scale() -> f32 {
    FACTORY_REACH_M / crate::controller::reach_most()
}

/// The factory floor both pictures are of, at its real size: from behind the arm to ahead of
/// it, from its right to its left (metres), and how high its walls are.
const FLOOR: [f32; 4] = [-8.0, 9.4, -9.0, 9.0];
const FLOOR_HIGH: f32 = 6.0;
/// Its doorways (wall, from, to: see `lidar::Door`), each hung with a strip curtain: behind
/// the arm, to its right, to its left.
const FLOOR_DOORS: [(usize, f32, f32); 3] = [(0, -1.1, 1.1), (2, -6.2, -4.4), (3, -6.2, -4.4)];
const DOOR_HIGH: f32 = 2.7;
/// How high over the arm's platform the scanner looks, fitted to the foot of its pedestal:
/// between the shin and the knee of anyone on the floor.
const SCAN_OVER_PLATFORM_M: f32 = 0.08;
/// The rows of columns down either side of the floor, an orange rail along each: where across
/// the floor each row stands, how tall its columns are and how high its rail is (metres).
const ROW_LEFT_Y: f32 = 7.4;
const ROW_RIGHT_Y: f32 = -7.6;
const ROW_X: [f32; 4] = [-2.0, 0.8, 3.6, 6.4];
const ROW_HIGH: f32 = 4.6;
const ROW_RAIL: f32 = 3.5;

/// The cell as it stands on the factory's floor, in metres: the platform the arm is on (from
/// behind it to the booth, from its right to its left), the booth's front, and how far it goes
/// to the arm's left and to its right.
#[derive(Clone, Copy, Debug)]
struct Cell {
    platform: [f32; 4],
    front: f32,
    left: f32,
    right: f32,
}

impl Cell {
    fn of(b: &Booth) -> Cell {
        let k = factory_scale();
        let [px0, px1, py0, py1] = b.platform;
        Cell {
            platform: [px0 * k, px1 * k, py0 * k, py1 * k],
            front: b.front * k,
            left: b.left * k,
            right: b.right * k,
        }
    }

    /// The cell round the object as it comes (when no layout can be worked out for the one
    /// that is set).
    fn as_it_comes() -> Cell {
        Cell {
            platform: [-1.21, 2.43, -1.48, 1.48],
            front: 2.55,
            left: 2.75,
            right: 4.12,
        }
    }
}

/// What stands about the cell, as it does in the team's model of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thing {
    /// The blue cabinet with the round black lid on it.
    Cabinet,
    /// The wooden board with two blue handles on it.
    ToolBoard,
    /// A black drum with an orange lid.
    Drum,
    /// The orange box.
    Crate,
    /// The steel cart: two shelves, grey blocks on the top one, a blue bin under.
    Cart,
    /// A workbench: a wooden top and shelf on a blue frame.
    Bench,
    /// A pallet of grey sheets, lying low.
    SheetPallet,
    /// A grey sheet on two wooden trestles.
    Sawhorse,
    /// A grey-topped table on blue legs.
    Table,
    /// Tall wire shelving.
    WireRack,
    /// Pallet racking along the wall: blue uprights, red beams.
    Racking,
    /// A red hand truck with cartons on it.
    HandTruck,
    /// A pallet of boards.
    BoardPallet,
    /// The arm's controller cabinet, by the wall behind it.
    Controller,
    /// A pallet of cartons.
    CartonPallet,
    /// A column of one of the two rows down the sides of the floor.
    Column,
    /// The steps up to the arm's platform.
    Steps,
    /// A yellow block at the foot of the steps.
    Block,
}

/// One of them: what it is, from corner to corner on the floor, and how tall (metres).
#[derive(Clone, Copy, Debug)]
struct Prop {
    what: Thing,
    lo: [f32; 2],
    hi: [f32; 2],
    tall: f32,
}

/// Everything that stands about the cell, laid out as in the team's model: to the arm's left
/// of its platform the cabinet with the tool board behind it, a drum, the orange box, the cart
/// and the workbench, two pallets of sheets further back, a sheet on trestles and a table by
/// the booth's corner, wire shelving and pallet racking along the wall; to its right a drum,
/// the hand truck and a pallet of boards; the steps up to the platform behind the arm, a
/// yellow block either side of their foot; and a row of columns down either side of the floor.
fn shop(c: &Cell) -> Vec<Prop> {
    let [x0, _, r, l] = c.platform;
    let prop = |what: Thing, lo: [f32; 2], hi: [f32; 2], tall: f32| Prop { what, lo, hi, tall };
    let steps_y = (r + 0.12, (r + 1.34).min(l - 0.2));
    let mut all = vec![
        prop(Thing::Cabinet, [x0 + 0.05, l + 0.35], [x0 + 0.85, l + 1.15], 1.0),
        prop(Thing::ToolBoard, [x0 - 0.85, l + 1.0], [x0, l + 1.12], 1.15),
        prop(Thing::Drum, [x0 + 1.2, l + 0.45], [x0 + 1.78, l + 1.03], 0.88),
        prop(Thing::Crate, [x0 + 1.3, l + 1.3], [x0 + 1.8, l + 1.8], 0.5),
        prop(Thing::Cart, [x0 + 2.15, l + 0.25], [x0 + 2.95, l + 0.85], 1.3),
        prop(Thing::Bench, [x0 - 0.4, l + 2.1], [x0 + 1.6, l + 3.0], 0.9),
        prop(Thing::SheetPallet, [x0 - 2.7, l + 1.8], [x0 - 1.5, l + 2.8], 0.3),
        prop(Thing::SheetPallet, [x0 - 2.3, l + 0.4], [x0 - 1.1, l + 1.4], 0.3),
        prop(Thing::Sawhorse, [c.front - 1.55, c.left + 0.25], [c.front - 0.25, c.left + 0.85], 0.8),
        prop(Thing::Table, [c.front - 1.65, c.left + 1.9], [c.front - 0.25, c.left + 2.7], 0.85),
        prop(Thing::WireRack, [1.6, 7.95], [2.8, 8.5], 1.8),
        prop(Thing::Racking, [-3.6, 8.0], [0.6, 8.9], 4.2),
        prop(Thing::Drum, [x0 + 0.3, r - 1.3], [x0 + 0.88, r - 0.72], 0.88),
        prop(Thing::HandTruck, [x0 - 0.9, r - 2.0], [x0 - 0.1, r - 1.3], 1.25),
        prop(Thing::BoardPallet, [c.front - 2.0, -c.right - 2.4], [c.front - 0.8, -c.right - 1.4], 0.32),
        prop(Thing::Bench, [-1.6, -8.7], [0.4, -7.9], 0.9),
        prop(Thing::Controller, [-7.9, 2.8], [-7.3, 3.7], 1.25),
        prop(Thing::CartonPallet, [-7.7, -8.7], [-6.7, -7.7], 1.1),
        prop(Thing::Steps, [x0 - 0.84, steps_y.0], [x0, steps_y.1], PLATFORM_M * factory_scale() * 0.75),
        prop(Thing::Block, [x0 - 1.06, steps_y.0 - 0.3], [x0 - 0.86, steps_y.0 - 0.1], 0.2),
        prop(Thing::Block, [x0 - 1.06, steps_y.1 + 0.1], [x0 - 0.86, steps_y.1 + 0.3], 0.2),
    ];
    for y in [ROW_LEFT_Y, ROW_RIGHT_Y] {
        for x in ROW_X {
            all.push(prop(Thing::Column, [x - 0.1, y - 0.1], [x + 0.1, y + 0.1], ROW_HIGH));
        }
    }
    all
}

/// Where the arm stands, as both pictures draw it, in metres: a factory floor with its walls
/// and doorways, the arm on its platform with the booth and the conveyor (all of those
/// `factory_scale` times the size an SO-101's are, the arm a FANUC floor arm's size), and what
/// else stands on the floor. (Worked out from the same figures `booth`, `conveyor` and
/// `factory_things` draw them by: what is drawn is what is scanned.)
pub fn factory_site(board: Option<&Board>) -> crate::lidar::Site {
    use crate::lidar::{Door, Site};
    let k = factory_scale();
    let floor_z = GROUND_Z * k;
    let booth_of = board.map(Booth::around);
    let cell = booth_of.as_ref().map(Cell::of).unwrap_or_else(Cell::as_it_comes);
    let mut fixed: Vec<([f32; 2], [f32; 2], f32)> =
        shop(&cell).iter().map(|p| (p.lo, p.hi, p.tall)).collect();
    let mut keep_clear = Vec::new();
    let mut booth = None;
    let mut booth_deep = 0.6 * k;
    if let (Some(board), Some(b)) = (board, booth_of.as_ref()) {
        let [front, left, right] = board.booth();
        booth = Some([front * k, left * k, right * k]);
        booth_deep = (b.back + WALL_M - b.front) * k;
        let line = Line::of(b);
        let (l, r) = (b.left, -b.right);
        let rz1 = b.top - 0.012;
        let (leg, apart) = (0.014 * CELL, 0.16 * CELL);
        let out = line.x + line.deep + 0.07;
        // The conveyor's posts.
        let mut post = |x: f32, y: f32| {
            fixed.push((
                [(x - leg) * k, (y - leg) * k],
                [(x + leg) * k, (y + leg) * k],
                (rz1 + 0.02 - GROUND_Z) * k,
            ));
        };
        for y in [l + 0.3 * CELL, r - 0.3 * CELL] {
            for x in [line.x - apart, line.x + apart] {
                post(x, y);
            }
        }
        for y in [-line.half, 0.0, line.half] {
            post(out, y);
        }
        keep_clear.push((
            [(line.x - 0.15) * k, (-line.half - 0.1) * k],
            [(out + 0.1) * k, (line.half + 0.1) * k],
        ));
    }
    keep_clear.push(([cell.platform[0], cell.platform[2]], [cell.platform[1], cell.platform[3]]));
    // (Nobody walks under what hangs from the rail down the right of the floor.)
    keep_clear.push(([ROW_X[0] - 0.2, ROW_RIGHT_Y - 0.3], [ROW_X[3] + 0.2, ROW_RIGHT_Y + 0.3]));
    Site {
        walls: FLOOR,
        doors: FLOOR_DOORS
            .iter()
            .map(|(wall, from, to)| Door {
                wall: *wall,
                from: *from,
                to: *to,
            })
            .collect(),
        booth,
        booth_deep,
        fixed,
        keep_clear,
        // (The pedestal's plate.)
        base_r: 0.072 * k,
        things: [0.15, 0.45],
        things_tall: [0.3, 1.0],
        floor_z,
        plane_z: PLATFORM_TOP * k + SCAN_OVER_PLATFORM_M,
    }
}

/// The work: the object being painted, drawn exactly where the spray lands. A board hung from
/// the conveyor in the booth's doorway, as wide, tall and thick as the Spray tab has it, turned
/// about the upright line through its middle as far as the spray says it has been turned. The
/// tool is held level and points straight out from the base, `STANDOFF_M` off the face that is
/// towards the arm.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Work {
    board: Board,
    /// How far round it is, in quarter turns from its front facing the arm.
    facing: f32,
    /// Which way round it turns, seen from above.
    clockwise: bool,
    /// Where the upright line through its middle is: forwards and to the left of the base's
    /// axis. In the booth that is where the spray hangs it; on the conveyor, where the conveyor
    /// has carried it.
    at: (f32, f32),
    /// How far round the conveyor has turned it as it hangs, flat to the rail (radians,
    /// anticlockwise seen from above; nothing in the booth).
    heading: f32,
}

/// What has been painted on one of the objects: how far along each road of each face the tool
/// has been this time round (metres), and whether a time before has been over all of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Coat {
    done: [[f32; 2]; PLACES],
    under: bool,
}

/// A stretch of a road over one of the objects that the plan went over and the spray did not
/// paint: the arm was not there (its tool's tip further from the mark than the cone reaches),
/// the spray was held, or the pass was left out because a joint could not get to it. Metres
/// along the road.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bare {
    object: usize,
    place: usize,
    road: usize,
    from: f32,
    to: f32,
}

/// How many objects hang on the conveyor.
pub const LINE_OBJECTS: usize = 5;

/// The conveyor: a closed loop of rail under the booth's roof. Its front run goes straight
/// through the booth from the arm's left to its right; either end of that turns back round
/// behind the booth, and a back run joins them. The objects hang from it evenly spaced, and it
/// carries them towards the arm's right: in at the left of the booth, out at the right.
#[derive(Clone, Copy, Debug)]
struct Line {
    /// How far out the front run is; how far either side of the booth's middle it goes
    /// before it turns; and how far behind it the back run is.
    x: f32,
    half: f32,
    deep: f32,
}

impl Line {
    fn of(booth: &Booth) -> Line {
        Line {
            x: booth.rail_x,
            half: booth.left.max(booth.right) + 0.25,
            deep: booth.back - booth.rail_x + 0.2,
        }
    }

    /// Whether something on the conveyor there is left out of the picture: the camera is
    /// outside the loop on that side of it, so it would stand between the camera and the cell
    /// (as a wall of the booth the camera is beyond is left out).
    fn hidden(&self, at: (f32, f32), eye: P3) -> bool {
        (at.0 > self.x + self.deep - 0.02 && eye[0] > self.x + self.deep - 0.05)
            || (at.1 > self.half + 0.001 && eye[1] > self.half)
            || (at.1 < -self.half - 0.001 && eye[1] < -self.half)
    }

    /// How long the whole loop is.
    fn long(&self) -> f32 {
        4.0 * self.half + std::f32::consts::PI * self.deep
    }

    /// Where the rail is so far along it from the middle of the booth, against the way it
    /// moves (so something yet to come is further along, and something gone is behind
    /// nought); and which way something hanging flat to the rail there is turned.
    fn at(&self, along: f32) -> ((f32, f32), f32) {
        use std::f32::consts::PI;
        let r = self.deep / 2.0;
        let (straight, bend) = (self.half, PI * r);
        let mut d = along.rem_euclid(self.long());
        let (at, way) = if d < straight {
            ((self.x, d), (0.0, 1.0))
        } else if d < straight + bend {
            d -= straight;
            let (sin, cos) = (d / r).sin_cos();
            ((self.x + r - r * cos, self.half + r * sin), (sin, cos))
        } else if d < 3.0 * straight + bend {
            d -= straight + bend;
            ((self.x + self.deep, self.half - d), (0.0, -1.0))
        } else if d < 3.0 * straight + 2.0 * bend {
            d -= 3.0 * straight + bend;
            let (sin, cos) = (d / r).sin_cos();
            ((self.x + r + r * cos, -self.half - r * sin), (-sin, -cos))
        } else {
            d -= 3.0 * straight + 2.0 * bend;
            ((self.x, -self.half + d), (0.0, 1.0))
        };
        (at, (-way.0).atan2(way.1))
    }
}

/// A level direction turned so far round the upright (radians, anticlockwise seen from above).
fn spun(v: (f32, f32), angle: f32) -> (f32, f32) {
    let (sin, cos) = angle.sin_cos();
    (v.0 * cos - v.1 * sin, v.0 * sin + v.1 * cos)
}

impl Work {
    /// A quarter turn of it, as an angle about the upright (anticlockwise seen from above).
    fn quarter(&self) -> f32 {
        if self.clockwise {
            -std::f32::consts::FRAC_PI_2
        } else {
            std::f32::consts::FRAC_PI_2
        }
    }

    /// One of its faces in the object's own frame (forwards and to the left with its front
    /// towards the arm): which way it faces, and which way is left along it as the arm sees it
    /// when that face has come round.
    fn frame(&self, face: usize) -> ((f32, f32), (f32, f32)) {
        let back = -self.quarter() * face as f32;
        (spun((-1.0, 0.0), back), spun((0.0, 1.0), back))
    }

    /// The object in the booth, where the spray hangs it.
    fn in_booth(board: Board, facing: f32, clockwise: bool) -> Work {
        Work {
            board,
            facing,
            clockwise,
            at: (board.centre, 0.0),
            heading: 0.0,
        }
    }

    /// A direction of the object's own frame as it lies in the cell now.
    fn turned(&self, own: (f32, f32)) -> (f32, f32) {
        spun(own, self.quarter() * self.facing + self.heading)
    }

    /// The point of a face that is `u` metres across from its left edge and `z` up.
    fn point(&self, face: usize, u: f32, z: f32) -> P3 {
        let (out, left) = self.frame(face);
        let (through, across) = (
            self.board.through(face) / 2.0,
            self.board.across(face) / 2.0,
        );
        let own = (
            out.0 * through + left.0 * (across - u),
            out.1 * through + left.1 * (across - u),
        );
        let at = self.turned(own);
        [self.at.0 + at.0, self.at.1 + at.1, z]
    }

    /// Which way a face faces now: level.
    fn normal(&self, face: usize) -> P3 {
        let n = self.turned(self.frame(face).0);
        [n.0, n.1, 0.0]
    }

    /// The face that is towards the arm (or nearest to being).
    fn towards(&self) -> usize {
        (self.facing.round().max(0.0) as usize) % PLACES
    }

    /// How far along `dir` (a unit vector) from `from` the object is met, if it is.
    fn hit(&self, from: P3, dir: P3) -> Option<f32> {
        // In the object's own frame it is a box square to the axes.
        let back = -(self.quarter() * self.facing + self.heading);
        let p = spun((from[0] - self.at.0, from[1] - self.at.1), back);
        let d = spun((dir[0], dir[1]), back);
        let half = (self.board.thick / 2.0, self.board.wide / 2.0);
        let (mut enters, mut leaves) = (f32::MIN, f32::MAX);
        for (p, d, half) in [(p.0, d.0, half.0), (p.1, d.1, half.1)] {
            if d.abs() < 1e-6 {
                if p.abs() > half {
                    return None;
                }
                continue;
            }
            let (a, b) = ((-half - p) / d, (half - p) / d);
            enters = enters.max(a.min(b));
            leaves = leaves.min(a.max(b));
        }
        if enters > leaves || enters < 1e-4 {
            return None;
        }
        let z = from[2] + enters * dir[2];
        (z >= self.board.bottom() && z <= self.board.top()).then_some(enters)
    }
}

/// How thick a flat shape is on the screen, in points: its area over half the way round it. A
/// face seen nearly edge on is long and has next to no thickness, whichever way it lies.
fn thickness(seen: &[Pos2]) -> f32 {
    let (mut area, mut round) = (0.0f32, 0.0f32);
    for (k, a) in seen.iter().enumerate() {
        let b = seen[(k + 1) % seen.len()];
        area += a.x * b.y - b.x * a.y;
        round += (b - *a).length();
    }
    area.abs() / round.max(1e-3)
}

/// The outline of the least convex shape that holds all these points of the floor, anticlockwise.
fn hull(mut points: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let turn = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(points.len() * 2);
    for pass in 0..2 {
        let start = out.len();
        let walk: Box<dyn Iterator<Item = &(f32, f32)>> = if pass == 0 {
            Box::new(points.iter())
        } else {
            Box::new(points.iter().rev())
        };
        for p in walk {
            while out.len() >= start + 2 && turn(out[out.len() - 2], out[out.len() - 1], *p) <= 0.0
            {
                out.pop();
            }
            out.push(*p);
        }
        out.pop();
    }
    out
}

/// A colour so far from one to another, see-through as they are.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        m(a.r(), b.r()),
        m(a.g(), b.g()),
        m(a.b(), b.b()),
        m(a.a(), b.a()),
    )
}

/// How far a shadow on the floor reaches for the height of what casts it: the hall is lit from
/// its high windows and its lamps both, so shadows are short and soft.
const SHADOW_REACH: f32 = 0.5;

/// Soft shapes lying on the hall's floor: shadows, the darker floor at the foot of things, the
/// brighter floor under a lamp. Gathered as triangles whose corners each have their own
/// see-through colour, and laid down all at once.
struct Soft {
    tris: Vec<[(P3, Color32); 3]>,
    /// How high the floor they lie on is.
    ground: f32,
}

impl Soft {
    fn on(ground: f32) -> Soft {
        Soft {
            tris: Vec::new(),
            ground,
        }
    }

    /// A convex shape of the floor (anticlockwise) in one colour, fading to nothing over
    /// `soft` metres outside it. Not `filled`: only the fading edge, for the foot of
    /// something that stands on the shape itself.
    fn shape(&mut self, outline: &[(f32, f32)], soft: f32, colour: Color32, filled: bool) {
        let n = outline.len();
        if n < 3 {
            return;
        }
        let z = self.ground + 0.0008;
        let on = |p: (f32, f32)| -> P3 { [p.0, p.1, z] };
        let centre = outline.iter().fold((0.0, 0.0), |acc, p| {
            (acc.0 + p.0 / n as f32, acc.1 + p.1 / n as f32)
        });
        // Each corner pushed out square to the two edges that meet at it.
        let outer: Vec<(f32, f32)> = (0..n)
            .map(|i| {
                let (a, b, c) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
                let out = |p: (f32, f32), q: (f32, f32)| {
                    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                    let l = (dx * dx + dy * dy).sqrt().max(1e-6);
                    (dy / l, -dx / l)
                };
                let (n1, n2) = (out(a, b), out(b, c));
                let (sx, sy) = (n1.0 + n2.0, n1.1 + n2.1);
                let l = (sx * sx + sy * sy).sqrt().max(1e-6);
                // (No further than twice as far at a sharp corner.)
                let far = soft / (l / 2.0).max(0.5);
                (b.0 + sx / l * far, b.1 + sy / l * far)
            })
            .collect();
        let clear = Color32::TRANSPARENT;
        for i in 0..n {
            let j = (i + 1) % n;
            if filled {
                self.tris.push([
                    (on(centre), colour),
                    (on(outline[i]), colour),
                    (on(outline[j]), colour),
                ]);
            }
            self.tris.push([
                (on(outline[i]), colour),
                (on(outer[i]), clear),
                (on(outer[j]), clear),
            ]);
            self.tris.push([
                (on(outline[i]), colour),
                (on(outer[j]), clear),
                (on(outline[j]), colour),
            ]);
        }
    }

    /// The shadow on the floor of something with these corners.
    fn shadow(&mut self, corners: &[P3], dark: f32, soft: f32) {
        let k = SHADOW_REACH / LIGHT[2];
        let cast = corners
            .iter()
            .map(|c| {
                let h = (c[2] - self.ground).max(0.0) * k;
                (c[0] - LIGHT[0] * h, c[1] - LIGHT[1] * h)
            })
            .collect();
        self.shape(&hull(cast), soft, faint(Color32::BLACK, dark), true);
    }

    /// The shadow of a box square to the axes.
    fn shadow_of_box(&mut self, lo: P3, hi: P3, dark: f32, soft: f32) {
        let mut corners = Vec::with_capacity(8);
        for x in [lo[0], hi[0]] {
            for y in [lo[1], hi[1]] {
                for z in [lo[2], hi[2]] {
                    corners.push([x, y, z]);
                }
            }
        }
        self.shadow(&corners, dark, soft);
    }

    /// The darker floor right at the foot of a box that stands on it.
    fn foot(&mut self, [x0, x1, y0, y1]: [f32; 4], dark: f32, soft: f32) {
        self.shape(
            &[(x0, y0), (x1, y0), (x1, y1), (x0, y1)],
            soft,
            faint(Color32::BLACK, dark),
            false,
        );
    }
}

/// `c` darkened to how lit it is.
fn shade(c: Color32, lit: f32) -> Color32 {
    let l = lit.clamp(0.0, 1.0);
    Color32::from_rgb(
        (c.r() as f32 * l) as u8,
        (c.g() as f32 * l) as u8,
        (c.b() as f32 * l) as u8,
    )
}

/// The arm's own colours, as it has been drawn since beta.28 and as the user asked for it to
/// stay ("the arm should look like the original from beta.33"): grey printed links, dark servo
/// blocks, a blue ring on each joint; shaded hard, whatever the cell round it looks like.
const ARM_SHELL: Color32 = Color32::from_rgb(0xBF, 0xC2, 0xC9);
const ARM_SERVO: Color32 = Color32::from_rgb(0x30, 0x33, 0x3A);
const ARM_RING: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);
const ARM_RING_FILL: Color32 = Color32::from_rgb(0x16, 0x24, 0x3C);
const ARM_EDGE: Color32 = Color32::from_rgb(0xED, 0xED, 0xF0);
const ARM_EDGE_OFF: Color32 = Color32::from_rgb(0x6C, 0x6C, 0x75);

/// One solid piece of the arm.
enum Part {
    /// A shaded box from `a` to `b`; `joint` puts a servo's ring on it.
    Slab {
        a: P3,
        b: P3,
        width: f32,
        thick: f32,
        dark: f32,
        joint: bool,
    },
    /// The base: a drum that turns with the first servo.
    Drum,
    /// The hand: its body and two jaws.
    Hand,
}

/// The arm in pieces: the drum, the column over it, a slab for each link, a darker servo block
/// across each joint, and the hand. Sized after the SO-101's own printed parts and STS3215s.
fn arm_parts(arm: &Arm) -> Vec<Part> {
    let [foot, shoulder, elbow, wrist, _tip] = arm.joints;
    // The joints' axis: level, square to the upright plane the arm bends in.
    let yaw = (-arm.base_deg).to_radians();
    let axis = [-yaw.sin(), yaw.cos(), 0.0];
    let block = |at: P3, long: f32, width: f32, thick: f32| Part::Slab {
        a: sub(at, mul(axis, long / 2.0)),
        b: add(at, mul(axis, long / 2.0)),
        width,
        thick,
        dark: 0.45,
        joint: true,
    };
    vec![
        Part::Drum,
        Part::Slab {
            a: [foot[0], foot[1], DRUM_TALL - 0.004],
            b: shoulder,
            width: 0.038,
            thick: 0.032,
            dark: 0.12,
            joint: false,
        },
        block(shoulder, 0.04, 0.034, 0.036),
        Part::Slab {
            a: shoulder,
            b: elbow,
            width: 0.026,
            thick: 0.034,
            dark: 0.0,
            joint: false,
        },
        block(elbow, 0.037, 0.03, 0.032),
        Part::Slab {
            a: elbow,
            b: wrist,
            width: 0.023,
            thick: 0.03,
            dark: 0.0,
            joint: false,
        },
        block(wrist, 0.033, 0.026, 0.028),
        Part::Hand,
    ]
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

/// The squares of one object as they were last laid, and what they were laid for.
struct PaintMemo {
    work: Work,
    lens: Lens,
    by_hand: bool,
    real: bool,
    object: u32,
    changes: u64,
    built: Instant,
    shapes: Vec<(f32, Shape)>,
}

/// The squares are worked out again at most this often while the paint is going on: the paint
/// on the picture is never more than this far behind the tool.
const PAINT_EVERY: std::time::Duration = std::time::Duration::from_millis(33);

/// The squares of one object, as they are laid this frame. They are worked out again only when
/// the object, the camera or the paint has moved on, and at least once in every `PAINT_EVERY`.
fn paint_shapes(
    memo: &mut [Option<PaintMemo>; LINE_OBJECTS],
    k: usize,
    pen: &Pen,
    work: &Work,
    cover: &Coverage,
    by_hand: bool,
) -> Vec<(f32, Shape)> {
    let now = Instant::now();
    if let Some(old) = &memo[k] {
        let same = old.work == *work
            && old.lens == *pen.lens
            && old.by_hand == by_hand
            && old.real == cover.real
            && old.object == cover.object;
        if same && (old.changes == cover.changes || now.duration_since(old.built) < PAINT_EVERY) {
            return old.shapes.clone();
        }
    }
    let shapes = pen.recorded(|| pen.squares(work, cover, by_hand));
    memo[k] = Some(PaintMemo {
        work: *work,
        lens: pen.lens.clone(),
        by_hand,
        real: cover.real,
        object: cover.object,
        changes: cover.changes,
        built: now,
        shapes: shapes.clone(),
    });
    shapes
}

struct Pen<'a> {
    painter: &'a egui::Painter,
    lens: &'a Lens,
    p: &'a Palette,
    ground: Color32,
    far: f32,
    /// While the solid world is being drawn, its shapes are kept here with their depth and
    /// laid down far to near all at once (`flush`), so that what is nearer always covers what
    /// is further, whichever was drawn first: the arm, the booth, the work and its paint.
    queue: std::cell::RefCell<Vec<(f32, Shape)>>,
    deferring: std::cell::Cell<bool>,
    /// How much nearer than the surface they lie on lines and paint are counted (metres), so
    /// that they are laid over it.
    bias: std::cell::Cell<f32>,
    /// While the object and what lies on it are drawn (its faces, the paint, the roads): the
    /// one depth all of it is counted at, so that it is laid down together and in the order it
    /// is drawn, each thing over the one before.
    fixed: std::cell::Cell<Option<f32>>,
    /// While the arm is drawn: it is shaded hard, as it always was, not in the cell's soft light.
    stark: std::cell::Cell<bool>,
    /// While the squares of an object are worked out, what is emitted is kept here instead of
    /// drawn, so that it can be drawn again later without being worked out again.
    recording: std::cell::RefCell<Option<Vec<(f32, Shape)>>>,
}

impl Pen<'_> {
    /// Draws in metres while `draw` runs (the LiDAR's room and its people), then goes back to
    /// the figures the cell is drawn in: the camera, the depths and everything else stay in
    /// the cell's figures, and a metre of the room is `1 / factory_scale` of them.
    fn in_metres(&self, draw: impl FnOnce()) {
        let was = self.lens.unit();
        self.lens.set_unit(1.0 / factory_scale());
        draw();
        self.lens.set_unit(was);
    }

    /// Draw a shape now, or, while the solid world is being drawn, keep it to be drawn in
    /// order of depth.
    /// Run `f` and hand back what it emitted, instead of drawing it.
    fn recorded(&self, f: impl FnOnce()) -> Vec<(f32, Shape)> {
        *self.recording.borrow_mut() = Some(Vec::new());
        f();
        self.recording.borrow_mut().take().unwrap_or_default()
    }

    fn emit(&self, shape: Shape, depth: f32) {
        if let Some(kept) = self.recording.borrow_mut().as_mut() {
            kept.push((depth, shape));
            return;
        }
        if self.deferring.get() {
            let depth = self.fixed.get().unwrap_or(depth);
            self.queue.borrow_mut().push((depth, shape));
        } else {
            self.painter.add(shape);
        }
    }

    /// Lay down everything kept, the furthest first.
    fn flush(&self) {
        let mut kept = std::mem::take(&mut *self.queue.borrow_mut());
        kept.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, shape) in kept {
            self.painter.add(shape);
        }
        self.deferring.set(false);
    }

    /// A flat convex face of the world, lit as it faces, if it faces the camera.
    fn face(&self, corners: &[P3], normal: P3, colour: Color32, edge: Option<Color32>) {
        let centre = mul(
            corners.iter().fold([0.0; 3], |acc, c| add(acc, *c)),
            1.0 / corners.len() as f32,
        );
        if dot(normal, sub(self.lens.eye(), centre)) <= 0.0 {
            return;
        }
        let seen: Vec<Pos2> = corners.iter().filter_map(|c| self.lens.see(*c)).collect();
        if seen.len() < corners.len() {
            return;
        }
        let depth = self.lens.depth(centre);
        let fill = self.haze(shade(colour, self.glow(normal)), depth);
        // (A sliver of a face, a pixel or two across, gets no outline: the corners of an
        // outline round a sliver shoot out into long spikes, which showed as a thin dark line
        // standing up from each bolt of the pedestal.)
        let (mut lo, mut hi) = (seen[0], seen[0]);
        for s in &seen {
            lo = lo.min(*s);
            hi = hi.max(*s);
        }
        // (And a face seen nearly edge on is a sliver whichever way it lies across the screen.)
        let thick = thickness(&seen);
        // (Seen all but exactly edge on, a face has no inside left to fill, and the soft edge
        // a filled shape is given shoots out of it as a long thin spike: a dotted dark line
        // right across the picture, out of whichever block of the arm lay that way. It is
        // drawn as what it looks like: a line, from one end of it to the other.)
        if thick < 1.0 {
            let mut ends = (seen[0], seen[0], 0.0f32);
            for a in &seen {
                for b in &seen {
                    let apart = (*a - *b).length_sq();
                    if apart > ends.2 {
                        ends = (*a, *b, apart);
                    }
                }
            }
            if ends.2 > 1.0 {
                self.emit(
                    Shape::line_segment([ends.0, ends.1], Stroke::new(1.0_f32, fill)),
                    depth - self.bias.get(),
                );
            }
            return;
        }
        let sliver = (hi.x - lo.x).min(hi.y - lo.y) < 3.0 || thick < 2.5;
        let stroke = match edge {
            _ if sliver => Stroke::NONE,
            Some(e) => Stroke::new(1.0_f32, self.haze(e, depth)),
            // (A line of its own colour closes the seams between faces.)
            None => Stroke::new(1.0_f32, fill),
        };
        self.emit(
            Shape::convex_polygon(seen, fill, stroke),
            depth - self.bias.get(),
        );
    }

    /// A box between two corners, square to the axes, each face cut into tiles no bigger than
    /// `tile` so that the far-to-near order holds against smaller things beside it. `inside`
    /// is the colour of the faces that look in towards the middle of the booth.
    fn aabb(&self, lo: P3, hi: P3, colour: Color32, inside: Option<(P3, Color32)>, tile: f32) {
        // Each face: the axis it is square to, which end, and its outward normal.
        for axis in 0..3 {
            for (end, sign) in [(lo[axis], -1.0f32), (hi[axis], 1.0)] {
                let (u, v) = match axis {
                    0 => (1, 2),
                    1 => (0, 2),
                    _ => (0, 1),
                };
                let mut normal = [0.0; 3];
                normal[axis] = sign;
                let mut fill = colour;
                // (A face whose normal points towards the middle of the booth looks inside it.)
                if let Some((centre, c)) = inside {
                    if (centre[axis] - end) * sign > 0.0 {
                        fill = c;
                    }
                }
                let nu = ((hi[u] - lo[u]) / tile).ceil().max(1.0) as usize;
                let nv = ((hi[v] - lo[v]) / tile).ceil().max(1.0) as usize;
                for i in 0..nu {
                    for j in 0..nv {
                        let at = |a: usize, b: usize| {
                            let mut p = [0.0; 3];
                            p[axis] = end;
                            p[u] = lo[u] + (hi[u] - lo[u]) * a as f32 / nu as f32;
                            p[v] = lo[v] + (hi[v] - lo[v]) * b as f32 / nv as f32;
                            p
                        };
                        self.face(
                            &[at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)],
                            normal,
                            fill,
                            None,
                        );
                        // What stands on the hall's floor is a little darker right at its
                        // foot, where less of the light gets to it.
                        if axis != 2 && j == 0 && lo[2] <= GROUND_Z + 1e-4 {
                            let (a, b) = (at(i, 0), at(i + 1, 0));
                            let up = (hi[2] - lo[2]).min(0.045);
                            self.grade(
                                [a, b, [b[0], b[1], b[2] + up], [a[0], a[1], a[2] + up]],
                                normal,
                                0.2,
                            );
                        }
                    }
                }
            }
        }
    }

    /// A darkening laid over an upright face of the world: so dark along its first edge,
    /// fading to nothing at the edge across from it.
    fn grade(&self, corners: [P3; 4], normal: P3, dark: f32) {
        let centre = mul(corners.iter().fold([0.0; 3], |acc, c| add(acc, *c)), 0.25);
        if self.stark.get() || dot(normal, sub(self.lens.eye(), centre)) <= 0.0 {
            return;
        }
        let seen: Vec<Pos2> = corners.iter().filter_map(|c| self.lens.see(*c)).collect();
        if seen.len() < 4 || thickness(&seen) < 1.5 {
            return;
        }
        let mut mesh = Mesh::default();
        let shadow = faint(Color32::BLACK, dark);
        mesh.colored_vertex(seen[0], shadow);
        mesh.colored_vertex(seen[1], shadow);
        mesh.colored_vertex(seen[2], Color32::TRANSPARENT);
        mesh.colored_vertex(seen[3], Color32::TRANSPARENT);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        self.emit(
            Shape::mesh(mesh),
            self.lens.depth(centre) - self.bias.get() - 0.0015,
        );
    }

    /// Lay soft shapes on the floor now: each triangle cut off where it goes behind the
    /// camera.
    fn spread(&self, soft: &Soft) {
        const NEAR: f32 = 0.04;
        let mut mesh = Mesh::default();
        for tri in &soft.tris {
            // (Cut by the plane just in front of the camera; what is left has 3 or 4 corners.)
            let mut kept: Vec<(P3, Color32)> = Vec::with_capacity(4);
            for n in 0..3 {
                let (a, b) = (tri[n], tri[(n + 1) % 3]);
                let (da, db) = (self.lens.depth(a.0), self.lens.depth(b.0));
                if da >= NEAR {
                    kept.push(a);
                }
                if (da >= NEAR) != (db >= NEAR) {
                    let t = (NEAR - da) / (db - da);
                    kept.push((between(a.0, b.0, t), mix(a.1, b.1, t)));
                }
            }
            if kept.len() < 3 {
                continue;
            }
            let first = mesh.vertices.len() as u32;
            let mut all = true;
            for (p, colour) in &kept {
                match self.lens.see(*p) {
                    Some(at) => mesh.colored_vertex(at, *colour),
                    None => all = false,
                }
            }
            if !all {
                mesh.vertices.truncate(first as usize);
                continue;
            }
            for n in 1..kept.len() as u32 - 1 {
                mesh.add_triangle(first, first + n, first + n + 1);
            }
        }
        if !mesh.vertices.is_empty() {
            self.painter.add(Shape::mesh(mesh));
        }
    }

    /// What makes the cell sit on its floor: the soft shadows of the booth, the platform, the
    /// conveyor and what hangs on it outside the booth, and the darker floor at their foot.
    /// (What stands about the shop has its own: see `shop_shadows`.)
    fn grounding(&self, b: &Booth, line: &Line, hung: &[Work]) {
        let mut soft = Soft::on(GROUND_Z);
        let g = GROUND_Z;
        // The booth: its shadow, and the floor at its footing.
        let (l, r) = (b.left, -b.right);
        let footing = [b.front - 0.02, b.back + WALL_M + 0.02, r - 0.02, l + 0.02];
        soft.shadow_of_box(
            [footing[0], footing[2], g],
            [footing[1], footing[3], b.top],
            0.2,
            0.05,
        );
        soft.foot(footing, 0.2, 0.035);
        // The platform the arm stands on.
        let [px0, px1, py0, py1] = b.platform;
        soft.shadow_of_box([px0, py0, g], [px1, py1, PLATFORM_TOP], 0.16, 0.03);
        soft.foot([px0, px1, py0, py1], 0.2, 0.03);
        // The conveyor's rail outside the booth, and what carries it.
        let rail = b.top - 0.03;
        let w = 0.008;
        for (ya, yb) in [(l, line.half), (-line.half, r)] {
            soft.shadow_of_box([line.x - w, ya, rail], [line.x + w, yb, rail], 0.09, 0.025);
        }
        let back = line.x + line.deep;
        soft.shadow_of_box(
            [back - w, -line.half, rail],
            [back + w, line.half, rail],
            0.09,
            0.025,
        );
        let radius = line.deep / 2.0;
        for side in [1.0f32, -1.0] {
            let at = |n: usize| -> (f32, f32) {
                let (sin, cos) = (std::f32::consts::PI * n as f32 / 6.0).sin_cos();
                (
                    line.x + radius - radius * cos,
                    side * (line.half + radius * sin),
                )
            };
            for n in 0..6 {
                let (p, q) = (at(n), at(n + 1));
                soft.shadow(
                    &[
                        [p.0 - w, p.1, rail],
                        [p.0 + w, p.1, rail],
                        [q.0 - w, q.1, rail],
                        [q.0 + w, q.1, rail],
                    ],
                    0.09,
                    0.025,
                );
            }
        }
        let leg = 0.014 * CELL;
        let mut posts: Vec<(f32, f32)> = Vec::new();
        for y in [l + 0.3 * CELL, r - 0.3 * CELL] {
            for x in [line.x - 0.16 * CELL, line.x + 0.16 * CELL] {
                posts.push((x, y));
            }
        }
        for y in [-line.half, 0.0, line.half] {
            posts.push((back + 0.07, y));
        }
        for (x, y) in posts {
            soft.shadow_of_box(
                [x - leg, y - leg, g],
                [x + leg, y + leg, g + 0.14],
                0.16,
                0.012,
            );
        }
        // What hangs on the conveyor outside the booth.
        for work in hung {
            let (wide, thick) = (work.board.wide / 2.0, work.board.thick / 2.0);
            let mut corners = Vec::with_capacity(8);
            for (x, y) in [
                (thick, wide),
                (thick, -wide),
                (-thick, wide),
                (-thick, -wide),
            ] {
                let at = work.turned((x, y));
                for z in [work.board.bottom(), work.board.top()] {
                    corners.push([work.at.0 + at.0, work.at.1 + at.1, z]);
                }
            }
            soft.shadow(&corners, 0.13, 0.03);
        }
        self.spread(&soft);
    }

    /// The picture a little darker towards its corners, as a lens gives it.
    fn vignette(&self, rect: Rect) {
        const ROUND: usize = 24;
        let centre = rect.center();
        let half = rect.size() / 2.0;
        let mut mesh = Mesh::default();
        mesh.colored_vertex(centre, Color32::TRANSPARENT);
        // Two rings: clear out to most of the way, then darker to the edge and darkest in
        // the corners.
        for (reach, most) in [(0.62f32, 0.0f32), (1.0, 0.2)] {
            for n in 0..ROUND {
                let (sin, cos) = (std::f32::consts::TAU * n as f32 / ROUND as f32).sin_cos();
                // (Out to the edge of the picture that way.)
                let to_edge = (1.0 / cos.abs().max(1e-3)).min(1.0 / sin.abs().max(1e-3));
                let at = centre + Vec2::new(half.x * cos * to_edge, half.y * sin * to_edge) * reach;
                // (Further out than the middle of a side: nearer a corner.)
                let corner = ((to_edge - 1.0) / (std::f32::consts::SQRT_2 - 1.0)).clamp(0.0, 1.0);
                mesh.colored_vertex(at, faint(Color32::BLACK, most * (0.3 + 0.7 * corner)));
            }
        }
        let ring = |k: usize, n: usize| (1 + k * ROUND + n % ROUND) as u32;
        for n in 0..ROUND {
            mesh.add_triangle(0, ring(0, n), ring(0, n + 1));
            mesh.add_triangle(ring(0, n), ring(1, n), ring(1, n + 1));
            mesh.add_triangle(ring(0, n), ring(1, n + 1), ring(0, n + 1));
        }
        self.painter.add(Shape::mesh(mesh));
    }

    /// A colour as it looks that far off: further things sink into the ground.
    fn haze(&self, colour: Color32, depth: f32) -> Color32 {
        let t = ((depth - self.far + 0.15) / 1.3).clamp(0.0, 1.0) * 0.35;
        let c = blend(colour, self.ground, t);
        Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), colour.a())
    }

    fn line(&self, a: P3, b: P3, width: f32, colour: Color32) {
        if let Some(ends) = self.lens.line(a, b) {
            let depth = self.lens.depth(between(a, b, 0.5));
            self.emit(
                Shape::line_segment(ends, Stroke::new(width, self.haze(colour, depth))),
                depth - self.bias.get(),
            );
        }
    }

    /// A line through many points; it is left out where it goes behind the camera.
    fn path(&self, points: &[P3], width: f32, colour: Color32) {
        // (Kept for ordering, each piece goes in at its own depth.)
        if self.deferring.get() {
            for pair in points.windows(2) {
                self.line(pair[0], pair[1], width, colour);
            }
            return;
        }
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

    /// The hall's concrete floor: slabs, each a shade of its own, their joints faintly ruled.
    /// Laid straight down: everything else stands on it.
    /// Hazard tape from `a` to `b` on a level surface, `wide` across: yellow, with black bars
    /// across it at a slant. Laid over the surface it is on.
    fn tape(&self, a: P3, b: P3, wide: f32) {
        let along = sub(b, a);
        let long = length(along);
        if long < 1e-4 {
            return;
        }
        let d = mul(along, 1.0 / long);
        let n = mul(unit(cross([0.0, 0.0, 1.0], d)), wide / 2.0);
        let lift = [0.0, 0.0, 0.0008];
        let quad = |s0: f32, s1: f32, skew: f32, colour: Color32, over: f32| {
            let p = |s: f32, side: f32| add(add(add(a, mul(d, s)), mul(n, side)), lift);
            let corners = [
                p(s0, -1.0),
                p(s1, -1.0),
                p((s1 + skew).min(long), 1.0),
                p((s0 + skew).min(long), 1.0),
            ];
            let seen: Vec<Pos2> = corners.iter().filter_map(|c| self.lens.see(*c)).collect();
            // (Seen all but edge on there is nothing of it to draw: see `face`.)
            if seen.len() == 4 && thickness(&seen) >= 1.0 {
                let depth = self.lens.depth(between(corners[0], corners[2], 0.5));
                self.emit(
                    Shape::convex_polygon(seen, self.haze(colour, depth), Stroke::NONE),
                    depth - over,
                );
            }
        };
        // (Cut into pieces, so each takes its own place in depth.)
        let piece = 0.12;
        let mut s = 0.0;
        while s < long {
            // (Laid well over the surface under it, which is cut into tiles whose depths
            // differ by some centimetres seen at a slant.)
            quad(s, (s + piece).min(long), 0.0, STUDIO.tape, 0.06);
            s += piece;
        }
        let bar = wide * 0.75;
        let mut s = 0.0;
        while s + bar < long {
            quad(s, s + bar * 0.5, bar * 0.5, STUDIO.tape_dark, 0.061);
            s += bar;
        }
    }

    /// The factory's floor: dark sealed concrete laid in big slabs, a yellow line along its
    /// aisles a little in from the walls. (A slab the camera stands on is cut into smaller
    /// ones, so that the floor has no hole in it under the camera.)
    fn factory_floor(&self, site: &crate::lidar::Site) {
        const SLAB: f32 = 2.0;
        let [x0, x1, y0, y1] = site.walls;
        let z = site.floor_z;
        let (nx, ny) = (((x1 - x0) / SLAB).ceil() as i32, ((y1 - y0) / SLAB).ceil() as i32);
        for i in 0..nx {
            for j in 0..ny {
                let (x, y) = (x0 + i as f32 * SLAB, y0 + j as f32 * SLAB);
                let (xb, yb) = ((x + SLAB).min(x1), (y + SLAB).min(y1));
                let n = ((i + 40) * 7919 + (j + 40) * 104729) as u32;
                let lit = 0.93 + 0.07 * ((n.wrapping_mul(2654435761) >> 16) % 1000) as f32 / 1000.0;
                self.floor_slab([x, y], [xb, yb], z, lit.min(1.0), true, 3);
            }
        }
        let (a, b, c, d) = (x0 + 1.3, x1 - 1.3, y0 + 1.3, y1 - 1.3);
        for (p, q) in [([a, c], [b, c]), ([b, c], [b, d]), ([b, d], [a, d]), ([a, d], [a, c])] {
            self.floor_strip(p, q, z + 0.002, 0.09, STUDIO.floor_line);
        }
    }

    fn floor_slab(&self, lo: [f32; 2], hi: [f32; 2], z: f32, lit: f32, joint: bool, deeper: u8) {
        let corners = [[lo[0], lo[1], z], [hi[0], lo[1], z], [hi[0], hi[1], z], [lo[0], hi[1], z]];
        let seen: Vec<Pos2> = corners.iter().filter_map(|c| self.lens.see(*c)).collect();
        if seen.len() < 4 {
            if seen.is_empty() || deeper == 0 {
                return;
            }
            let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            self.floor_slab(lo, mid, z, lit, false, deeper - 1);
            self.floor_slab([mid[0], lo[1]], [hi[0], mid[1]], z, lit, false, deeper - 1);
            self.floor_slab(mid, hi, z, lit, false, deeper - 1);
            self.floor_slab([lo[0], mid[1]], [mid[0], hi[1]], z, lit, false, deeper - 1);
            return;
        }
        let depth = self.lens.depth([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, z]);
        let fill = self.haze(shade(STUDIO.floor, lit), depth);
        self.painter.add(Shape::convex_polygon(
            seen,
            fill,
            Stroke::new(1.0_f32, if joint { self.haze(STUDIO.joint_line, depth) } else { fill }),
        ));
    }

    /// A painted line on the floor from `a` to `b`, `wide` across, laid down now (in pieces,
    /// so that one with an end behind the camera is still drawn as far as it is seen).
    fn floor_strip(&self, a: [f32; 2], b: [f32; 2], z: f32, wide: f32, colour: Color32) {
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        if long < 1e-4 {
            return;
        }
        let d = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
        let side = [-d[1] * wide / 2.0, d[0] * wide / 2.0];
        let n = (long / 1.5).ceil().max(1.0) as usize;
        for k in 0..n {
            let (s0, s1) = (long * k as f32 / n as f32, long * (k + 1) as f32 / n as f32);
            let at = |s: f32, w: f32| -> P3 { [a[0] + d[0] * s + side[0] * w, a[1] + d[1] * s + side[1] * w, z] };
            let corners = [at(s0, -1.0), at(s1, -1.0), at(s1, 1.0), at(s0, 1.0)];
            let seen: Vec<Pos2> = corners.iter().filter_map(|c| self.lens.see(*c)).collect();
            if seen.len() == 4 {
                let depth = self.lens.depth(at((s0 + s1) / 2.0, 0.0));
                self.painter.add(Shape::convex_polygon(seen, self.haze(colour, depth), Stroke::NONE));
            }
        }
    }

    /// The factory's walls, as the team's model has them (those between the camera and the
    /// floor are left out): dark corrugated sheet on a concrete plinth; green cladding high up
    /// on the wall ahead of the arm and on the one to its right, with daylight through a row of
    /// windows in that one; and the doorways with their strip curtains. They are the back of
    /// the picture: laid down before anything that stands on the floor.
    fn factory_walls(&self, site: &crate::lidar::Site) {
        let [x0, x1, y0, y1] = site.walls;
        let (g, h) = (site.floor_z, site.floor_z + FLOOR_HIGH);
        let plinth = blend(STUDIO.hall_wall, Color32::BLACK, 0.22);
        let daylight = Color32::from_rgb(0xE3, 0xEA, 0xE6);
        // Each wall: its two ends along the floor, which wall it is, and the way it looks in.
        let walls: [([f32; 2], [f32; 2], usize, P3); 4] = [
            ([x0, y1], [x0, y0], 0, [1.0, 0.0, 0.0]),
            ([x1, y0], [x1, y1], 1, [-1.0, 0.0, 0.0]),
            ([x0, y0], [x1, y0], 2, [0.0, 1.0, 0.0]),
            ([x1, y1], [x0, y1], 3, [0.0, -1.0, 0.0]),
        ];
        for (a, b, wall, normal) in walls {
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (g + h) / 2.0];
            if dot(normal, sub(self.lens.eye(), mid)) <= 0.0 {
                continue;
            }
            let along = if wall < 2 { 1 } else { 0 };
            let long = (b[along] - a[along]).abs();
            let at = |s: f32, z: f32| [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, z];
            let s_of = |v: f32| (v - a[along]) / (b[along] - a[along]);
            let mut gaps: Vec<(f32, f32)> = site
                .doors
                .iter()
                .filter(|d| d.wall == wall)
                .map(|d| {
                    let (p, q) = (s_of(d.from), s_of(d.to));
                    (p.min(q), p.max(q))
                })
                .collect();
            gaps.sort_by(|p, q| p.0.total_cmp(&q.0));
            let door_top = g + DOOR_HIGH;
            let green = wall == 1 || wall == 2;
            let clad = g + 3.4;
            // The wall in upright strips a couple of metres wide, each in bands from the floor
            // up: the plinth, the sheet, and the cladding where there is any. A strip in a
            // doorway begins over the door.
            let n = (long / 1.8).ceil().max(1.0) as usize;
            let mut cuts: Vec<f32> = (0..=n).map(|k| k as f32 / n as f32).collect();
            for (p, q) in &gaps {
                cuts.push(*p);
                cuts.push(*q);
            }
            cuts.sort_by(f32::total_cmp);
            cuts.dedup_by(|p, q| (*p - *q).abs() < 1e-4);
            for pair in cuts.windows(2) {
                let (p, q) = (pair[0], pair[1]);
                let m = (p + q) / 2.0;
                let in_door = gaps.iter().any(|(d0, d1)| m > *d0 && m < *d1);
                let bands: [(f32, f32, Color32); 3] = [
                    (g, g + 0.9, plinth),
                    (g + 0.9, if green { clad } else { h }, STUDIO.hall_wall),
                    (clad, if green { h } else { clad }, STUDIO.glass),
                ];
                for (lo, hi, colour) in bands {
                    let lo = if in_door { lo.max(door_top) } else { lo };
                    if hi - lo > 0.01 {
                        self.face(&[at(p, lo), at(q, lo), at(q, hi), at(p, hi)], normal, colour, None);
                    }
                }
            }
            // Its corrugations: a rib every half metre, lighter on the dark sheet and darker on
            // the green.
            let ribs = (long / 0.5).round().max(1.0) as usize;
            for k in 1..ribs {
                let s = k as f32 / ribs as f32;
                let in_door = gaps.iter().any(|(d0, d1)| s > *d0 && s < *d1);
                let from = if in_door { door_top } else { g + 0.9 };
                let to = if green { clad } else { h };
                self.line(at(s, from), at(s, to), 1.0, faint(STUDIO.hall_rib, 0.55));
                if green {
                    self.line(at(s, clad), at(s, h), 1.0, faint(blend(STUDIO.glass, Color32::BLACK, 0.35), 0.55));
                }
            }
            self.line(at(0.0, g + 0.9), at(1.0, g + 0.9), 1.5, faint(STUDIO.hall_rib, 0.8));
            if green {
                self.line(at(0.0, clad), at(1.0, clad), 2.0, STUDIO.glass_bar);
            }
            // The windows in the wall to the arm's right: daylight, in dark frames.
            if wall == 2 {
                let panes = (long / 3.2).floor().max(1.0) as usize;
                for k in 0..panes {
                    let m = (k as f32 + 0.5) / panes as f32;
                    let half = 1.05 / long;
                    let (z0, z1) = (g + 3.9, g + 5.3);
                    self.face(
                        &[at(m - half, z0), at(m + half, z0), at(m + half, z1), at(m - half, z1)],
                        normal,
                        daylight,
                        Some(STUDIO.glass_bar),
                    );
                    self.line(at(m, z0), at(m, z1), 2.0, STUDIO.glass_bar);
                    self.line(at(m - half, (z0 + z1) / 2.0), at(m + half, (z0 + z1) / 2.0), 2.0, STUDIO.glass_bar);
                }
            }
            // The doorways: dark beyond, a strip curtain hung in each, a yellow frame.
            for (p, q) in &gaps {
                let strips = (((q - p) * long) / 0.2).round().max(2.0) as usize;
                for k in 0..strips {
                    let (s0, s1) = (p + (q - p) * k as f32 / strips as f32, p + (q - p) * (k + 1) as f32 / strips as f32);
                    let tone = if k % 2 == 0 { 0.30 } else { 0.38 };
                    self.face(
                        &[at(s0, g + 0.03), at(s1, g + 0.03), at(s1, door_top), at(s0, door_top)],
                        normal,
                        blend(STUDIO.navy, STUDIO.glass, tone),
                        Some(faint(STUDIO.glass, 0.55)),
                    );
                }
                for s in [*p, *q] {
                    self.line(at(s, g), at(s, door_top), 5.0, STUDIO.tape);
                }
                self.line(at(*p, door_top), at(*q, door_top), 5.0, STUDIO.tape);
            }
        }
    }

    /// Whether the camera looks down on the cell from above (steeper than about fifty
    /// degrees): the booth's roof and the rail under it are left out then, so that the work
    /// can be seen where it hangs.
    fn from_above(&self) -> bool {
        -self.lens.ahead[2] > 0.76
    }

    /// A thin bar from `a` to `b`, `thick` across: a line as wide as it looks from here.
    fn rod(&self, a: P3, b: P3, thick: f32, colour: Color32) {
        if let Some(ends) = self.lens.line(a, b) {
            let depth = self.lens.depth(between(a, b, 0.5));
            let width = self.lens.points(thick * self.lens.unit(), depth).max(1.0);
            self.emit(
                Shape::line_segment(ends, Stroke::new(width, self.haze(colour, depth))),
                depth - self.bias.get(),
            );
        }
    }

    /// What stands about the cell on the factory's floor (see `shop`), each thing drawn as
    /// the team's model has it; and the orange rail along each row of columns, grey parts and
    /// a frame hanging from the one down the right of the floor. Whatever stands along a wall
    /// the camera is beyond goes with that wall.
    fn factory_things(&self, cell: &Cell, g: f32) {
        let eye = self.lens.eye();
        let lid = STUDIO.lid;
        let bx = |lo: [f32; 2], hi: [f32; 2], z0: f32, z1: f32, colour: Color32, tile: f32| {
            self.aabb([lo[0], lo[1], g + z0], [hi[0], hi[1], g + z1], colour, None, tile)
        };
        // Four legs, each `leg` square, `inset` in from the corners.
        let legs = |lo: [f32; 2], hi: [f32; 2], inset: f32, leg: f32, z1: f32, colour: Color32| {
            for x in [lo[0] + inset, hi[0] - inset - leg] {
                for y in [lo[1] + inset, hi[1] - inset - leg] {
                    bx([x, y], [x + leg, y + leg], 0.0, z1, colour, 1.0);
                }
            }
        };
        // A wooden pallet: three runners and a deck.
        let pallet = |lo: [f32; 2], hi: [f32; 2], z: f32| {
            let dark = blend(STUDIO.wood, Color32::BLACK, 0.18);
            for y in [lo[1], (lo[1] + hi[1]) / 2.0 - 0.05, hi[1] - 0.1] {
                bx([lo[0], y], [hi[0], y + 0.1], z, z + 0.1, dark, 0.7);
            }
            bx(lo, hi, z + 0.1, z + 0.13, STUDIO.wood, 0.7);
        };
        for p in shop(cell) {
            let (lo, hi, tall) = (p.lo, p.hi, p.tall);
            if (lo[1] > 7.0 && eye[1] > lo[1]) || (hi[1] < -7.0 && eye[1] < hi[1]) || (hi[0] < -6.5 && eye[0] < hi[0]) {
                continue;
            }
            let (mx, my) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
            match p.what {
                Thing::Cabinet => {
                    bx(lo, hi, 0.0, tall, STUDIO.cabinet, 0.45);
                    self.cylinder([mx, my, g + tall], [mx, my, g + tall + 0.12], 0.29, lid, Some(lid));
                    self.bias.set(0.004);
                    self.line(
                        [mx - 0.2, my - 0.1, g + tall + 0.122],
                        [mx + 0.2, my + 0.1, g + tall + 0.122],
                        1.5,
                        blend(lid, Color32::WHITE, 0.3),
                    );
                    self.bias.set(0.0);
                }
                Thing::ToolBoard => {
                    // A board on edge, its face to the arm's right; two blue handles on it and
                    // a dark bar over them.
                    bx(lo, hi, 0.0, tall, STUDIO.wood, 0.45);
                    let y = lo[1] - 0.06;
                    for x in [lo[0] + (hi[0] - lo[0]) * 0.3, lo[0] + (hi[0] - lo[0]) * 0.68] {
                        self.cylinder([x, y, g + 0.5], [x, y, g + 0.86], 0.055, STUDIO.cabinet, Some(STUDIO.cabinet));
                    }
                    self.rod([lo[0] + 0.08, lo[1] - 0.03, g + 0.98], [hi[0] - 0.08, lo[1] - 0.03, g + 0.98], 0.035, lid);
                }
                Thing::Drum => {
                    let r = (hi[0] - lo[0]) / 2.0;
                    self.cylinder([mx, my, g], [mx, my, g + tall - 0.07], r - 0.02, lid, Some(lid));
                    self.cylinder([mx, my, g + tall - 0.07], [mx, my, g + tall], r, STUDIO.drum, Some(STUDIO.drum));
                }
                Thing::Crate => bx(lo, hi, 0.0, tall, STUDIO.drum, 0.5),
                Thing::Cart => {
                    legs(lo, hi, 0.0, 0.04, 0.86, STUDIO.steel);
                    for z in [0.18, 0.83] {
                        bx(lo, hi, z, z + 0.03, STUDIO.steel, 0.45);
                    }
                    bx([lo[0] + 0.08, lo[1] + 0.08], [lo[0] + 0.5, hi[1] - 0.08], 0.21, 0.5, STUDIO.cabinet, 0.5);
                    bx([lo[0] + 0.04, lo[1] + 0.06], [lo[0] + 0.46, hi[1] - 0.06], 0.86, tall, STUDIO.carton, 0.5);
                    bx([lo[0] + 0.48, lo[1] + 0.12], [hi[0] - 0.04, hi[1] - 0.1], 0.86, tall - 0.1, STUDIO.carton, 0.5);
                }
                Thing::Bench => {
                    legs(lo, hi, 0.04, 0.06, 0.85, STUDIO.cabinet);
                    bx([lo[0] + 0.06, lo[1] + 0.06], [hi[0] - 0.06, hi[1] - 0.06], 0.2, 0.24, STUDIO.wood, 0.7);
                    bx(lo, hi, 0.85, tall, STUDIO.wood, 0.7);
                    // (The slots its tools stand in.)
                    self.bias.set(0.004);
                    for k in 0..5 {
                        let x = mx - 0.3 + 0.15 * k as f32;
                        self.line([x, my - 0.12, g + tall + 0.002], [x, my + 0.12, g + tall + 0.002], 1.5, faint(lid, 0.8));
                    }
                    self.bias.set(0.0);
                }
                Thing::SheetPallet => {
                    pallet(lo, hi, 0.0);
                    for (ya, yb) in [(lo[1] + 0.02, my - 0.01), (my + 0.01, hi[1] - 0.02)] {
                        bx([lo[0] + 0.02, ya], [hi[0] - 0.02, yb], 0.13, tall, STUDIO.sheet, 0.7);
                    }
                }
                Thing::Sawhorse => {
                    // Two trestles (a beam on four splayed legs) and a sheet lying across them.
                    for x in [lo[0] + 0.22, hi[0] - 0.22] {
                        self.cuboid([x, lo[1], g + 0.72], [x, hi[1], g + 0.72], 0.08, 0.07, STUDIO.wood, None);
                        for y in [lo[1] + 0.07, hi[1] - 0.07] {
                            for out in [-0.2f32, 0.2] {
                                self.cuboid([x, y, g + 0.7], [x + out, y, g], 0.05, 0.05, STUDIO.wood, None);
                            }
                        }
                    }
                    bx([lo[0] - 0.05, lo[1] - 0.06], [hi[0] + 0.05, hi[1] + 0.06], 0.755, tall, STUDIO.sheet, 0.5);
                }
                Thing::Table => {
                    legs(lo, hi, 0.03, 0.05, 0.8, STUDIO.cabinet);
                    for y in [lo[1] + 0.055, hi[1] - 0.055] {
                        self.rod([lo[0] + 0.05, y, g + 0.25], [hi[0] - 0.05, y, g + 0.25], 0.04, STUDIO.cabinet);
                    }
                    bx(lo, hi, 0.8, tall, STUDIO.sheet, 0.6);
                }
                Thing::WireRack => {
                    for x in [lo[0], hi[0]] {
                        for y in [lo[1], hi[1]] {
                            self.rod([x, y, g], [x, y, g + tall], 0.03, STUDIO.steel);
                        }
                    }
                    for z in [0.15, 0.7, 1.25, tall - 0.02] {
                        let z = g + z;
                        for (a, b) in [
                            ([lo[0], lo[1]], [hi[0], lo[1]]),
                            ([hi[0], lo[1]], [hi[0], hi[1]]),
                            ([hi[0], hi[1]], [lo[0], hi[1]]),
                            ([lo[0], hi[1]], [lo[0], lo[1]]),
                        ] {
                            self.rod([a[0], a[1], z], [b[0], b[1], z], 0.025, STUDIO.steel);
                        }
                        for k in 1..4 {
                            let y = lo[1] + (hi[1] - lo[1]) * k as f32 / 4.0;
                            self.rod([lo[0], y, z], [hi[0], y, z], 0.012, faint(STUDIO.steel, 0.8));
                        }
                    }
                    bx([lo[0] + 0.1, lo[1] + 0.08], [lo[0] + 0.6, hi[1] - 0.08], 0.16, 0.5, STUDIO.sheet, 0.5);
                }
                Thing::Racking => {
                    // Three bays: blue uprights, red beams at three heights, a pallet with its
                    // load on the floor and on each pair of beams.
                    let bay = (hi[0] - lo[0] - 0.1) / 3.0;
                    for k in 0..4 {
                        let x = lo[0] + bay * k as f32;
                        for y in [lo[1], hi[1] - 0.1] {
                            bx([x, y], [x + 0.1, y + 0.1], 0.0, tall, STUDIO.cabinet, 1.4);
                        }
                    }
                    let levels = [0.0f32, 1.4, 2.8];
                    for z in &levels[1..] {
                        for y in [lo[1], hi[1] - 0.08] {
                            bx([lo[0], y], [hi[0], y + 0.08], *z, z + 0.12, STUDIO.red, 0.75);
                        }
                    }
                    for y in [lo[1], hi[1] - 0.08] {
                        bx([lo[0], y], [hi[0], y + 0.08], tall - 0.2, tall - 0.08, STUDIO.red, 0.75);
                    }
                    for (n, z) in levels.iter().enumerate() {
                        let z = if n == 0 { 0.0 } else { z + 0.12 };
                        for k in 0..3usize {
                            let (xa, xb) = (lo[0] + bay * k as f32 + 0.18, lo[0] + bay * (k + 1) as f32 - 0.08);
                            pallet([xa, lo[1] + 0.02], [xb, hi[1] - 0.02], z);
                            let (colour, high) = match (n * 3 + k) % 4 {
                                0 => (STUDIO.cardboard, 0.95),
                                1 => (STUDIO.carton, 0.7),
                                2 => (STUDIO.sheet, 0.5),
                                _ => (STUDIO.cardboard, 0.8),
                            };
                            bx([xa + 0.05, lo[1] + 0.08], [xb - 0.05, hi[1] - 0.08], z + 0.13, z + 0.13 + high, colour, 0.7);
                        }
                    }
                }
                Thing::HandTruck => {
                    // Leaning back on its two wheels towards the arm's rear, cartons on its toe.
                    let x = lo[0] + 0.14;
                    for y in [lo[1] + 0.03, hi[1] - 0.11] {
                        self.cylinder([x, y, g + 0.13], [x, y + 0.08, g + 0.13], 0.13, lid, Some(lid));
                    }
                    bx([x, lo[1] + 0.12], [hi[0] - 0.05, hi[1] - 0.12], 0.04, 0.07, STUDIO.red, 0.5);
                    for y in [lo[1] + 0.16, hi[1] - 0.16] {
                        self.rod([x + 0.04, y, g + 0.07], [lo[0] + 0.02, y, g + tall], 0.045, STUDIO.red);
                    }
                    for (z, back) in [(0.45f32, 0.105f32), (0.85, 0.07), (tall, 0.02)] {
                        self.rod([lo[0] + back, lo[1] + 0.16, g + z], [lo[0] + back, hi[1] - 0.16, g + z], 0.04, STUDIO.red);
                    }
                    for (z0, z1, shy) in [(0.07f32, 0.47f32, 0.0f32), (0.47, 0.8, 0.03), (0.8, 1.05, 0.07)] {
                        bx(
                            [x + 0.1 + shy, lo[1] + 0.14 + shy],
                            [hi[0] - 0.06 - shy, hi[1] - 0.14 - shy],
                            z0,
                            z1,
                            STUDIO.cardboard,
                            0.5,
                        );
                    }
                }
                Thing::BoardPallet => {
                    pallet(lo, hi, 0.0);
                    bx([lo[0] + 0.03, lo[1] + 0.03], [hi[0] - 0.03, hi[1] - 0.03], 0.13, tall - 0.05, STUDIO.wood, 0.7);
                    bx([lo[0] + 0.05, lo[1] + 0.05], [hi[0] - 0.05, hi[1] - 0.05], tall - 0.05, tall, STUDIO.carton, 0.7);
                }
                Thing::Controller => {
                    // A pale steel cabinet on a plinth, a door in its front, a lamp on top.
                    bx(lo, hi, 0.0, 0.1, STUDIO.navy, 0.5);
                    bx(lo, hi, 0.1, tall, STUDIO.carton, 0.5);
                    let x = hi[0] + 0.004;
                    let (d0, d1) = (lo[1] + 0.08, hi[1] - 0.08);
                    self.face(
                        &[[x, d0, g + 0.2], [x, d1, g + 0.2], [x, d1, g + tall - 0.1], [x, d0, g + tall - 0.1]],
                        [1.0, 0.0, 0.0],
                        blend(STUDIO.carton, STUDIO.steel, 0.4),
                        Some(STUDIO.steel),
                    );
                    self.cylinder([mx, my, g + tall], [mx, my, g + tall + 0.16], 0.05, self.p.green, Some(self.p.green));
                }
                Thing::CartonPallet => {
                    pallet(lo, hi, 0.0);
                    for (a, b, z0, z1) in [
                        ([lo[0] + 0.03, lo[1] + 0.03], [mx - 0.01, my - 0.01], 0.13, 0.62),
                        ([mx + 0.01, lo[1] + 0.03], [hi[0] - 0.03, my - 0.01], 0.13, 0.62),
                        ([lo[0] + 0.03, my + 0.01], [mx - 0.01, hi[1] - 0.03], 0.13, 0.62),
                        ([mx + 0.01, my + 0.01], [hi[0] - 0.03, hi[1] - 0.03], 0.13, 0.62),
                        ([lo[0] + 0.03, lo[1] + 0.03], [mx - 0.01, my - 0.01], 0.62, tall),
                        ([mx + 0.01, my + 0.01], [hi[0] - 0.03, hi[1] - 0.03], 0.62, tall),
                    ] {
                        bx(a, b, z0, z1, STUDIO.cardboard, 0.5);
                    }
                }
                Thing::Column => {
                    bx([lo[0] - 0.07, lo[1] - 0.07], [hi[0] + 0.07, hi[1] + 0.07], 0.0, 0.03, STUDIO.navy, 0.5);
                    bx(lo, hi, 0.0, tall, STUDIO.navy, 1.2);
                }
                Thing::Steps => {
                    // Three treads down from the platform, away behind the arm.
                    let deep = (hi[0] - lo[0]) / 3.0;
                    let top = PLATFORM_M * factory_scale();
                    for k in 0..3 {
                        let (xa, xb) = (hi[0] - deep * (k + 1) as f32, hi[0] - deep * k as f32);
                        bx([xa, lo[1]], [xb, hi[1]], 0.0, top * (3 - k) as f32 / 4.0, STUDIO.platform, 0.5);
                    }
                }
                Thing::Block => bx(lo, hi, 0.0, tall, STUDIO.tape, 0.5),
            }
        }
        // The rail along each row of columns; and from the one down the right of the floor,
        // grey parts waiting to be painted and a frame.
        for (y, parts) in [(ROW_LEFT_Y, false), (ROW_RIGHT_Y, true)] {
            if (y > 0.0 && eye[1] > y - 0.4) || (y < 0.0 && eye[1] < y + 0.4) {
                continue;
            }
            let (xa, xb) = (ROW_X[0] - 0.5, ROW_X[3] + 0.5);
            let rail = g + ROW_RAIL;
            self.aabb([xa, y - 0.07, rail], [xb, y + 0.07, rail + 0.16], STUDIO.beam, None, 1.4);
            if !parts {
                continue;
            }
            let hang = |x: f32, top: f32| self.rod([x, y, rail], [x, y, g + top], 0.03, lid);
            // A tall panel.
            let x = (ROW_X[0] + ROW_X[1]) / 2.0;
            hang(x, 3.1);
            self.aabb([x - 0.45, y - 0.025, g + 1.2], [x + 0.45, y + 0.025, g + 3.1], STUDIO.hung, None, 0.7);
            // A frame, hung by one corner.
            let x = (ROW_X[1] + ROW_X[2]) / 2.0;
            hang(x, 3.05);
            let (mid, up, out) = (g + 2.2, 0.85, 0.6);
            let corners = [[x, y, mid + up], [x + out, y, mid], [x, y, mid - up], [x - out, y, mid]];
            for k in 0..4 {
                self.rod(corners[k], corners[(k + 1) % 4], 0.07, lid);
            }
            // Two narrower panels.
            for x in [ROW_X[2] + 0.9, ROW_X[2] + 1.9] {
                hang(x, 3.0);
                self.aabb([x - 0.3, y - 0.025, g + 1.5], [x + 0.3, y + 0.025, g + 3.0], STUDIO.hung, None, 0.7);
            }
        }
    }

    /// The shadows on the factory's floor of what stands about on it, and the darker floor at
    /// the foot of each thing. (Laid down now, on the floor, before anything solid.)
    fn shop_shadows(&self, cell: &Cell, g: f32) {
        let eye = self.lens.eye();
        let mut soft = Soft::on(g);
        for p in shop(cell) {
            if (p.lo[1] > 7.0 && eye[1] > p.lo[1]) || (p.hi[1] < -7.0 && eye[1] < p.hi[1]) || (p.hi[0] < -6.5 && eye[0] < p.hi[0]) {
                continue;
            }
            let foot = [p.lo[0], p.hi[0], p.lo[1], p.hi[1]];
            match p.what {
                Thing::Column => soft.foot(foot, 0.3, 0.25),
                // (What stands on legs: the shadow of its top, and of its shelf.)
                Thing::Bench | Thing::Table | Thing::Sawhorse | Thing::Cart => {
                    soft.shadow_of_box([p.lo[0], p.lo[1], g + p.tall - 0.1], [p.hi[0], p.hi[1], g + p.tall], 0.2, 0.25);
                    soft.shadow_of_box([p.lo[0], p.lo[1], g], [p.hi[0], p.hi[1], g + 0.22], 0.14, 0.2);
                }
                Thing::WireRack => soft.shadow_of_box([p.lo[0], p.lo[1], g], [p.hi[0], p.hi[1], g + 0.5], 0.16, 0.25),
                Thing::Racking => {
                    soft.shadow_of_box([p.lo[0], p.lo[1], g], [p.hi[0], p.hi[1], g + 1.5], 0.26, 0.3);
                    soft.foot(foot, 0.25, 0.25);
                }
                _ => {
                    soft.shadow_of_box([p.lo[0], p.lo[1], g], [p.hi[0], p.hi[1], g + p.tall], 0.24, 0.22);
                    soft.foot(foot, 0.25, 0.18);
                }
            }
        }
        self.spread(&soft);
    }

    /// The LiDAR's fields on the factory's floor, as far as the floor goes: the warning zone,
    /// the danger zone inside it, the arm's reach as a dashed ring; and a ring round the
    /// feet of whoever, and round whatever, is in a field.
    fn lidar_fields(&self, l: &crate::lidar::Picture) {
        use crate::lidar::{Kind, Zone};
        use std::f32::consts::TAU;
        let site = &l.site;
        let z = site.floor_z + 0.004;
        let [x0, x1, y0, y1] = site.walls;
        let ring = |r: f32, at: [f32; 2]| -> Vec<P3> {
            (0..120)
                .map(|k| {
                    let (sin, cos) = (k as f32 * TAU / 120.0).sin_cos();
                    [(at[0] + r * cos).clamp(x0, x1), (at[1] + r * sin).clamp(y0, y1), z]
                })
                .collect()
        };
        // A zone's ring: as far as the floor goes, and no further than the booth's front
        // (the zones stop short of the booth: it is seen, and is no one).
        let zone_ring = |r: f32| -> Vec<P3> {
            let mut points = ring(r, [0.0, 0.0]);
            if let Some([front, left, right]) = l.fields.booth {
                let stop = front - crate::lidar::FIXED_SPARE_M;
                for q in &mut points {
                    if q[0] > stop && q[1] <= left && q[1] >= -right {
                        q[0] = stop;
                    }
                }
            }
            points
        };
        // The floor the scanner can see, a little lighter than the rest: a triangle from the
        // scanner to each two points next to each other, so that whoever and whatever stands
        // in its light throws a shadow in it.
        if let Some(middle) = self.lens.see([0.0, 0.0, z]) {
            let tint = coat(Color32::WHITE, 0.16);
            let mut mesh = Mesh::default();
            mesh.colored_vertex(middle, tint);
            let seen: Vec<(Option<Pos2>, f32)> = l
                .points
                .iter()
                .map(|(q, _)| (self.lens.see([q[0], q[1], z]), q[1].atan2(q[0]).rem_euclid(TAU)))
                .collect();
            for (at, _) in &seen {
                mesh.colored_vertex(at.unwrap_or(middle), tint);
            }
            let step = TAU / crate::lidar::BEAMS as f32;
            for k in 0..seen.len() {
                let next = (k + 1) % seen.len();
                let turned = (seen[next].1 - seen[k].1).rem_euclid(TAU);
                // (Not across beams that brought nothing back.)
                if seen[k].0.is_some() && seen[next].0.is_some() && turned < step * 3.5 {
                    mesh.add_triangle(0, k as u32 + 1, next as u32 + 1);
                }
            }
            self.painter.add(Shape::mesh(mesh));
        }
        // Whoever and whatever is on the floor darkens it where they stand.
        let shade_round = |at: [f32; 2], r: f32, dark: f32| {
            let Some(middle) = self.lens.see([at[0], at[1], z]) else {
                return;
            };
            let mut mesh = Mesh::default();
            mesh.colored_vertex(middle, coat(Color32::BLACK, dark));
            let rim: Vec<Option<Pos2>> = (0..20)
                .map(|k| {
                    let (sin, cos) = (k as f32 * TAU / 20.0).sin_cos();
                    self.lens.see([at[0] + r * cos, at[1] + r * sin, z])
                })
                .collect();
            if rim.iter().any(|q| q.is_none()) {
                return;
            }
            for q in rim.iter().flatten() {
                mesh.colored_vertex(*q, Color32::TRANSPARENT);
            }
            for k in 0..20u32 {
                mesh.add_triangle(0, k + 1, (k + 1) % 20 + 1);
            }
            self.painter.add(Shape::mesh(mesh));
        };
        for body in &l.bodies {
            match body.kind {
                Kind::Person => shade_round(body.at, 0.5, 0.3),
                Kind::Object => shade_round(body.at, body.half[0].hypot(body.half[1]) + 0.25, 0.34),
            }
        }
        let path = |points: &[P3], width: f32, colour: Color32| {
            for k in 0..points.len() {
                let (a, b) = (points[k], points[(k + 1) % points.len()]);
                if let Some(ends) = self.lens.line(a, b) {
                    self.painter.line_segment(ends, Stroke::new(width, colour));
                }
            }
        };
        let f = &l.fields;
        let p = self.p;
        for (r, colour, edge, width) in [
            (f.warn, coat(p.orange, 0.13), faint(p.orange, 0.85), 2.0),
            (f.protect, coat(p.red, 0.2), faint(p.red, 0.95), 3.0),
        ] {
            let points = zone_ring(r);
            // (A fan of triangles from the middle: those with a corner behind the camera are
            // left out, the rest drawn, so it lies on the floor from any view.)
            if let Some(m) = self.lens.see([0.0, 0.0, z]) {
                let mut mesh = Mesh::default();
                mesh.colored_vertex(m, colour);
                let seen: Vec<Option<Pos2>> = points.iter().map(|q| self.lens.see(*q)).collect();
                for (k, at) in seen.iter().enumerate() {
                    mesh.colored_vertex(at.unwrap_or(m), colour);
                    let next = (k + 1) % seen.len();
                    if at.is_some() && seen[next].is_some() {
                        mesh.add_triangle(0, k as u32 + 1, next as u32 + 1);
                    }
                }
                self.painter.add(Shape::mesh(mesh));
            }
            path(&points, width, edge);
        }
        let reach: Vec<Pos2> = ring(f.reach, [0.0, 0.0]).iter().filter_map(|q| self.lens.see(*q)).collect();
        if reach.len() > 2 {
            let mut closed = reach.clone();
            closed.push(reach[0]);
            self.painter.add(Shape::dashed_line(&closed, Stroke::new(1.6_f32, faint(STUDIO.ink, 0.6)), 7.0, 5.0));
        }
        for body in &l.bodies {
            let colour = match body.zone {
                Zone::Protect | Zone::Own => p.red,
                Zone::Warn => p.orange,
                _ => continue,
            };
            let r = match body.kind {
                Kind::Person => 0.45,
                Kind::Object => body.half[0].hypot(body.half[1]) + 0.1,
            };
            let points: Vec<Pos2> = ring(r, body.at).iter().filter_map(|q| self.lens.see(*q)).collect();
            if points.len() > 2 {
                let mut closed = points.clone();
                closed.push(points[0]);
                self.painter.add(Shape::line(closed, Stroke::new(3.0_f32, colour)));
            }
        }
    }

    /// The scanner at the foot of the arm's pedestal, and the people and the things on the
    /// floor, at their own size.
    fn lidar_things(&self, l: &crate::lidar::Picture) {
        use crate::lidar::{Kind, Verdict};
        let site = &l.site;
        let g = site.floor_z;
        let light = match &l.verdict {
            Verdict::Clear => self.p.green,
            Verdict::Warning { .. } => self.p.orange,
            Verdict::Stopped(_) => self.p.red,
        };
        // The scanner: a yellow body round the pedestal with a dark window where the beam
        // comes out, and a lamp in the colour of what it says.
        let r = site.base_r;
        self.cylinder([0.0, 0.0, site.plane_z - 0.07], [0.0, 0.0, site.plane_z - 0.025], r + 0.02, STUDIO.tape, Some(STUDIO.tape));
        self.cylinder([0.0, 0.0, site.plane_z - 0.025], [0.0, 0.0, site.plane_z + 0.025], r, STUDIO.column, Some(STUDIO.column));
        self.cylinder([0.0, 0.0, site.plane_z + 0.025], [0.0, 0.0, site.plane_z + 0.06], r + 0.02, STUDIO.tape, Some(light));
        for body in &l.bodies {
            match body.kind {
                Kind::Person => self.person(body, g),
                Kind::Object => {
                    // A crate on a pallet, turned as it was put down.
                    let (sin, cos) = body.heading.sin_cos();
                    let ends = |z: f32, k: f32| -> (P3, P3) {
                        (
                            [body.at[0] - cos * body.half[0] * k, body.at[1] - sin * body.half[0] * k, z],
                            [body.at[0] + cos * body.half[0] * k, body.at[1] + sin * body.half[0] * k, z],
                        )
                    };
                    let pallet = 0.12f32.min(body.tall * 0.3);
                    let (a, b) = ends(g + pallet / 2.0, 1.0);
                    self.cuboid(a, b, body.half[1] * 2.0, pallet, blend(STUDIO.wood, Color32::BLACK, 0.25), None);
                    let (a, b) = ends(g + pallet + (body.tall - pallet) / 2.0, 0.94);
                    self.cuboid(a, b, body.half[1] * 1.88, body.tall - pallet, STUDIO.wood, Some(blend(STUDIO.wood, Color32::BLACK, 0.35)));
                }
            }
        }
    }

    /// One person, 1.7 m tall, in a white hard hat and a yellow vest: walking with a swing of the
    /// legs and the arms, or standing.
    fn person(&self, body: &crate::lidar::BodyView, g: f32) {
        // (As the worker in the team's model: navy overalls, a yellow vest, a white hard hat.)
        let trousers = Color32::from_rgb(0x24, 0x30, 0x4C);
        let shoes = Color32::from_rgb(0x1C, 0x1C, 0x20);
        let skin = Color32::from_rgb(0xD8, 0xA9, 0x86);
        let vest = Color32::from_rgb(0xE6, 0xC9, 0x3E);
        let band = Color32::from_rgb(0xD2, 0xB4, 0x30);
        let shirt = Color32::from_rgb(0x24, 0x30, 0x4C);
        let hat = Color32::from_rgb(0xF3, 0xF3, 0xEF);
        let (sin, cos) = body.heading.sin_cos();
        // A point of the body: so far to its left, so far ahead, so high off the floor.
        let at = |left: f32, ahead: f32, up: f32| -> P3 {
            [
                body.at[0] - sin * left + cos * ahead,
                body.at[1] + cos * left + sin * ahead,
                g + up,
            ]
        };
        let swing = if body.walking { body.stride.sin() } else { 0.0 };
        let lift = if body.walking { body.stride.cos() } else { 0.0 };
        let (hip, shoulder) = (0.92, 1.43);
        // Legs: each a thigh and a shin, the foot ahead of the hip or behind it as they walk,
        // the one swinging forward lifted and its knee bent.
        for side in [1.0f32, -1.0] {
            let s = swing * side;
            let up = (lift * side).max(0.0) * 0.09;
            let foot = at(side * 0.1, 0.30 * s, 0.07 + up);
            let top = at(side * 0.1, 0.0, hip);
            let knee = at(side * 0.1, 0.17 * s + 0.05 + up * 1.4, 0.5 + up * 0.6);
            self.cylinder(top, knee, 0.075, trousers, Some(trousers));
            self.cylinder(knee, foot, 0.058, trousers, Some(trousers));
            let heel = at(side * 0.1, 0.30 * s - 0.08, 0.04 + up);
            let toe = at(side * 0.1, 0.30 * s + 0.17, 0.04 + up);
            self.cuboid(heel, toe, 0.1, 0.08, shoes, None);
        }
        // The body: hips, a vest with a bright band round it, shoulders as wide as the scan
        // finds them.
        let wide = body.half[1];
        self.cuboid(at(-wide * 0.8, 0.0, hip + 0.04), at(wide * 0.8, 0.0, hip + 0.04), 0.2, 0.2, trousers, None);
        self.cuboid(at(-wide * 0.86, 0.0, 1.18), at(wide * 0.86, 0.0, 1.18), body.half[0] * 1.7, 0.5, vest, None);
        self.cuboid(at(-wide * 0.88, 0.0, 1.14), at(wide * 0.88, 0.0, 1.14), body.half[0] * 1.76, 0.06, band, None);
        // Arms: swinging against the legs as they walk, hanging as they stand.
        for side in [1.0f32, -1.0] {
            let s = -swing * side;
            let from = at(side * (wide + 0.035), 0.0, shoulder - 0.05);
            let elbow = at(side * (wide + 0.05), 0.12 * s, shoulder - 0.36);
            let hand = at(side * (wide + 0.04), 0.26 * s + 0.04, shoulder - 0.66);
            self.cylinder(from, elbow, 0.05, shirt, Some(shirt));
            self.cylinder(elbow, hand, 0.042, shirt, Some(skin));
        }
        // Neck, head, and a hard hat with its peak the way they face.
        self.cylinder(at(0.0, 0.0, shoulder), at(0.0, 0.0, shoulder + 0.08), 0.05, skin, Some(skin));
        self.cylinder(at(0.0, 0.01, shoulder + 0.07), at(0.0, 0.01, shoulder + 0.13), 0.085, skin, Some(skin));
        self.cylinder(at(0.0, 0.01, shoulder + 0.13), at(0.0, 0.01, shoulder + 0.21), 0.1, skin, Some(skin));
        self.cylinder(at(0.0, 0.0, shoulder + 0.2), at(0.0, 0.0, shoulder + 0.235), 0.125, hat, Some(hat));
        self.cylinder(at(0.0, 0.0, shoulder + 0.235), at(0.0, 0.0, shoulder + 0.29), 0.1, hat, Some(hat));
        self.cuboid(at(0.0, 0.08, shoulder + 0.215), at(0.0, 0.2, shoulder + 0.215), 0.17, 0.02, hat, None);
    }

    /// The scan itself, over everything: the floor the scanner can see as a pale fan (what
    /// stands in its light throws a shadow in it), a beam to every point in a field, and every
    /// point, in the colour of the field it is in. The fields' names where their rings come
    /// nearest the camera, and what the LiDAR says in the picture's corner.
    fn lidar_scan(&self, l: &crate::lidar::Picture, rect: Rect) {
        use crate::lidar::{Verdict, Why, Zone, PERSON_SIZED_M};
        let z = l.site.plane_z;
        let p = self.p;
        let pale = Color32::from_rgb(0x6F, 0xCF, 0xFF);
        let colour = |zone: Zone| match zone {
            Zone::Protect => p.red,
            Zone::Warn => p.orange,
            Zone::Booth | Zone::Outside => pale,
            Zone::Own => Color32::TRANSPARENT,
        };
        for (q, zone) in l.points.iter() {
            if !matches!(zone, Zone::Protect | Zone::Warn) {
                continue;
            }
            let r = q[0].hypot(q[1]).max(1e-3);
            let from = (l.site.base_r + 0.03).min(r);
            let start = [q[0] / r * from, q[1] / r * from, z];
            if let Some(ends) = self.lens.line(start, [q[0], q[1], z]) {
                self.painter.line_segment(ends, Stroke::new(1.0_f32, faint(colour(*zone), 0.35)));
            }
        }
        for (q, zone) in l.points.iter() {
            if *zone == Zone::Own {
                continue;
            }
            if let Some(at) = self.lens.see([q[0], q[1], z]) {
                let big = matches!(zone, Zone::Protect | Zone::Warn);
                self.painter.circle_filled(at, if big { 2.8 } else { 1.5 }, colour(*zone));
            }
        }
        // The fields' names, on the floor where each ring comes nearest the camera (in the
        // big picture: in the small one they would lie on top of one another).
        let eye = self.lens.eye();
        let towards = eye[1].atan2(eye[0]);
        let f = &l.fields;
        let font = FontId::new(11.0, theme::medium());
        for (r, turn, text, dot) in [
            (f.protect, 0.0f32, format!("DANGER ZONE  {:.2} m", f.protect), p.red),
            (f.warn, 0.7, format!("WARNING ZONE  {:.2} m", f.warn), p.orange),
            (f.reach, -0.75, format!("ARM'S REACH  {:.2} m", f.reach), STUDIO.ink),
        ] {
            let (sin, cos) = (towards + turn).sin_cos();
            let Some(at) = self.lens.see([r * cos, r * sin, l.site.floor_z]) else {
                continue;
            };
            if rect.width() < 600.0 || !rect.shrink(40.0).contains(at) {
                continue;
            }
            let galley = self.painter.layout_no_wrap(text, font.clone(), STUDIO.ink);
            let tag = Rect::from_center_size(at, galley.size() + Vec2::new(26.0, 8.0));
            self.painter.rect_filled(tag, tag.height() / 2.0, Color32::from_white_alpha(232));
            self.painter.circle_filled(tag.left_center() + Vec2::new(10.0, 0.0), 3.5, dot);
            self.painter.galley(
                Pos2::new(tag.left() + 18.0, tag.center().y - galley.size().y / 2.0),
                galley,
                STUDIO.ink,
            );
        }
        let (word, dot) = match &l.verdict {
            Verdict::Clear => ("LiDAR  ·  clear".to_string(), p.green),
            Verdict::Warning { distance } => (format!("LiDAR  ·  someone near, {distance:.2} m"), p.orange),
            Verdict::Stopped(Why::Inside { size, distance }) => (
                format!(
                    "LiDAR  ·  arm held: {} {distance:.2} m from it",
                    if *size >= PERSON_SIZED_M { "someone" } else { "something small" }
                ),
                p.red,
            ),
            Verdict::Stopped(Why::Silent) => ("LiDAR  ·  no scans: arm held".to_string(), p.red),
        };
        let font = egui::FontId::proportional(12.0);
        let galley = self.painter.layout_no_wrap(word, font, STUDIO.ink);
        let pill = Rect::from_min_size(
            rect.left_top() + Vec2::new(10.0, 44.0),
            Vec2::new(galley.size().x + 30.0, galley.size().y + 10.0),
        );
        self.painter.rect_filled(pill, pill.height() / 2.0, Color32::from_white_alpha(235));
        self.painter.circle_filled(pill.left_center() + Vec2::new(12.0, 0.0), 4.0, dot);
        self.painter.galley(
            pill.left_center() + Vec2::new(22.0, -galley.size().y / 2.0),
            galley,
            STUDIO.ink,
        );
    }
    /// The raised platform the arm stands on, running up to the booth's footing, its top edged
    /// with hazard tape and two white lines; the arm's low pedestal on it, a steel plate with
    /// bolts and gussets and a white collar; the arm's shadow on it.
    fn platform(&self, arm: Option<&Arm>, [x0, x1, y0, y1]: [f32; 4]) {
        let top = PLATFORM_TOP;
        self.aabb(
            [x0, y0, GROUND_Z],
            [x1, y1, top],
            STUDIO.platform,
            None,
            0.1,
        );
        let e = 0.009;
        let corners = [
            [x0 + e, y0 + e, top],
            [x1 - e, y0 + e, top],
            [x1 - e, y1 - e, top],
            [x0 + e, y1 - e, top],
            [x0 + e, y0 + e, top],
        ];
        for pair in corners.windows(2) {
            self.tape(pair[0], pair[1], 0.014);
        }
        self.bias.set(0.06);
        for y in [-0.07f32, 0.07] {
            self.line(
                [x0 + 0.03, y, top + 0.0005],
                [-0.085, y, top + 0.0005],
                2.0,
                Color32::WHITE,
            );
        }
        self.bias.set(0.0);
        // The arm's shadow on the platform, straight down.
        if let Some(arm) = arm {
            let dark = faint(Color32::BLACK, 0.16);
            for pair in arm.joints.windows(2).skip(1) {
                let on = |p: P3| [p[0].min(x1), p[1], top + 0.001];
                let (a, b) = (on(pair[0]), on(pair[1]));
                if let Some(ends) = self.lens.line(a, b) {
                    let depth = self.lens.depth(between(a, b, 0.5));
                    let width = self.lens.points(0.03, depth).max(2.0);
                    self.emit(
                        Shape::line_segment(ends, Stroke::new(width, dark)),
                        depth - 0.05,
                    );
                }
            }
        }
        // The pedestal: a plate, four bolts, four gussets and the white collar.
        let plate_top = top + 0.012;
        self.aabb(
            [-0.072, -0.072, top],
            [0.072, 0.072, plate_top],
            STUDIO.plate,
            None,
            0.2,
        );
        for (x, y) in [
            (-0.058, -0.058),
            (0.058, -0.058),
            (-0.058, 0.058),
            (0.058, 0.058),
        ] {
            // (A bolt head is a dot. As a sixteen-sided solid a few points across, the soft
            // edge its faces are given shot out into a long thin spike now and then, which
            // showed as a dashed dark line standing up out of the pedestal.)
            let at = [x, y, plate_top + 0.003];
            if let Some(seen) = self.lens.see(at) {
                let depth = self.lens.depth(at);
                let r = self.lens.points(0.006, depth).max(1.0);
                self.emit(
                    Shape::circle_filled(seen, r, self.haze(STUDIO.column, depth)),
                    depth - 0.05,
                );
            }
        }
        let collar = -0.002 - plate_top;
        for d in [[1.0f32, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
            let p = |r: f32, z: f32| [d[0] * r, d[1] * r, z];
            let tri = [
                p(0.044, plate_top),
                p(0.066, plate_top),
                p(0.044, plate_top + collar * 0.85),
            ];
            let side = [-d[1], d[0], 0.0];
            self.face(
                &tri,
                side,
                STUDIO.arm,
                Some(blend(STUDIO.arm, Color32::BLACK, 0.2)),
            );
            self.face(
                &tri,
                mul(side, -1.0),
                STUDIO.arm,
                Some(blend(STUDIO.arm, Color32::BLACK, 0.2)),
            );
        }
        self.cylinder(
            [0.0, 0.0, plate_top],
            [0.0, 0.0, -0.002],
            0.044,
            STUDIO.arm,
            None,
        );
    }

    /// The booth round the work, and the work's shadow on its floor; a wall the camera is
    /// beyond is cut away (a side wall from beside it, the back wall from behind it, the roof
    /// from right above), so the work can be seen through where it stands.
    fn booth(&self, b: &Booth, work: &Work) {
        let eye = self.lens.eye();
        let (l, r) = (b.left, -b.right);
        let middle = [
            (b.front + b.back) / 2.0,
            (l + r) / 2.0,
            (b.base + b.top) / 2.0,
        ];
        let inside = Some((middle, STUDIO.inner));
        let tile = 0.08;
        // The footing, and the dark floor inside.
        self.aabb(
            [b.front - 0.02, r - 0.02, GROUND_Z],
            [b.back + WALL_M + 0.02, l + 0.02, b.base],
            STUDIO.concrete,
            // (Its top, which looks up towards the booth's middle, is the booth's dark floor.)
            Some((middle, STUDIO.booth_floor)),
            tile,
        );
        // The work's shadow on it, soft, straight below: as long as the object is wide, and
        // turning with it.
        let under = (work.at.0, work.at.1.clamp(r + 0.03, l - 0.03));
        if let Some(centre) = self.lens.see([under.0, under.1, b.base + 0.001]) {
            let mut shadow = Mesh::default();
            shadow.colored_vertex(centre, faint(Color32::BLACK, 0.4));
            let (long, short) = (
                work.board.wide / 2.0 + 0.015,
                work.board.thick / 2.0 + 0.015,
            );
            let ring: Vec<Pos2> = (0..=24)
                .filter_map(|n| {
                    let (sin, cos) = (std::f32::consts::TAU * n as f32 / 24.0).sin_cos();
                    let p = work.turned((short * cos, long * sin));
                    self.lens
                        .see([under.0 + p.0, (under.1 + p.1).clamp(r, l), b.base + 0.001])
                })
                .collect();
            for p in &ring {
                shadow.colored_vertex(*p, Color32::TRANSPARENT);
            }
            for n in 1..ring.len() as u32 {
                shadow.add_triangle(0, n, n + 1);
            }
            let depth = self.lens.depth([b.rail_x, 0.0, b.base]);
            self.emit(Shape::mesh(shadow), depth - 0.06);
        }
        // The threshold of the door.
        self.tape(
            [b.front + 0.016, -b.door, b.base],
            [b.front + 0.016, b.door, b.base],
            0.014,
        );
        // The front: two pillars either side of the door, a header over it from side to side,
        // a dark frame round the door. (The header lies on the pillars, not between them: the
        // faces of the pillars that look into the doorway are dark, and where the header hid
        // them a piece of one showed through it now and then.)
        let (f, fw) = (b.front, b.front + WALL_M);
        self.aabb(
            [f, b.door, b.base],
            [fw, l, b.door_top],
            STUDIO.wall,
            inside,
            tile,
        );
        self.aabb(
            [f, r, b.base],
            [fw, -b.door, b.door_top],
            STUDIO.wall,
            inside,
            tile,
        );
        self.aabb(
            [f, r, b.door_top],
            [fw, l, b.top],
            STUDIO.wall,
            inside,
            tile,
        );
        let t = 0.011;
        self.aabb(
            [f - 0.004, b.door - t, b.base],
            [fw, b.door, b.door_top],
            STUDIO.trim,
            None,
            tile,
        );
        self.aabb(
            [f - 0.004, -b.door, b.base],
            [fw, -b.door + t, b.door_top],
            STUDIO.trim,
            None,
            tile,
        );
        self.aabb(
            [f - 0.004, -b.door, b.door_top - t],
            [fw, b.door, b.door_top],
            STUDIO.trim,
            None,
            tile,
        );
        // Filter panels, slatted, so many side by side in two rows, each in a dark frame.
        #[allow(clippy::too_many_arguments)]
        let panels = |x: f32,
                      y: f32,
                      along_x: bool,
                      (lo, hi): (f32, f32),
                      (z0, z1): (f32, f32),
                      across: usize,
                      normal: P3| {
            let q = |s: f32, z: f32| if along_x { [s, y, z] } else { [x, s, z] };
            // (Seen from behind, the wall they are on hides them, slats and all.)
            if dot(normal, sub(eye, q((lo + hi) / 2.0, (z0 + z1) / 2.0))) <= 0.0 {
                return;
            }
            let (gap, rim) = (0.008, 0.004);
            let zm = (z0 + z1) / 2.0;
            let wide = (hi - lo - gap * (across as f32 - 1.0)) / across as f32;
            for n in 0..across {
                let s0 = lo + (wide + gap) * n as f32;
                let s1 = s0 + wide;
                for (za, zb) in [(z0, zm - gap / 2.0), (zm + gap / 2.0, z1)] {
                    self.bias.set(0.048);
                    self.face(
                        &[
                            q(s0 - rim, za - rim),
                            q(s1 + rim, za - rim),
                            q(s1 + rim, zb + rim),
                            q(s0 - rim, zb + rim),
                        ],
                        normal,
                        STUDIO.trim,
                        None,
                    );
                    self.bias.set(0.05);
                    self.face(
                        &[q(s0, za), q(s1, za), q(s1, zb), q(s0, zb)],
                        normal,
                        STUDIO.filter,
                        Some(STUDIO.filter_line),
                    );
                    self.bias.set(0.052);
                    let slats = ((s1 - s0) / 0.011) as usize;
                    for m in 1..slats {
                        let s = s0 + (s1 - s0) * m as f32 / slats as f32;
                        self.line(
                            q(s, za + 0.003),
                            q(s, zb - 0.003),
                            1.0,
                            faint(STUDIO.filter_line, 0.8),
                        );
                    }
                    self.bias.set(0.0);
                }
            }
        };
        // The two sides, each with two filter panels let into it, one over the other, seen
        // from outside. (Either is left out when the camera is beyond it.)
        let (bk, bw) = (b.back, b.back + WALL_M);
        let high = b.door_top - b.base;
        if eye[1] < l {
            self.aabb(
                [f, l - WALL_M, b.base],
                [bw, l, b.top],
                STUDIO.wall,
                inside,
                tile,
            );
            let deep = bk - f;
            panels(
                0.0,
                l + 0.001,
                true,
                (f + deep * 0.32, f + deep * 0.72),
                (b.base + high * 0.12, b.base + high * 0.78),
                1,
                [0.0, 1.0, 0.0],
            );
        }
        if eye[1] > r {
            self.aabb(
                [f, r, b.base],
                [bw, r + WALL_M, b.top],
                STUDIO.wall,
                inside,
                tile,
            );
            let deep = bk - f;
            panels(
                0.0,
                r - 0.001,
                true,
                (f + deep * 0.32, f + deep * 0.72),
                (b.base + high * 0.12, b.base + high * 0.78),
                1,
                [0.0, -1.0, 0.0],
            );
        }
        // The back wall, and on its inside the filter panels: two by two, behind the work,
        // seen through the door either side of it.
        if eye[0] < bw {
            self.aabb([bk, r, b.base], [bw, l, b.top], STUDIO.wall, inside, tile);
            panels(
                bk - 0.002,
                0.0,
                false,
                (-b.door * 1.08, b.door * 1.08),
                (b.base + high * 0.2, b.base + high * 0.86),
                2,
                [-1.0, 0.0, 0.0],
            );
        }
        // The roof, with the dark housing of the conveyor's drive on it over the door.
        if !self.from_above() {
            self.aabb(
                [f, r, b.top],
                [bw, l, b.top + WALL_M],
                STUDIO.wall,
                inside,
                tile,
            );
            self.aabb(
                [f + 0.01, -b.door * 0.45, b.top + WALL_M],
                [f + 0.08, b.door * 0.45, b.top + WALL_M + 0.03],
                STUDIO.trim,
                None,
                0.2,
            );
            // A black handrail round the roof's edge: posts, a top rail and one half way up.
            // (A run along a side the camera is beyond goes with that side's wall.)
            let (z0, tall, bar) = (b.top + WALL_M, 0.165, 0.012);
            let e = 0.006;
            let runs: [([f32; 2], [f32; 2], bool); 4] = [
                ([f + e, r + e], [f + e, l - e], true),
                ([f + e, l - e], [bw - e, l - e], eye[1] < l),
                ([bw - e, l - e], [bw - e, r + e], eye[0] < bw),
                ([bw - e, r + e], [f + e, r + e], eye[1] > r),
            ];
            for (from, to, shown) in runs {
                if !shown {
                    continue;
                }
                let long = (to[0] - from[0]).hypot(to[1] - from[1]);
                let bays = (long / 0.16).ceil().max(1.0) as usize;
                let at = |n: usize, z: f32| -> P3 {
                    let s = n as f32 / bays as f32;
                    [from[0] + (to[0] - from[0]) * s, from[1] + (to[1] - from[1]) * s, z]
                };
                for n in 0..bays {
                    self.rod(at(n, z0), at(n, z0 + tall), bar, STUDIO.lid);
                    self.rod(at(n, z0 + tall), at(n + 1, z0 + tall), bar, STUDIO.lid);
                    self.rod(at(n, z0 + tall * 0.5), at(n + 1, z0 + tall * 0.5), bar * 0.8, STUDIO.lid);
                }
                self.rod(at(bays, z0), at(bays, z0 + tall), bar, STUDIO.lid);
            }
        }
        // A faint seam where the front's panels meet, half way up.
        self.bias.set(0.05);
        let z = b.base + (b.top - b.base) * 0.5;
        for (ya, yb) in [(b.door, l), (r, -b.door)] {
            if eye[0] >= f {
                break;
            }
            self.line(
                [f - 0.001, ya, z],
                [f - 0.001, yb, z],
                1.0,
                faint(STUDIO.joint_line, 0.7),
            );
        }
        self.bias.set(0.0);
        // Where the conveyor goes in through the left side and out through the right: a
        // dark slot in each, as tall as the object and its hanger and a little wider than
        // the object is thick. (Seen from outside; from inside the wall is dark as it is.)
        let slot = work.board.thick / 2.0 + 0.016;
        let (sz0, sz1) = (work.board.bottom() - 0.012, b.top - 0.008);
        for (y, normal) in [(l + 0.001, [0.0, 1.0, 0.0]), (r - 0.001, [0.0, -1.0, 0.0])] {
            let q = |x: f32, z: f32| [x, y, z];
            self.bias.set(0.05);
            self.face(
                &[
                    q(b.rail_x - slot - 0.005, sz0 - 0.005),
                    q(b.rail_x + slot + 0.005, sz0 - 0.005),
                    q(b.rail_x + slot + 0.005, sz1),
                    q(b.rail_x - slot - 0.005, sz1),
                ],
                normal,
                STUDIO.trim,
                None,
            );
            self.bias.set(0.052);
            self.face(
                &[
                    q(b.rail_x - slot, sz0),
                    q(b.rail_x + slot, sz0),
                    q(b.rail_x + slot, sz1),
                    q(b.rail_x - slot, sz1),
                ],
                normal,
                STUDIO.booth_floor,
                None,
            );
            self.bias.set(0.0);
        }
        // The signs, either side of the door, facing the arm: DANGER on the narrower left of
        // the front, CAUTION, a size bigger, on the wider right.
        if eye[0] < f {
            let (room_l, room_r) = (l - b.door, b.right - b.door);
            self.sign(
                f - 0.001,
                b.door + room_l * 0.5,
                b.base + high * 0.73,
                (b.door * 0.42).min(room_l * 0.42) / 0.07,
                STUDIO.danger,
                "DANGER",
                &["WEAR", "RESPIRATOR", "WHILE", "SPRAYING"],
                true,
            );
            self.sign(
                f - 0.001,
                -(b.door + room_r * 0.42),
                b.base + high * 0.64,
                (b.door * 0.62).min(room_r * 0.4) / 0.07,
                STUDIO.caution,
                "CAUTION",
                &["ROBOT WORKING", "KEEP OUT OF ZONE"],
                false,
            );
        }
    }

    /// The conveyor: an orange rail in a closed loop, just under the booth's roof. Its front
    /// run goes right through the booth, on black frames either side; then it turns back round
    /// behind the booth and comes along there on posts. The objects hang from it.
    fn conveyor(&self, b: &Booth, line: &Line) {
        let eye = self.lens.eye();
        let (l, r) = (b.left, -b.right);
        let k = CELL;
        let (rz0, rz1) = (b.top - 0.035, b.top - 0.012);
        let half = 0.008;
        // The front run, in three stretches: left of the booth, through it, right of it.
        for (n, (ya, yb)) in [(l, line.half), (r + WALL_M, l - WALL_M), (-line.half, r)]
            .into_iter()
            .enumerate()
        {
            // (From right above, the rail inside the booth would hide the work under it.)
            if n == 1 && self.from_above() {
                continue;
            }
            self.aabb(
                [line.x - half, ya, rz0],
                [line.x + half, yb, rz1],
                STUDIO.beam,
                None,
                0.15,
            );
        }
        // The back run, and the two bends that join it to the front one.
        let back = line.x + line.deep;
        if !line.hidden((back, 0.0), eye) {
            self.aabb(
                [back - half, -line.half, rz0],
                [back + half, line.half, rz1],
                STUDIO.beam,
                None,
                0.15,
            );
        }
        let radius = line.deep / 2.0;
        const PIECES: usize = 12;
        for side in [1.0f32, -1.0] {
            if line.hidden((line.x, side * (line.half + radius)), eye) {
                continue;
            }
            let at = |n: usize| -> P3 {
                let (sin, cos) = (std::f32::consts::PI * n as f32 / PIECES as f32).sin_cos();
                [
                    line.x + radius - radius * cos,
                    side * (line.half + radius * sin),
                    (rz0 + rz1) / 2.0,
                ]
            };
            for n in 0..PIECES {
                self.cuboid(at(n), at(n + 1), 2.0 * half, rz1 - rz0, STUDIO.beam, None);
            }
        }
        // What carries it: a black frame over the front run either side of the booth, and
        // posts with an arm out to the rail along the back run and at the bends.
        let (leg, apart) = (0.014 * k, 0.16 * k);
        for y in [l + 0.3 * k, r - 0.3 * k] {
            // (A frame the camera is beyond would stand between it and the cell.)
            if (y < 0.0 && eye[1] < y) || (y > 0.0 && eye[1] > y) {
                continue;
            }
            for x in [line.x - apart, line.x + apart] {
                self.aabb(
                    [x - leg, y - leg, GROUND_Z],
                    [x + leg, y + leg, rz1 + 0.02],
                    STUDIO.navy,
                    None,
                    0.25,
                );
            }
            self.aabb(
                [line.x - apart - leg, y - leg, rz1],
                [line.x + apart + leg, y + leg, rz1 + 0.02],
                STUDIO.navy,
                None,
                0.25,
            );
        }
        let out = back + 0.07;
        for y in [-line.half, 0.0, line.half] {
            if line.hidden((out, y), eye) {
                continue;
            }
            self.aabb(
                [out - leg, y - leg, GROUND_Z],
                [out + leg, y + leg, rz1 + 0.02],
                STUDIO.navy,
                None,
                0.25,
            );
            self.aabb(
                [back - half, y - leg, rz1],
                [out + leg, y + leg, rz1 + 0.02],
                STUDIO.navy,
                None,
                0.25,
            );
        }
    }

    /// A sign on the booth's front, facing the arm, `k` times the size it was first drawn: a
    /// white plate, a coloured band with its word in it, and its lines under it; the DANGER
    /// sign with a respirator's dark disc beside its lines.
    #[allow(clippy::too_many_arguments)]
    fn sign(
        &self,
        x: f32,
        y: f32,
        z: f32,
        k: f32,
        band: Color32,
        head: &str,
        lines: &[&str],
        disc: bool,
    ) {
        let (w, h) = (0.07 * k, 0.085 * k);
        let plate = |ya: f32, yb: f32, z0: f32, z1: f32| {
            [[x, ya, z0], [x, yb, z0], [x, yb, z1], [x, ya, z1]]
        };
        // (Laid well over the wall: a tile of the wall beside it can be some centimetres
        // nearer than it is, seen at a slant, and nothing else comes that close to the wall.
        // And all of it at the one depth, its plate's, in the order it is drawn: seen at a
        // slant, the words and the disc on the far half of the plate are further off than its
        // middle, and were laid down under it.)
        let was = self.fixed.get();
        if was.is_none() {
            self.fixed.set(Some(self.lens.depth([x, y, z]) - 0.05));
        }
        self.bias.set(0.05);
        self.face(
            &plate(y + w, y - w, z - h, z + h),
            [-1.0, 0.0, 0.0],
            Color32::WHITE,
            Some(STUDIO.joint_line),
        );
        self.bias.set(0.052);
        self.face(
            &plate(y + w * 0.86, y - w * 0.86, z + h * 0.5, z + h * 0.88),
            [-1.0, 0.0, 0.0],
            band,
            None,
        );
        self.bias.set(0.0);
        // (Seen from the side the plate is a sliver: its words are set between its two edges
        // as they look from here, and made to fit it or left out, not written across the wall
        // beside it.)
        let text = |words: &str, at: P3, metres: f32, ink: Color32, share: f32| {
            let (Some(left), Some(right)) = (
                self.lens.see([at[0], y + w, at[2]]),
                self.lens.see([at[0], y - w, at[2]]),
            ) else {
                return;
            };
            let seen = left + (right - left) * ((y + w - at[1]) / (2.0 * w));
            let across = (left - right).length();
            let depth = self.lens.depth(at);
            let size = self.lens.points(metres * k, depth).min(24.0);
            if size < 3.5 {
                return;
            }
            let shape = self.painter.ctx().fonts(|f| {
                let wide = f
                    .layout_no_wrap(words.to_string(), FontId::new(size, theme::semibold()), ink)
                    .size()
                    .x;
                let room = across * share;
                let size = if wide > room { size * room / wide.max(1.0) } else { size };
                (size >= 3.5).then(|| {
                    Shape::text(
                        f,
                        seen,
                        Align2::CENTER_CENTER,
                        words,
                        FontId::new(size, theme::semibold()),
                        ink,
                    )
                })
            });
            if let Some(shape) = shape {
                self.emit(shape, depth - 0.055);
            }
        };
        let head_ink = if band == STUDIO.caution {
            STUDIO.tape_dark
        } else {
            Color32::WHITE
        };
        text(head, [x - 0.002, y, z + h * 0.69], 0.022, head_ink, 0.92);
        let ty = if disc { y - w * 0.28 } else { y };
        let step = if lines.len() > 2 { 0.024 } else { 0.034 } * k;
        let top = z + h * 0.3;
        for (n, words) in lines.iter().enumerate() {
            text(
                words,
                [x - 0.002, ty, top - step * n as f32],
                if lines.len() > 2 { 0.0125 } else { 0.0135 },
                STUDIO.ink,
                // (Beside the respirator's disc, the words have the rest of the plate.)
                if disc { 0.5 } else { 0.92 },
            );
        }
        if disc {
            let at = [x - 0.002, y + w * 0.55, z - h * 0.08];
            if let Some(seen) = self.lens.see(at) {
                let depth = self.lens.depth(at);
                let r = self.lens.points(0.022 * k, depth);
                self.emit(Shape::circle_filled(seen, r, STUDIO.ink), depth - 0.055);
                self.emit(
                    Shape::circle_filled(
                        seen + Vec2::new(r * 0.25, -r * 0.1),
                        r * 0.45,
                        Color32::WHITE,
                    ),
                    depth - 0.056,
                );
            }
        }
        self.fixed.set(was);
    }

    /// The work, as a solid: a board, each of its six faces lit as it faces, hung from the
    /// booth's rail by a rod to the middle of its top, on a swivel it turns under. `paint` is
    /// called once its faces are given, so the paint is laid on them.
    fn thing(&self, work: &Work, rail_z: f32, paint: impl FnOnce()) {
        let board = &work.board;
        let (bottom, top) = (board.bottom(), board.top());
        let body = STUDIO.work;
        let edge = Some(blend(body, STUDIO.ink, 0.3));
        // The hanger: a trolley on the rail, a rod down from it, and a swivel on the middle
        // of the object's top.
        let head = [work.at.0, work.at.1, top];
        self.aabb(
            [head[0] - 0.012, head[1] - 0.012, rail_z - 0.006],
            [head[0] + 0.012, head[1] + 0.012, rail_z + 0.016],
            STUDIO.trim,
            None,
            0.2,
        );
        self.cuboid(
            [head[0], head[1], top + 0.012],
            [head[0], head[1], rail_z],
            0.005,
            0.005,
            STUDIO.steel,
            None,
        );
        self.cuboid(
            head,
            [head[0], head[1], top + 0.012],
            0.014,
            0.014,
            STUDIO.steel,
            None,
        );
        // Its four upright faces; then its top and its foot.
        for face in 0..PLACES {
            let across = board.across(face);
            self.face(
                &[
                    work.point(face, 0.0, bottom),
                    work.point(face, across, bottom),
                    work.point(face, across, top),
                    work.point(face, 0.0, top),
                ],
                work.normal(face),
                body,
                edge,
            );
        }
        for (z, up) in [(top, 1.0f32), (bottom, -1.0)] {
            self.face(
                &[
                    work.point(0, 0.0, z),
                    work.point(0, board.wide, z),
                    work.point(2, 0.0, z),
                    work.point(2, board.wide, z),
                ],
                [0.0, 0.0, up],
                body,
                edge,
            );
        }
        // What has been sprayed lies on its faces.
        paint();
    }

    /// What has been sprayed, laid on the faces of the object, each face keeping its own as the
    /// object turns. The strokes are laid as a painter lays them, each overlapping the one
    /// before by half: so each paints a band twice as wide as the strokes are apart. The bands
    /// of the strokes done so far are joined where they overlap, as the coat itself is, and
    /// drawn as one even patch with a soft rim, so the paint shows exactly the area covered and
    /// never a grid of seams. The stroke under way adds only the part of its band not covered
    /// already. One colour of paint; the strokes up and down go over the strokes across, so
    /// where both have been the coat is deeper.
    fn paint(&self, picture: &Picture, work: &Work, coat: &Coat, bare: &[Bare]) {
        let (painted, under) = (&coat.done, coat.under);
        let (bottom, top) = (work.board.bottom(), work.board.top());
        for (index, place) in picture.places.iter().enumerate().take(PLACES) {
            // (A face turned away from the camera is behind the object.)
            let middle = work.point(index, place.sheet.across / 2.0, (bottom + top) / 2.0);
            if dot(work.normal(index), sub(self.lens.eye(), middle)) <= 0.0 {
                continue;
            }
            let across = place.sheet.across;
            for (which, road) in place.roads.iter().enumerate() {
                let strokes: Vec<&crate::controller::Stretch> =
                    road.stretches.iter().filter(|s| s.stroke).collect();
                if strokes.is_empty() {
                    continue;
                }
                // Where a stroke runs (along it) and where it sits (across it): rows run across
                // at a height, columns run up at a place across. A stroke runs to the edge of
                // the face or within a turn's room of it, and what it sprays reaches the edge:
                // the paint is laid right up to it, and no further.
                let (ends_lo, ends_hi) = if which == 0 {
                    (0.0, across)
                } else {
                    (bottom, top)
                };
                let span_of = |s: &crate::controller::Stretch, upto: f32| -> (f32, f32, f32) {
                    let start = s.points[0];
                    let end = s.at(upto);
                    let (mut lo, mut hi, sits) = if which == 0 {
                        (start.0.min(end.0), start.0.max(end.0), start.1)
                    } else {
                        (start.1.min(end.1), start.1.max(end.1), start.0)
                    };
                    let done = upto >= s.to;
                    if lo - ends_lo < MEETS_M && (done || lo <= ends_lo + 1e-4) {
                        lo = ends_lo;
                    }
                    if ends_hi - hi < MEETS_M && (done || hi >= ends_hi - 1e-4) {
                        hi = ends_hi;
                    }
                    (lo.max(ends_lo), hi.min(ends_hi), sits)
                };
                let (floor, limit) = if which == 0 {
                    (bottom, top)
                } else {
                    (0.0, across)
                };
                // Half a band: how far apart the strokes are.
                let sits = |s: &crate::controller::Stretch| {
                    if which == 0 {
                        s.points[0].1
                    } else {
                        s.points[0].0
                    }
                };
                // (Strokes far apart, as one coat of few strokes has them, are painted from
                // further off: each band is as wide as the spray is there, a little over
                // half way to the next stroke, and no wider. The picture shows what the
                // spray covers, and the bands meet.)
                let reach = match (strokes.first(), strokes.get(1)) {
                    (Some(a), Some(b)) => {
                        let apart = (sits(b) - sits(a)).abs();
                        apart.clamp(0.004, (apart / 2.0 + 0.006).max(0.04))
                    }
                    // (One stroke alone: what a nozzle held this far off covers.)
                    _ => 0.02,
                };
                let band = |at: f32| ((at - reach).max(floor), (at + reach).min(limit));
                for (so_far, thick, this_time) in [
                    (if under { WHOLE } else { 0.0 }, 0.22, false),
                    (painted[index][which], 0.55, true),
                ] {
                    if so_far <= strokes[0].from {
                        continue;
                    }
                    // The strokes done, their bands joined where they meet.
                    let mut joined: Vec<(f32, f32, f32, f32)> = Vec::new(); // across: lo, hi; along: lo, hi
                    let mut going: Option<(f32, f32, f32)> = None;
                    for s in &strokes {
                        if so_far <= s.from {
                            break;
                        }
                        // A stroke with a stretch left bare in it: what of it was painted, a
                        // piece at a time, each as wide as the strokes are apart.
                        let mut gaps: Vec<(f32, f32)> = bare
                            .iter()
                            .filter(|b| {
                                this_time
                                    && b.place == index
                                    && b.road == which
                                    && b.to > s.from + 0.001
                                    && b.from < s.to - 0.001
                            })
                            .map(|b| (b.from.max(s.from), b.to.min(s.to)))
                            .collect();
                        if !gaps.is_empty() {
                            gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
                            let upto = so_far.min(s.to);
                            let mut from = s.from;
                            let mut pieces: Vec<(f32, f32)> = Vec::new();
                            for (g0, g1) in gaps {
                                if g0.min(upto) > from {
                                    pieces.push((from, g0.min(upto)));
                                }
                                from = from.max(g1);
                            }
                            if upto > from {
                                pieces.push((from, upto));
                            }
                            for (p0, p1) in pieces {
                                if p1 - p0 < 0.002 {
                                    continue;
                                }
                                let (a, b) = (s.at(p0), s.at(p1));
                                let (lo, hi, at) = if which == 0 {
                                    (a.0.min(b.0), a.0.max(b.0), a.1)
                                } else {
                                    (a.1.min(b.1), a.1.max(b.1), a.0)
                                };
                                let half = reach / 2.0;
                                let across = ((at - half).max(floor), (at + half).min(limit));
                                self.patch(work, index, which, (lo, hi), across, thick, [true; 4]);
                            }
                            if so_far < s.to {
                                break;
                            }
                            continue;
                        }
                        let (lo, hi, at) = span_of(s, so_far.min(s.to));
                        if so_far < s.to {
                            going = Some((lo, hi, at));
                            break;
                        }
                        let (b0, b1) = band(at);
                        match joined.last_mut() {
                            Some(last) if b0 <= last.1 + 0.0005 && b1 >= last.0 - 0.0005 => {
                                last.0 = last.0.min(b0);
                                last.1 = last.1.max(b1);
                                last.2 = last.2.min(lo);
                                last.3 = last.3.max(hi);
                            }
                            _ => joined.push((b0, b1, lo, hi)),
                        }
                    }
                    for (b0, b1, lo, hi) in &joined {
                        self.patch(work, index, which, (*lo, *hi), (*b0, *b1), thick, [true; 4]);
                    }
                    // The stroke under way: only what of its band is not painted already.
                    if let Some((lo, hi, at)) = going {
                        let (mut b0, mut b1) = band(at);
                        let mut soft = [true; 4];
                        for (c0, c1, _, _) in &joined {
                            if *c0 <= b0 && *c1 > b0 {
                                b0 = *c1;
                                soft[2] = false;
                            }
                            if *c1 >= b1 && *c0 < b1 {
                                b1 = *c0;
                                soft[3] = false;
                            }
                        }
                        if b1 > b0 + 0.0005 && hi > lo + 0.0005 {
                            self.patch(work, index, which, (lo, hi), (b0, b1), thick, soft);
                        }
                    }
                }
            }
        }
    }

    /// One patch of paint on a face: `along` the way its strokes run and `across` them (for
    /// the strokes across that is metres across the face and metres up; for the strokes up and
    /// down the other way round), so thick, with a rim 2.5 mm soft on the sides `soft` says
    /// (along low, along high, across low, across high).
    #[allow(clippy::too_many_arguments)]
    fn patch(
        &self,
        work: &Work,
        face: usize,
        which: usize,
        along: (f32, f32),
        across: (f32, f32),
        thick: f32,
        soft: [bool; 4],
    ) {
        const RIM: f32 = 0.0025;
        let ink = shade(self.paint_colour(), self.glow(work.normal(face)));
        // Where the patch begins and ends each way, and where its rim ends inside it.
        let steps = |lo: f32, hi: f32| -> Vec<f32> {
            let rim = RIM.min((hi - lo) / 2.0);
            let mut out = vec![lo, lo + rim, hi - rim, hi];
            out.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
            out
        };
        // The face's own directions: u across it, z up.
        let (us, zs, soft_u, soft_z) = if which == 0 {
            (
                steps(along.0, along.1),
                steps(across.0, across.1),
                [soft[0], soft[1]],
                [soft[2], soft[3]],
            )
        } else {
            (
                steps(across.0, across.1),
                steps(along.0, along.1),
                [soft[2], soft[3]],
                [soft[0], soft[1]],
            )
        };
        let weight = |x: f32, lo: f32, hi: f32, soft: [bool; 2]| -> f32 {
            let mut w = 1.0f32;
            if soft[0] {
                w = w.min(((x - lo) / RIM).clamp(0.0, 1.0));
            }
            if soft[1] {
                w = w.min(((hi - x) / RIM).clamp(0.0, 1.0));
            }
            w
        };
        let (u_lo, u_hi) = (us[0], us[us.len() - 1]);
        let (z_lo, z_hi) = (zs[0], zs[zs.len() - 1]);
        let mut mesh = Mesh::default();
        for u in &us {
            for z in &zs {
                let Some(seen) = self.lens.see(work.point(face, *u, *z)) else {
                    return;
                };
                let w = weight(*u, u_lo, u_hi, soft_u) * weight(*z, z_lo, z_hi, soft_z);
                mesh.colored_vertex(seen, coat(ink, thick * w));
            }
        }
        let row = zs.len() as u32;
        for i in 0..us.len() as u32 - 1 {
            for j in 0..row - 1 {
                let (a, b) = (i * row + j, (i + 1) * row + j);
                mesh.add_triangle(a, b, a + 1);
                mesh.add_triangle(a + 1, b, b + 1);
            }
        }
        let depth = self
            .lens
            .depth(work.point(face, (u_lo + u_hi) / 2.0, (z_lo + z_hi) / 2.0));
        self.emit(Shape::mesh(mesh), depth - self.bias.get());
    }

    /// What was painted by hand, square by square, on every face that can be seen; and, while
    /// the tool is in a person's hands, what is still bare of the face that is towards the arm,
    /// tinted so that it can be found.
    fn squares(&self, work: &Work, cover: &Coverage, by_hand: bool) {
        let towards = work.towards();
        for (index, face) in cover.faces.iter().enumerate().take(PLACES) {
            let middle = work.point(index, face.across / 2.0, (face.low + face.high) / 2.0);
            if dot(work.normal(index), sub(self.lens.eye(), middle)) <= 0.0 {
                continue;
            }
            let ink = coat(
                shade(self.paint_colour(), self.glow(work.normal(index))),
                0.6,
            );
            let tint = coat(self.p.accent, 0.34);
            let show_bare = by_hand && index == towards;
            if cover.real {
                // The coat itself, wherever any of it landed.
                let laid = coat(
                    shade(self.paint_colour(), self.glow(work.normal(index))),
                    0.94,
                );
                self.runs(work, index, face, laid, |c| c != 0);
            } else {
                self.runs(work, index, face, ink, |c| c & BY_HAND != 0);
            }
            if show_bare {
                self.runs(work, index, face, tint, |c| c == 0);
            }
        }
    }

    /// The squares of a face that `wanted` picks, each row's runs of them as one rectangle.
    fn runs(
        &self,
        work: &Work,
        index: usize,
        face: &FaceCover,
        colour: Color32,
        wanted: impl Fn(u8) -> bool,
    ) {
        let (du, dz) = (
            face.across / face.nu as f32,
            (face.high - face.low) / face.nz as f32,
        );
        let mut mesh = Mesh::default();
        for row in 0..face.nz {
            let mut column = 0;
            while column < face.nu {
                if !wanted(face.cells[row * face.nu + column]) {
                    column += 1;
                    continue;
                }
                let from = column;
                while column < face.nu && wanted(face.cells[row * face.nu + column]) {
                    column += 1;
                }
                let (u0, u1) = (from as f32 * du, column as f32 * du);
                let (z0, z1) = (face.low + row as f32 * dz, face.low + (row + 1) as f32 * dz);
                let corners = [(u0, z0), (u1, z0), (u1, z1), (u0, z1)]
                    .map(|(u, z)| self.lens.see(work.point(index, u, z)));
                if let [Some(a), Some(b), Some(c), Some(d)] = corners {
                    let k = mesh.vertices.len() as u32;
                    for at in [a, b, c, d] {
                        mesh.colored_vertex(at, colour);
                    }
                    mesh.add_triangle(k, k + 1, k + 2);
                    mesh.add_triangle(k, k + 2, k + 3);
                }
            }
        }
        if mesh.vertices.is_empty() {
            return;
        }
        let depth =
            self.lens
                .depth(work.point(index, face.across / 2.0, (face.low + face.high) / 2.0));
        self.emit(Shape::mesh(mesh), depth - self.bias.get());
    }

    /// The paint: one colour, a warm vermilion that reads as paint on a grey part in either
    /// appearance and is not used for anything else in the picture.
    fn paint_colour(&self) -> Color32 {
        if self.p.dark {
            Color32::from_rgb(0xFF, 0x6B, 0x3D)
        } else {
            Color32::from_rgb(0xF0, 0x5A, 0x28)
        }
    }

    /// The roads the tool takes, quietly, laid on the face that is towards the arm, where
    /// their paint will land (the tool itself goes a little off it): while it sprays, what is
    /// still to come of the road being run. What is done is shown by the paint, not by lines;
    /// and with the spray off the object is plain, as it hangs in the booth.
    fn roads(
        &self,
        picture: &Picture,
        work: &Work,
        painted: &[[f32; 2]; PLACES],
        at: Option<SprayAt>,
    ) {
        // (While the object turns there is no face to lay them on.)
        if (work.facing - work.facing.round()).abs() > 0.02 {
            return;
        }
        let here = at.and_then(|at| at.place);
        let running = at.and_then(|at| at.along).map(|(road, _)| road);
        let index = work.towards();
        let Some(place) = picture.places.get(index) else {
            return;
        };
        if here != Some(index) {
            return;
        }
        // (From behind the object, the face they are on is out of sight.)
        let middle = work.point(index, place.sheet.across / 2.0, work.board.low);
        if dot(work.normal(index), sub(self.lens.eye(), middle)) <= 0.0 {
            return;
        }
        let first = usize::from(place.roads[0].stretches.is_empty());
        for (which, road) in place.roads.iter().enumerate() {
            let wanted = match (at, running) {
                (Some(_), Some(r)) => r == which,
                _ => which == first,
            };
            if !wanted {
                continue;
            }
            for stretch in &road.stretches {
                if at.is_some() && stretch.to <= painted[index][which] {
                    continue;
                }
                let points: Vec<P3> = stretch
                    .points
                    .iter()
                    .map(|pt| work.point(index, pt.0, pt.1))
                    .collect();
                let alpha = if stretch.stroke { 0.3 } else { 0.12 };
                self.path(&points, 1.0, faint(STUDIO.ink, alpha));
            }
        }
    }

    /// A piece of the arm as a solid shaded box from `a` to `b`, `width` across and `thick`
    /// through, lit by the one light; `dark` makes it the darker plastic of a servo. Only the
    /// faces turned towards the camera are drawn, so it reads as a body, not a wireframe.
    fn slab(&self, a: P3, b: P3, width: f32, thick: f32, dark: f32, solid: bool) {
        let shell = self.shell(dark);
        let colour = if solid { shell } else { faint(shell, 0.55) };
        let edge = faint(
            blend(shell, Color32::BLACK, 0.5),
            if solid { 0.8 } else { 0.45 },
        );
        self.cuboid(a, b, width, thick, colour, Some(edge));
    }

    /// A box from `a` to `b`, `width` across and `thick` through, lit as it faces.
    fn cuboid(&self, a: P3, b: P3, width: f32, thick: f32, colour: Color32, edge: Option<Color32>) {
        let axis = sub(b, a);
        if length(axis) < 1e-4 {
            return;
        }
        let axis = unit(axis);
        // Sideways: level if it can be, else any way square to the axis.
        let side = {
            let s = cross(axis, [0.0, 0.0, 1.0]);
            if length(s) > 1e-3 {
                unit(s)
            } else {
                [1.0, 0.0, 0.0]
            }
        };
        let up = unit(cross(side, axis));
        let (w, t) = (width / 2.0, thick / 2.0);
        let corner = |end: P3, i: f32, j: f32| add(end, add(mul(side, i * w), mul(up, j * t)));
        let eight = [
            corner(a, -1.0, -1.0),
            corner(a, 1.0, -1.0),
            corner(a, 1.0, 1.0),
            corner(a, -1.0, 1.0),
            corner(b, -1.0, -1.0),
            corner(b, 1.0, -1.0),
            corner(b, 1.0, 1.0),
            corner(b, -1.0, 1.0),
        ];
        // Each face: its corners, round, and its outward normal.
        let faces: [([usize; 4], P3); 6] = [
            ([0, 1, 2, 3], mul(axis, -1.0)),
            ([5, 4, 7, 6], axis),
            ([0, 4, 5, 1], mul(up, -1.0)),
            ([3, 2, 6, 7], up),
            ([0, 3, 7, 4], mul(side, -1.0)),
            ([1, 5, 6, 2], side),
        ];
        for (quad, normal) in faces {
            let corners: Vec<P3> = quad.iter().map(|k| eight[*k]).collect();
            self.face(&corners, normal, colour, edge);
        }
    }

    /// The arm's plastic: a light grey, darker where `dark` says a servo sits.
    fn shell(&self, dark: f32) -> Color32 {
        blend(ARM_SHELL, ARM_SERVO, dark)
    }

    /// How lit a face with this outward normal is. The cell is in a bright, even light, with
    /// soft shadows, so white stays white; the arm is shaded hard, as it always was.
    fn glow(&self, normal: P3) -> f32 {
        let towards = dot(normal, LIGHT).max(0.0);
        if self.stark.get() {
            return 0.3 + 0.7 * towards;
        }
        let above = normal[2].max(0.0);
        (0.6 + 0.32 * towards + 0.08 * above).min(1.0)
    }

    /// The base: a shaded drum on the top of the pedestal, its top marked with the way it is
    /// turned.
    fn drum(&self, arm: &Arm) {
        use std::f32::consts::TAU;
        let foot = arm.joints[0];
        let at =
            |a: f32, z: f32| -> P3 { [foot[0] + DRUM_R * a.cos(), foot[1] + DRUM_R * a.sin(), z] };
        let shell = self.shell(0.2);
        let shell = if arm.answering {
            shell
        } else {
            faint(shell, 0.55)
        };
        const N: usize = 24;
        for k in 0..N {
            let (a0, a1) = (TAU * k as f32 / N as f32, TAU * (k + 1) as f32 / N as f32);
            let mid = (a0 + a1) / 2.0;
            self.face(
                &[
                    at(a0, 0.0),
                    at(a1, 0.0),
                    at(a1, DRUM_TALL),
                    at(a0, DRUM_TALL),
                ],
                [mid.cos(), mid.sin(), 0.0],
                shell,
                None,
            );
        }
        let rim: Vec<P3> = (0..N)
            .map(|k| at(TAU * k as f32 / N as f32, DRUM_TALL))
            .collect();
        self.face(&rim, [0.0, 0.0, 1.0], shell, Some(faint(ARM_EDGE_OFF, 0.5)));
        let turned = -arm.base_deg.to_radians();
        self.bias.set(0.03);
        self.line(
            [foot[0], foot[1], DRUM_TALL + 0.001],
            [
                foot[0] + DRUM_R * turned.cos(),
                foot[1] + DRUM_R * turned.sin(),
                DRUM_TALL + 0.001,
            ],
            1.5,
            self.p.green,
        );
        self.bias.set(0.0);
    }

    /// The hand: its body, and two flat jaws, so that the turn of the wrist shows. The fixed jaw
    /// runs out to the tool's tip; the other is hinged where the body ends and stands as far off
    /// it as the gripper is open.
    fn hand_part(&self, arm: &Arm) {
        let edge = if arm.answering {
            ARM_EDGE
        } else {
            ARM_EDGE_OFF
        };
        let [_, _, _, wrist, tip] = arm.joints;
        let (tool, across, opens) = arm.hand();
        let reach = length(sub(tip, wrist));
        let root = add(wrist, mul(tool, reach * 0.56));
        self.slab(wrist, root, 0.024, 0.026, 0.3, arm.answering);
        let shell = self.shell(0.35);
        let jaw = |from: P3, to: P3, colour: Color32| {
            let outline = [
                add(from, mul(across, 0.011)),
                add(to, mul(across, 0.005)),
                add(to, mul(across, -0.005)),
                add(from, mul(across, -0.011)),
            ];
            let seen: Vec<Pos2> = outline.iter().filter_map(|c| self.lens.see(*c)).collect();
            if seen.len() == 4 {
                let fill = if arm.answering {
                    shell
                } else {
                    faint(shell, 0.55)
                };
                let depth = self.lens.depth(between(from, to, 0.5)) - 0.004;
                // (Seen edge on, a jaw gets no outline, and all but exactly edge on it is a
                // line: see `face`.)
                if thickness(&seen) < 1.0 {
                    self.emit(
                        Shape::line_segment([seen[0], seen[1]], Stroke::new(1.0_f32, fill)),
                        depth,
                    );
                    return;
                }
                let stroke = if thickness(&seen) < 2.5 {
                    Stroke::new(1.0_f32, fill)
                } else {
                    Stroke::new(1.0_f32, faint(colour, 0.8))
                };
                self.emit(Shape::convex_polygon(seen, fill, stroke), depth);
            }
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

    /// One piece of the arm, whichever it is.
    fn part(&self, part: &Part, arm: &Arm) {
        match part {
            Part::Slab {
                a,
                b,
                width,
                thick,
                dark,
                joint,
            } => {
                self.slab(*a, *b, *width, *thick, *dark, arm.answering);
                if *joint {
                    self.knuckle(
                        between(*a, *b, 0.5),
                        0.011,
                        if arm.answering {
                            ARM_RING
                        } else {
                            ARM_EDGE_OFF
                        },
                    );
                }
            }
            Part::Drum => self.drum(arm),
            Part::Hand => self.hand_part(arm),
        }
    }

    /// A round piece from `a` to `b` of radius `r`, lit as its sides face, with its two ends
    /// filled in `cap` (or its own colour).
    fn cylinder(&self, a: P3, b: P3, r: f32, colour: Color32, cap: Option<Color32>) {
        use std::f32::consts::TAU;
        let axis = sub(b, a);
        if length(axis) < 1e-5 {
            return;
        }
        let axis = unit(axis);
        let u = {
            let s = cross(axis, [0.0, 0.0, 1.0]);
            if length(s) > 1e-3 {
                unit(s)
            } else {
                [1.0, 0.0, 0.0]
            }
        };
        let v = cross(axis, u);
        const N: usize = 16;
        let round = |end: P3, k: usize| {
            let t = TAU * k as f32 / N as f32;
            add(end, add(mul(u, r * t.cos()), mul(v, r * t.sin())))
        };
        for k in 0..N {
            let t = TAU * (k as f32 + 0.5) / N as f32;
            let normal = add(mul(u, t.cos()), mul(v, t.sin()));
            self.face(
                &[round(a, k), round(a, k + 1), round(b, k + 1), round(b, k)],
                normal,
                colour,
                None,
            );
        }
        let ends = cap.unwrap_or(colour);
        let rim = |end: P3| -> Vec<P3> { (0..N).map(|k| round(end, k)).collect() };
        self.face(
            &rim(a),
            mul(axis, -1.0),
            ends,
            Some(blend(ends, Color32::BLACK, 0.3)),
        );
        self.face(&rim(b), axis, ends, Some(blend(ends, Color32::BLACK, 0.3)));
    }

    /// The pose the plan asks for, as a faint second arm over the solid one.
    fn ghost(&self, picture: &Picture, mark: P3) {
        let Some(pose) = picture.geometry.pose(mark) else {
            return;
        };
        let bones = skeleton(picture.geometry.angles(pose));
        for pair in bones.windows(2) {
            self.line(pair[0], pair[1], 1.3, faint(self.p.accent, 0.5));
        }
        for at in &bones[1..4] {
            if let Some(seen) = self.lens.see(*at) {
                self.painter.circle_stroke(
                    seen,
                    3.0,
                    Stroke::new(1.0_f32, faint(self.p.accent, 0.5)),
                );
            }
        }
    }

    /// Where the tool's tip has really been, fading as it ages.
    fn ribbon(&self, trail: &VecDeque<(Instant, P3, f32)>, now: Instant) {
        if trail.len() < 2 {
            return;
        }
        // Points are only kept while the tool is on a road, so a hole in time or a leap in
        // space is the tool travelling between roads or places: the ribbon is cut there, never
        // drawn across. (Drawn across, every move showed up as a great false sweep through the
        // picture.)
        let mut strands: Vec<Vec<(Instant, P3, f32)>> = Vec::new();
        let mut strand: Vec<(Instant, P3, f32)> = Vec::new();
        for point in trail.iter().copied() {
            if let Some(last) = strand.last() {
                if point.0.saturating_duration_since(last.0).as_secs_f32() > 0.3
                    || length(sub(point.1, last.1)) > 0.03
                {
                    strands.push(std::mem::take(&mut strand));
                }
            }
            strand.push(point);
        }
        strands.push(strand);
        for mut points in strands {
            if points.len() < 2 {
                continue;
            }
            // The readings are quantised to the servos' counts, half a millimetre or so at the
            // tip: drawn raw that is a sawtooth the arm never made, so the LINE is blended hard
            // (six passes of 1-2-1, a couple of millimetres' reach) until it is as straight as
            // the motion was, and how far the tool really was from its mark is said by COLOUR
            // instead, with the same bounds as the line from tip to mark: green within 5 mm,
            // yellow within 12, red beyond. Straightness in the shape, precision in the hue.
            for _ in 0..6 {
                let was = points.clone();
                for k in 1..was.len() - 1 {
                    points[k].1 = add(
                        mul(was[k].1, 0.5),
                        add(mul(was[k - 1].1, 0.25), mul(was[k + 1].1, 0.25)),
                    );
                    if was[k].2.is_finite() && was[k - 1].2.is_finite() && was[k + 1].2.is_finite()
                    {
                        points[k].2 = 0.5 * was[k].2 + 0.25 * was[k - 1].2 + 0.25 * was[k + 1].2;
                    }
                }
            }
            for pair in points.windows(2) {
                let age = now.saturating_duration_since(pair[1].0).as_secs_f32();
                let left = (1.0 - age / RIBBON_S).clamp(0.0, 1.0);
                if left <= 0.02 {
                    continue;
                }
                let off = pair[1].2;
                let colour = if !off.is_finite() {
                    STUDIO.ink
                } else if off < 0.005 {
                    self.p.green
                } else if off < 0.012 {
                    self.p.yellow
                } else {
                    self.p.red
                };
                self.line(
                    pair[0].1,
                    pair[1].1,
                    0.8 + 1.2 * left,
                    faint(colour, 0.45 * left),
                );
            }
        }
    }

    /// A joint's ring: a dark disc with a coloured rim and hub.
    fn knuckle(&self, at: P3, radius: f32, edge: Color32) {
        if let Some(seen) = self.lens.see(at) {
            let depth = self.lens.depth(at);
            let r = self.lens.points(radius, depth).max(2.5);
            // (Laid over the block it sits on, which is as near as it is.)
            let over = depth - 0.03;
            self.emit(Shape::circle_filled(seen, r, ARM_RING_FILL), over);
            self.emit(
                Shape::circle_stroke(seen, r, Stroke::new(1.3_f32, edge)),
                over,
            );
            self.emit(Shape::circle_filled(seen, (r * 0.3).max(1.0), edge), over);
        }
    }

    /// The spray itself: a cone out of the tool the way the tool points, as far as the skin of
    /// the thing if it meets it, with drops flying down it; the stretch of road just behind the
    /// tool and just ahead of it, bright, with an arrowhead the way it is going; and a ring where
    /// the tool is asked to be at this moment. Gives that last point back.
    fn spray(
        &self,
        picture: &Picture,
        work: &Work,
        arm: &Arm,
        at: SprayAt,
        time: f64,
    ) -> Option<P3> {
        let place = picture.places.get(at.place?)?;
        if at.by_hand {
            // In a person's hands: where the tool is asked to be, as a ring; and the spray
            // itself while the paint is on.
            let mark = place.sheet.point(at.hand?);
            let face = work.towards();
            let middle = work.point(face, place.sheet.across / 2.0, mark[2]);
            if dot(work.normal(face), sub(self.lens.eye(), middle)) <= 0.0 {
                return None;
            }
            if let Some(seen) = self.lens.see(mark) {
                self.painter
                    .circle_stroke(seen, 6.0, Stroke::new(1.5_f32, self.p.accent));
            }
            if at.paint && !at.waiting {
                self.cone(work, arm, time);
            }
            return None;
        }
        let (which, along) = at.along?;
        let road = place.roads.get(which)?;
        let on_road = |along: f32| -> Option<P3> { road.at(along).map(|pt| place.sheet.point(pt)) };
        let mark = on_road(along)?;
        // (From behind the object all of this is on the far side of it, out of sight. Drawn
        // all the same, it looked as if the back were being sprayed.)
        let face = work.towards();
        let middle = work.point(face, place.sheet.across / 2.0, mark[2]);
        if dot(work.normal(face), sub(self.lens.eye(), middle)) <= 0.0 {
            return Some(mark);
        }
        // Ahead of it, bright. (Behind it, the ribbon of where the tip has really been.)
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
        // When the arm falls behind its mark: the pose the plan asks for at this moment, as a
        // faint second arm the solid one is pulling away from — lag made visible — and a line
        // from the tool's tip to its mark, green while it keeps within a few millimetres.
        let tip = arm.joints[4];
        let off = length(sub(mark, tip));
        if off > 0.004 {
            self.ghost(picture, mark);
        }
        if off > 0.002 {
            let colour = if off < 0.005 {
                self.p.green
            } else if off < 0.012 {
                self.p.yellow
            } else {
                self.p.red
            };
            self.line(tip, mark, 1.5, faint(colour, 0.9));
        }
        // (On hold, or waiting for a joint: the mark is there, and nothing is being sprayed.)
        if at.waiting {
            return Some(mark);
        }
        self.cone(work, arm, time);
        Some(mark)
    }

    /// The spray itself: the cone from the tip of the tool as the servos have it, where it
    /// lands on the object, and the drops.
    fn cone(&self, work: &Work, arm: &Arm, time: f64) {
        let tip = arm.joints[4];
        let (tool, across, opens) = arm.hand();
        let meets = work.hit(tip, tool).filter(|s| *s < 0.25);
        let throw = meets.unwrap_or(THROW_M);
        let wide = throw * CONE_DEG.to_radians().tan() + 0.003;
        let end = add(tip, mul(tool, throw));
        let rim: Vec<P3> = (0..=20)
            .map(|k| {
                let (sin, cos) = (std::f32::consts::TAU * k as f32 / 20.0).sin_cos();
                add(end, add(mul(across, wide * cos), mul(opens, wide * sin)))
            })
            .collect();
        let mist = blend(self.paint_colour(), Color32::WHITE, 0.45);
        if let Some(apex) = self.lens.see(tip) {
            let seen: Vec<Pos2> = rim.iter().filter_map(|c| self.lens.see(*c)).collect();
            if seen.len() == rim.len() {
                let mut mesh = Mesh::default();
                mesh.colored_vertex(apex, faint(mist, 0.4));
                for at in &seen {
                    mesh.colored_vertex(*at, faint(mist, if meets.is_some() { 0.10 } else { 0.0 }));
                }
                for k in 1..seen.len() as u32 {
                    mesh.add_triangle(0, k, k + 1);
                }
                self.painter.add(Shape::mesh(mesh));
            }
        }
        // Where the spray lands on the skin: each line down the rim of the cone carried on to
        // the skin itself, so the patch stretches where the spray strikes at a slant.
        if meets.is_some() {
            let mut hits: Vec<Pos2> = Vec::new();
            for point in rim.iter().take(20) {
                let dir = unit(sub(*point, tip));
                let Some(s) = work.hit(tip, dir).filter(|s| *s < 0.3) else {
                    continue;
                };
                let lands = add(tip, mul(dir, s));
                if let Some(seen) = self.lens.see(lands) {
                    hits.push(seen);
                }
            }
            if hits.len() >= 15 {
                let middle =
                    hits.iter().fold(Vec2::ZERO, |acc, h| acc + h.to_vec2()) / hits.len() as f32;
                let mut mesh = Mesh::default();
                mesh.colored_vertex(middle.to_pos2(), faint(mist, 0.3));
                for h in &hits {
                    mesh.colored_vertex(*h, faint(mist, 0.08));
                }
                let n = hits.len() as u32;
                for k in 1..n {
                    mesh.add_triangle(0, k, k + 1);
                }
                mesh.add_triangle(0, n, 1);
                self.painter.add(Shape::mesh(mesh));
                self.painter.add(Shape::closed_line(
                    hits,
                    Stroke::new(1.0_f32, faint(mist, 0.55)),
                ));
            }
        }
        // Drops: each on its own line down the cone, over and over.
        for n in 0..18u32 {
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
                    .circle_filled(seen, 0.9 + 0.6 * gone, faint(mist, 0.7 * fade));
            }
        }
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
        let at = |coat, place: Option<usize>, along| {
            Some(SprayAt {
                coat,
                place,
                along,
                waiting: false,
                facing: place.unwrap_or(0) as f32,
                turning: false,
                wants_turn: false,
                moving: false,
                moved: 0.0,
                off: None,
                by_hand: false,
                paint: false,
                hand: None,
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
        // A new spray starts the object that is in the booth from nothing.
        scene.keep_up(at(1, Some(0), Some((0, 0.05))));
        assert_eq!(
            (
                scene.painted(0, 0),
                scene.painted(1, 1),
                scene.objects[0].under
            ),
            (0.05, 0.0, false)
        );
    }

    #[test]
    fn the_paint_is_laid_where_the_arms_spray_fell_and_nowhere_else() {
        let mut scene = Scene::default();
        let at = |coat: u32, along: Option<f32>, off_mm: f32| {
            Some(SprayAt {
                coat,
                place: Some(0),
                along: along.map(|a| (0, a)),
                waiting: false,
                facing: 0.0,
                turning: false,
                wants_turn: false,
                moving: false,
                moved: (coat - 1) as f32,
                off: along.map(|_| off_mm / 1000.0),
                by_hand: false,
                paint: false,
                hand: None,
            })
        };
        let near = |a: &[(f32, f32)], b: &[(f32, f32)]| {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(x, y)| (x.0 - y.0).abs() < 1e-5 && (x.1 - y.1).abs() < 1e-5)
        };
        // The tool on its mark: painted, nothing left bare.
        scene.keep_up(at(1, Some(0.02), 2.0));
        scene.keep_up(at(1, Some(0.05), 3.0));
        assert!(scene.bare_on(0, 0).is_empty());
        // The plan goes on while the tool is further from its mark than the cone reaches:
        // that much is bare, up to where the tool is on its mark again.
        scene.keep_up(at(1, Some(0.08), 30.0));
        scene.keep_up(at(1, Some(0.10), 3.0));
        scene.keep_up(at(1, Some(0.12), 3.0));
        assert!(
            near(&scene.bare_on(0, 0), &[(0.05, 0.10)]),
            "{:?}",
            scene.bare_on(0, 0)
        );
        // A pass left out (the arm goes off the road and comes back to it further on): bare.
        scene.keep_up(at(1, None, 0.0));
        scene.keep_up(at(1, Some(0.20), 2.0));
        scene.keep_up(at(1, Some(0.22), 2.0));
        assert!(
            near(&scene.bare_on(0, 0), &[(0.05, 0.10), (0.12, 0.20)]),
            "{:?}",
            scene.bare_on(0, 0)
        );
        // The furthest the plan has been is still the furthest it has been.
        assert_eq!(scene.painted(0, 0), 0.22);
        // A pass taken up again and gone over with the spray on it: bare no longer.
        scene.keep_up(at(1, None, 0.0));
        scene.keep_up(at(1, Some(0.04), 2.0));
        scene.keep_up(at(1, Some(0.11), 2.0));
        assert!(
            near(&scene.bare_on(0, 0), &[(0.12, 0.20)]),
            "{:?}",
            scene.bare_on(0, 0)
        );
        // Held under the stop where it is, then on from there: nothing bare for that.
        let held = |along: f32| {
            let mut s = at(1, Some(along), 1.0).unwrap();
            s.waiting = true;
            Some(s)
        };
        scene.keep_up(at(1, Some(0.12), 2.0));
        scene.keep_up(at(1, None, 0.0));
        scene.keep_up(at(1, Some(0.20), 2.0));
        scene.keep_up(at(1, Some(0.24), 2.0));
        scene.keep_up(held(0.24));
        scene.keep_up(at(1, Some(0.24), 2.0));
        scene.keep_up(at(1, Some(0.26), 2.0));
        assert!(
            near(&scene.bare_on(0, 0), &[(0.12, 0.20)]),
            "{:?}",
            scene.bare_on(0, 0)
        );
        // The next object is another object.
        scene.keep_up(at(2, Some(0.01), 2.0));
        assert!(scene.bare_on(0, 0).is_empty());
        assert_eq!(scene.bare.len(), 1, "the first object keeps what it is");
    }

    #[test]
    fn five_objects_go_round_on_the_conveyor_and_each_keeps_what_was_painted_on_it() {
        let mut scene = Scene::default();
        let at = |coat: u32, place: Option<usize>, along, share: Option<f32>| {
            Some(SprayAt {
                coat,
                place,
                along,
                waiting: false,
                facing: place.unwrap_or(0) as f32,
                turning: false,
                wants_turn: false,
                moving: share.is_some(),
                moved: (coat - 1) as f32 + share.unwrap_or(0.0),
                off: None,
                by_hand: false,
                paint: false,
                hand: None,
            })
        };
        // The first object, part painted; then the conveyor takes it away: it is done, all
        // of it, and the picture has the conveyor as far on as the spray says it is.
        scene.keep_up(at(1, Some(0), Some((0, 0.07)), None));
        assert_eq!((scene.current, scene.in_booth()), (0, 0));
        scene.keep_up(at(1, None, None, Some(0.4)));
        assert_eq!(scene.objects[0].done, [[WHOLE; 2]; PLACES]);
        assert!((scene.moved - 0.4).abs() < 1e-6);
        // Nothing is in front of the arm while it moves: no object is within reach of it.
        assert_eq!(scene.in_booth(), 0);
        scene.keep_up(at(1, None, None, Some(0.8)));
        assert_eq!(scene.in_booth(), 1);
        // The second object comes in bare, and the first keeps its paint as it is carried on.
        scene.keep_up(at(2, Some(0), Some((0, 0.03)), None));
        assert_eq!(scene.current, 1);
        assert_eq!((scene.painted(0, 0), scene.objects[1].under), (0.03, false));
        assert_eq!(scene.objects[0].done, [[WHOLE; 2]; PLACES]);
        // Round the whole loop: the sixth to be painted is the first again, with its coat on.
        for coat in 2..=5 {
            scene.keep_up(at(coat, Some(3), Some((1, 0.01)), None));
            scene.keep_up(at(coat, None, None, Some(0.5)));
        }
        scene.keep_up(at(6, Some(0), Some((0, 0.02)), None));
        assert_eq!(scene.current, 0);
        assert_eq!((scene.painted(0, 0), scene.objects[0].under), (0.02, true));
        // Switched off on the way out: the conveyor stands with an object in the booth, and
        // the next spray begins on that one, from nothing; the others keep theirs.
        scene.keep_up(at(6, None, None, Some(0.7)));
        scene.keep_up(None);
        assert_eq!((scene.carried, scene.in_booth()), (6.0, 1));
        scene.keep_up(at(1, Some(0), Some((0, 0.04)), None));
        assert_eq!(scene.current, 1);
        assert_eq!((scene.painted(0, 0), scene.objects[1].under), (0.04, false));
        assert_eq!(scene.objects[2].done, [[WHOLE; 2]; PLACES]);
    }

    #[test]
    fn the_conveyor_is_a_closed_loop_and_what_hangs_on_it_hangs_flat_to_the_rail() {
        let board = Board {
            centre: 0.385,
            wide: 0.05,
            thick: 0.012,
            standoff: 0.06,
            low: 0.08,
            high: 0.29,
        };
        let booth = Booth::around(&board);
        let line = Line::of(&booth);
        // In the booth it is where the spray hangs it, turned no way.
        let (at, heading) = line.at(0.0);
        assert!((at.0 - board.centre).abs() < 1e-6 && at.1.abs() < 1e-6 && heading.abs() < 1e-6);
        // What is yet to come is to the arm's left; what is done goes off to its right.
        assert!(line.at(0.2).0 .1 > 0.0 && line.at(-0.2).0 .1 < 0.0);
        // Round the loop without a jump anywhere, and back where it began.
        let steps = 2000;
        let step = line.long() / steps as f32;
        for n in 0..steps {
            let (a, ha) = line.at(n as f32 * step);
            let (b, hb) = line.at((n + 1) as f32 * step);
            let gone = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
            assert!((gone - step).abs() < step * 0.02, "{n}: {gone} for {step}");
            let turned = (hb - ha + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            assert!(turned.abs() < 0.02, "{n}: turned {turned}");
        }
        // Five on it, evenly: each clear of the booth's sides when one is in the middle, and
        // far enough from the next that they never touch on the bends.
        let pitch = line.long() / LINE_OBJECTS as f32;
        assert!(pitch > booth.left.max(booth.right) + board.wide, "{pitch}");
        // The back run is behind the booth's back wall.
        assert!(line.x + line.deep > booth.back + WALL_M + board.wide / 2.0);
        // An object carried along turns with the rail: on the back run its front faces away.
        let (at, heading) = line.at(line.long() / 2.0);
        let work = Work {
            at,
            heading,
            ..Work::in_booth(board, 0.0, true)
        };
        assert!(
            (work.normal(0)[0] - 1.0).abs() < 1e-4,
            "{:?}",
            work.normal(0)
        );
        assert!(
            (work.point(0, board.wide / 2.0, 0.2)[0] - (at.0 + board.thick / 2.0)).abs() < 1e-4
        );
    }

    #[test]
    fn the_object_turns_a_quarter_at_a_time_and_each_face_comes_square_to_the_arm() {
        let board = Board {
            centre: 0.385,
            wide: 0.09,
            thick: 0.012,
            standoff: 0.06,
            low: 0.11,
            high: 0.26,
        };
        let near = |a: P3, b: P3| length(sub(a, b)) < 1e-5;
        for clockwise in [true, false] {
            // Whichever face has come round is square to the arm, its left edge on the arm's
            // left, exactly where the spray lays that face's strokes: straight in front of
            // the tool's plane, as far off it as the tool is held.
            for face in 0..PLACES {
                let work = Work::in_booth(board, face as f32, clockwise);
                assert_eq!(work.towards(), face);
                assert!(near(work.normal(face), [-1.0, 0.0, 0.0]), "{face}");
                let across = board.across(face);
                for (u, z) in [
                    (across * 0.02, 0.1),
                    (across * 0.98, 0.2),
                    (across / 3.0, 0.15),
                ] {
                    let tool = [board.plane(face), across / 2.0 - u, z];
                    let off = board.face(face) - board.plane(face);
                    assert!((off - 0.06).abs() < 1e-6);
                    let lands = add(tool, [off, 0.0, 0.0]);
                    assert!(near(work.point(face, u, z), lands), "{face} {u}");
                    // And the spray, straight ahead from there, meets it that far off.
                    let met = work.hit(tool, [1.0, 0.0, 0.0]).unwrap();
                    assert!((met - off).abs() < 1e-5, "{met}");
                }
                // Beside it, above it and below it the spray meets nothing.
                let tool = [board.plane(face), 0.0, 0.18];
                assert!(work
                    .hit([tool[0], across / 2.0 + 0.01, 0.18], [1.0, 0.0, 0.0])
                    .is_none());
                assert!(work
                    .hit([tool[0], 0.0, board.top() + 0.01], [1.0, 0.0, 0.0])
                    .is_none());
                assert!(work
                    .hit([tool[0], 0.0, board.bottom() - 0.01], [1.0, 0.0, 0.0])
                    .is_none());
            }
            // After the first quarter turn the front has swung to one side: turning clockwise
            // (seen from above) to the arm's left, anticlockwise to its right. So the side
            // that comes round first, the one called the left side, is the one that was on
            // the arm's right when it turns clockwise: the object's own left.
            let work = Work::in_booth(board, 1.0, clockwise);
            let side = if clockwise { 1.0 } else { -1.0 };
            assert!(near(work.normal(0), [0.0, side, 0.0]), "{clockwise}");
            assert!(near(work.normal(2), [0.0, -side, 0.0]));
            assert!(near(work.normal(3), [1.0, 0.0, 0.0]));
            // Half way through a turn it is corner on, and its corner is nearer the arm than
            // either face was: but never as near as where the tool waits.
            let work = Work::in_booth(board, 0.5, clockwise);
            let corner = (0..PLACES)
                .map(|face| work.point(face, 0.0, 0.2)[0])
                .fold(f32::MAX, f32::min);
            assert!(corner < board.face(1) + 0.01 && corner > board.clear()[0] + 0.03);
        }
    }

    #[test]
    fn the_picture_turns_the_object_as_the_spray_says_and_by_its_button_when_the_spray_is_off() {
        let mut scene = Scene::default();
        let at = |place: Option<usize>, facing: f32, turning: bool| {
            Some(SprayAt {
                coat: 1,
                place,
                along: None,
                waiting: false,
                facing,
                turning,
                wants_turn: false,
                moving: false,
                moved: 0.0,
                off: None,
                by_hand: false,
                paint: false,
                hand: None,
            })
        };
        // With the spray off, the button shows the next face, and round to the front again.
        assert_eq!(scene.shown_face(), 0);
        scene.turn_object();
        assert_eq!(scene.shown_face(), 1);
        for _ in 0..3 {
            scene.turn_object();
        }
        assert_eq!(scene.shown_face(), 0);
        // With the spray on, the object is where the spray has it, and the button does nothing.
        scene.keep_up(at(Some(0), 0.0, false));
        scene.turn_object();
        assert_eq!((scene.facing, scene.shown_face()), (0.0, 0));
        // While it turns after the front, the front is done, whether it was watched or not;
        // and the paint stays on it as the next face comes round.
        scene.keep_up(at(None, 0.4, true));
        assert_eq!(scene.facing, 0.4);
        assert_eq!((scene.painted(0, 0), scene.painted(0, 1)), (WHOLE, WHOLE));
        assert_eq!(scene.painted(1, 1), 0.0);
        scene.keep_up(at(Some(1), 1.0, false));
        assert_eq!((scene.facing, scene.shown_face()), (1.0, 1));
        scene.keep_up(at(None, 3.7, true));
        assert_eq!(scene.painted(3, 1), WHOLE);
        // Switched off part of the way round, the object stays as it was left.
        scene.keep_up(at(None, 2.0, false));
        scene.keep_up(None);
        assert_eq!(scene.shown_face(), 2);
        scene.turn_object();
        assert_eq!(scene.shown_face(), 3);
    }

    #[test]
    fn the_picture_is_drawn_between_two_real_samples_and_the_arm_and_the_mark_keep_pace() {
        let at = |road, along| {
            Some(SprayAt {
                coat: 1,
                place: Some(0),
                along: Some((road, along)),
                waiting: false,
                facing: 0.0,
                turning: false,
                wants_turn: false,
                moving: false,
                moved: 0.0,
                off: None,
                by_hand: false,
                paint: false,
                hand: None,
            })
        };
        let first = Instant::now();
        let tick = std::time::Duration::from_millis(10);
        let mut scene = Scene::default();
        let readings = [|_: u8| Some(1000), |_: u8| Some(1012), |_: u8| Some(1024)];
        let marks = [0.100, 0.1025, 0.105];
        for (k, (reading, mark)) in readings.iter().zip(marks).enumerate() {
            let live = Live {
                position: reading,
                at: at(0, mark),
                stamp: Some(first + tick * k as u32),
                cover: None,
                lidar: None,
            };
            // (The same sample handed in twice, as it is when a frame comes before the next
            // one, counts once.)
            scene.take_in(&[1, 2], &live);
            scene.take_in(&[1, 2], &live);
        }
        assert_eq!(scene.samples.len(), 3);
        let last = Live {
            position: &readings[2],
            at: at(0, 0.105),
            stamp: Some(first + tick * 2),
            cover: None,
            lidar: None,
        };
        // A frame drawn `SHOWN_LATE` after the moment half way between the first two samples
        // shows that moment: the arm half way between its readings, the mark half way along.
        let (positions, mark) = scene.present(&[1, 2], &last, first + tick / 2 + SHOWN_LATE);
        assert_eq!(positions, vec![(1, 1006.0), (2, 1006.0)]);
        let (_, along) = mark.unwrap().along.unwrap();
        assert!((along - 0.10125).abs() < 1e-6, "{along}");
        // The moment of a sample is exactly that sample.
        let (positions, mark) = scene.present(&[1, 2], &last, first + tick + SHOWN_LATE);
        assert_eq!(positions[0], (1, 1012.0));
        assert_eq!(mark.unwrap().along, Some((0, 0.1025)));
        // Nothing is ever made up past the last sample: if the samples stop, it stands there.
        let (positions, mark) = scene.present(&[1, 2], &last, first + tick * 2 + SHOWN_LATE * 4);
        assert_eq!(positions[0], (1, 1024.0));
        assert_eq!(mark.unwrap().along, Some((0, 0.105)));
        // Across a change of road the mark does not slide from one road to the other.
        let other = Live {
            position: &readings[2],
            at: at(1, 0.0),
            stamp: Some(first + tick * 3),
            cover: None,
            lidar: None,
        };
        scene.take_in(&[1, 2], &other);
        let (_, mark) = scene.present(&[1, 2], &other, first + tick * 2 + tick / 4 + SHOWN_LATE);
        assert_eq!(mark.unwrap().along, Some((0, 0.105)));
        let (_, mark) = scene.present(&[1, 2], &other, first + tick * 3 - tick / 4 + SHOWN_LATE);
        assert_eq!(mark.unwrap().along, Some((1, 0.0)));
    }
}
