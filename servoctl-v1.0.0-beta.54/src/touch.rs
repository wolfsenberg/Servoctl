// (Part of the spray: see `spray.rs`, which includes this file.)
//
// **How much of the object is painted, and painting what is not by hand.**
//
// Every face of the object is kept as a grid of small squares. Paint lands on a square when
// the spray is open over it: on a stroke of the program, wherever the tool's mark goes while
// the tool itself is with its mark; by hand, wherever the tool really is (by what the servos
// read) while the gripper is open. The spray's footprint on a face is just wide enough that
// the strokes laid out for that face, all of them painted, leave no square of it bare: so a
// face the program has gone over as planned reads 100%, and one it could not (a pass left
// out, the tool off its mark) reads less, and shows where.
//
// By hand: the program's strokes wait, and a person takes the tool over the face that is
// towards the arm with the arrow keys, opening and shutting the paint with a key or a button.
// The tool stays on the plane it paints from and within the face. The object can be turned a
// quarter of the way round to bring another face to the arm. Switched off again, the object is
// turned back to where the program had it, and the program takes up at the pass it was on.

/// The tool's tip within this of its mark is spraying where it should (metres): what a cone
/// of fifteen degrees either way covers from as far off the face as the tool is held.
/// Further off, the stretch is left bare.
pub const COVERS_M: f32 = 0.016;
/// The side of a square of the grid (metres).
const CELL_M: f32 = 0.0025;
/// How a square was painted.
pub const BY_PROGRAM: u8 = 1;
pub const BY_HAND: u8 = 2;
/// How fast the tool is taken over the face by the keys, and with Shift held (metres a second).
const HAND_M_S: f32 = 0.05;
const HAND_SLOW_M_S: f32 = 0.015;
/// A face counts as painted all over from this share of it.
pub const ALL_OVER: f32 = 0.995;

/// A stroke over a face: from where to where (metres across, metres up).
pub(crate) type Stroke2 = ((f32, f32), (f32, f32));

/// One face of the object as a grid: `cells[row * nu + column]`, rows from the bottom,
/// columns from the left edge as the arm sees it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct FaceCover {
    pub across: f32,
    pub low: f32,
    pub high: f32,
    pub nu: usize,
    pub nz: usize,
    /// How far from the middle of the spray paint lands (metres).
    pub reach: f32,
    pub cells: Vec<u8>,
    /// For how many ticks the spray has stood over each square: the film of paint on it.
    pub film: Vec<u16>,
}

impl FaceCover {
    pub(crate) fn new(across: f32, low: f32, high: f32, strokes: &[Stroke2]) -> FaceCover {
        let nu = ((across / CELL_M).ceil() as usize).max(1);
        let nz = (((high - low) / CELL_M).ceil() as usize).max(1);
        let mut face = FaceCover {
            across,
            low,
            high,
            nu,
            nz,
            reach: 0.0,
            cells: vec![0; nu * nz],
            film: vec![0; nu * nz],
        };
        // The footprint: as far as the square furthest from every stroke is from the nearest.
        let mut furthest = 0.0f32;
        for k in 0..nu * nz {
            let p = face.centre(k);
            let nearest = strokes
                .iter()
                .map(|(a, b)| from_segment(p, *a, *b))
                .fold(f32::MAX, f32::min);
            if nearest < f32::MAX {
                furthest = furthest.max(nearest);
            }
        }
        face.reach = (furthest + CELL_M).clamp(0.006, 0.05);
        face
    }

    /// The middle of a square: metres across from the left edge, metres up.
    pub fn centre(&self, k: usize) -> (f32, f32) {
        let (row, column) = (k / self.nu, k % self.nu);
        (
            (column as f32 + 0.5) * self.across / self.nu as f32,
            self.low + (row as f32 + 0.5) * (self.high - self.low) / self.nz as f32,
        )
    }

    /// Paint lands around this point. Says whether any square was newly painted that way.
    pub(crate) fn stamp(&mut self, at: (f32, f32), how: u8) -> bool {
        let (du, dz) = (
            self.across / self.nu as f32,
            (self.high - self.low) / self.nz as f32,
        );
        let column = |u: f32| ((u / du).floor().max(0.0) as usize).min(self.nu - 1);
        let row = |z: f32| ((((z - self.low) / dz).floor()).max(0.0) as usize).min(self.nz - 1);
        if at.0 < -self.reach
            || at.0 > self.across + self.reach
            || at.1 < self.low - self.reach
            || at.1 > self.high + self.reach
        {
            return false;
        }
        let mut changed = false;
        for r in row(at.1 - self.reach)..=row(at.1 + self.reach) {
            for c in column(at.0 - self.reach)..=column(at.0 + self.reach) {
                let k = r * self.nu + c;
                let p = self.centre(k);
                if (p.0 - at.0).hypot(p.1 - at.1) <= self.reach && self.cells[k] & how == 0 {
                    self.cells[k] |= how;
                    changed = true;
                }
            }
        }
        changed
    }

    /// The spray stands here for one tick: a little more film on every square it covers.
    pub(crate) fn expose(&mut self, at: (f32, f32)) {
        let (du, dz) = (
            self.across / self.nu as f32,
            (self.high - self.low) / self.nz as f32,
        );
        if at.0 < -self.reach
            || at.0 > self.across + self.reach
            || at.1 < self.low - self.reach
            || at.1 > self.high + self.reach
        {
            return;
        }
        let column = |u: f32| ((u / du).floor().max(0.0) as usize).min(self.nu - 1);
        let row = |z: f32| ((((z - self.low) / dz).floor()).max(0.0) as usize).min(self.nz - 1);
        for r in row(at.1 - self.reach)..=row(at.1 + self.reach) {
            for c in column(at.0 - self.reach)..=column(at.0 + self.reach) {
                let k = r * self.nu + c;
                let p = self.centre(k);
                if (p.0 - at.0).hypot(p.1 - at.1) <= self.reach {
                    self.film[k] = self.film[k].saturating_add(1);
                }
            }
        }
    }

    /// The share of it that is painted, and the share that was painted by hand alone.
    pub fn painted(&self) -> (f32, f32) {
        let n = self.cells.len().max(1) as f32;
        (
            self.cells.iter().filter(|c| **c != 0).count() as f32 / n,
            self.cells.iter().filter(|c| **c == BY_HAND).count() as f32 / n,
        )
    }
}

fn from_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length2 = dx * dx + dy * dy;
    let t = if length2 <= 1e-12 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length2).clamp(0.0, 1.0)
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// What is painted of the object in front of the arm, face by face.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Coverage {
    pub faces: Vec<FaceCover>,
    /// Which object it is (the loop of the spray), and a count that goes up whenever a square
    /// is painted: for whoever draws it to know when to look again.
    pub object: u32,
    pub changes: u64,
    /// The squares are the paint itself: laid where the tool really was, as far round it as
    /// the spray reaches, and drawn as they are (one coat). Otherwise they are a count of
    /// what the planned strokes covered, and the picture draws the strokes.
    pub real: bool,
}

/// The same in four numbers and two, for the meter.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Painted {
    /// The share of each face that is painted (the front, the left side, the back, the right).
    pub faces: [f32; PLACES],
    /// Of the whole object, by area; and how much of the whole was painted by hand alone.
    pub all: f32,
    pub by_hand: f32,
    /// The film: of what is painted, the share that has under half the film of the average
    /// square, and the share that has over twice as much.
    pub thin: f32,
    pub heavy: f32,
}

/// (For the tests: the object as an arm that is on its mark all the way would paint it,
/// the spray open from the first stroke of each face to the last.)
#[cfg(test)]
pub(crate) fn painted_as_planned(layout: &Layout) -> Coverage {
    let mut cover = Coverage::of(layout);
    for (face, place) in layout.places.iter().enumerate() {
        for (piece, _, _) in place.rows.iter().chain(place.columns.iter()) {
            let steps = (piece.length() / 0.002).ceil().max(1.0) as usize;
            for k in 0..=steps {
                cover.stamp(face, piece.at(k as f32 / steps as f32), BY_PROGRAM);
            }
        }
    }
    cover
}

impl Coverage {
    fn of(layout: &Layout) -> Coverage {
        let (low, high) = (layout.board.bottom(), layout.board.top());
        let faces = layout
            .places
            .iter()
            .map(|place| {
                let strokes: Vec<Stroke2> = place
                    .rows
                    .iter()
                    .chain(place.columns.iter())
                    .filter_map(|(piece, _, _)| match piece {
                        Piece::Line { from, to } => Some((*from, *to)),
                        Piece::Curve { .. } => None,
                    })
                    .collect();
                let mut face = FaceCover::new(place.sheet.across, low, high, &strokes);
                if layout.one_coat {
                    face.reach = reach_at(layout.board.standoff).clamp(0.006, 0.06);
                }
                face
            })
            .collect();
        Coverage {
            faces,
            object: 1,
            changes: 0,
            real: layout.one_coat,
        }
    }

    fn stamp(&mut self, face: usize, at: (f32, f32), how: u8) {
        if self.faces.get_mut(face).is_some_and(|f| f.stamp(at, how)) {
            self.changes += 1;
        }
    }

    fn expose(&mut self, face: usize, at: (f32, f32)) {
        if let Some(f) = self.faces.get_mut(face) {
            f.expose(at);
        }
    }

    /// A new object: nothing of it is painted.
    fn clear(&mut self, object: u32) {
        for face in &mut self.faces {
            face.cells.iter_mut().for_each(|c| *c = 0);
            face.film.iter_mut().for_each(|f| *f = 0);
        }
        self.object = object;
        self.changes += 1;
    }

    pub fn painted(&self) -> Painted {
        let mut out = Painted::default();
        let (mut area, mut done, mut hand) = (0.0f32, 0.0f32, 0.0f32);
        for (k, face) in self.faces.iter().enumerate().take(PLACES) {
            let (share, by_hand) = face.painted();
            out.faces[k] = share;
            let a = face.across * (face.high - face.low);
            area += a;
            done += a * share;
            hand += a * by_hand;
        }
        if area > 0.0 {
            out.all = done / area;
            out.by_hand = hand / area;
        }
        // (Every square is the same size on every face, so the squares can be counted.)
        let films: Vec<u16> = self
            .faces
            .iter()
            .flat_map(|f| f.film.iter().copied())
            .filter(|f| *f > 0)
            .collect();
        if films.len() >= 20 {
            let mean = films.iter().map(|f| *f as f64).sum::<f64>() / films.len() as f64;
            let n = films.len() as f32;
            out.thin = films.iter().filter(|f| (**f as f64) < 0.5 * mean).count() as f32 / n;
            out.heavy = films.iter().filter(|f| (**f as f64) > 2.0 * mean).count() as f32 / n;
        }
        out
    }

    /// In words, for the log: "painted all over", or how much and which faces are short
    /// (`tip`: and what there is to do about it).
    fn said(&self, tip: bool) -> String {
        let p = self.painted();
        let short: Vec<String> = (0..PLACES.min(self.faces.len()))
            .filter(|k| p.faces[*k] < ALL_OVER)
            .map(|k| format!("{} {:.0}%", STATION_NAMES[k], (p.faces[k] * 100.0).floor()))
            .collect();
        if short.is_empty() {
            "painted all over".into()
        } else {
            format!(
                "{:.0}% painted ({}){}",
                (p.all * 100.0).floor(),
                short.join(", "),
                if tip {
                    "; By hand, on the Spray tab, is for what is left"
                } else {
                    ""
                }
            )
        }
    }
}

/// What the arm is doing while it is taken over the object by hand.
#[derive(Clone, Copy, Debug, PartialEq)]
enum TouchPhase {
    /// On its way to the face (or back to it after a turn).
    Going,
    /// The keys have it.
    Live,
    /// Standing clear before the object turns.
    Clearing,
    /// The object turns a quarter of the way round: since when.
    Turning(f64),
}

/// By hand: the program waits while a person takes the tool over the object.
#[derive(Clone, Debug)]
pub(crate) struct Touch {
    /// The face that is towards the arm, and the one the program had there.
    face: usize,
    home: usize,
    /// Where on the face the tool is asked to be: metres across from its left edge, metres up.
    at: (f32, f32),
    /// The keys held: to the right, up; and Shift.
    keys: (i8, i8),
    slow: bool,
    /// The paint is asked for; and it is really on (the gripper is open over the face).
    paint: bool,
    spraying: bool,
    phase: TouchPhase,
    /// Quarter turns of the object still to make.
    turns: u32,
    /// Switched off: back to where the program had the object, then on with the program.
    leaving: bool,
    /// The move under way was asked of the joints.
    sent: bool,
    share: f32,
}

impl Spray {
    /// What is painted of the object in front of the arm.
    pub(crate) fn coverage(&self) -> &Coverage {
        &self.cover
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn by_hand(&self) -> bool {
        self.touch.is_some()
    }

    /// (For the tests: a band of a face left bare, as a pass that was left out leaves it.)
    #[cfg(test)]
    pub(crate) fn wipe(&mut self, face: usize, from_z: f32, to_z: f32) {
        let f = &mut self.cover.faces[face];
        for k in 0..f.cells.len() {
            let z = f.centre(k).1;
            if z >= from_z && z <= to_z {
                f.cells[k] = 0;
                f.film[k] = 0;
            }
        }
        self.cover.changes += 1;
    }

    /// The keys: which way the tool is taken over the face.
    pub(crate) fn hand_keys(&mut self, right: i8, up: i8, slow: bool) {
        if let Some(touch) = self.touch.as_mut() {
            touch.keys = (right.signum(), up.signum());
            touch.slow = slow;
        }
    }

    /// The paint, by hand: open or shut. Says whether it is by hand at all.
    pub(crate) fn hand_paint(&mut self, on: Option<bool>) -> Option<bool> {
        let touch = self.touch.as_mut()?;
        touch.paint = on.unwrap_or(!touch.paint) && touch.phase == TouchPhase::Live;
        Some(touch.paint)
    }

    /// By hand: turn the object a quarter of the way round.
    pub(crate) fn hand_turn(&mut self) -> bool {
        match self.touch.as_mut() {
            Some(touch) if !touch.leaving => {
                touch.turns += 1;
                true
            }
            _ => false,
        }
    }

    /// Why the tool cannot be taken by hand just now, if it cannot.
    fn not_by_hand(&self) -> Option<&'static str> {
        if self.held {
            Some("The spray is on hold: press Enter first.")
        } else if self.waiting.is_some() {
            Some("The spray is waiting for a joint: by hand when it is back.")
        } else {
            match &self.leg().motion {
                Motion::Wait { line: true, .. } => {
                    Some("The next object is on its way in: by hand when it is in front of the arm.")
                }
                Motion::Wait { by_hand: false, .. } => {
                    Some("The object is turning: by hand when it has stopped.")
                }
                Motion::Wait { .. } if self.hand_turned => {
                    Some("The object is turning: by hand when it has stopped.")
                }
                _ => None,
            }
        }
    }

    /// The program's strokes wait, from here: when they go on, a stroke that was under way is
    /// taken up at the start of its pass, and a move is simply asked again.
    fn by_hand_begins(&mut self) {
        let leg = self.leg().clone();
        let face = leg.face.min(PLACES - 1);
        match &leg.motion {
            Motion::Trail(_) => self.take_up(false, false),
            Motion::Move { .. } | Motion::Wait { .. } => {
                self.stopped();
                self.held = false;
            }
        }
        let sheet = self.sheets[face];
        self.touch = Some(Touch {
            face,
            home: face,
            at: (sheet.across / 2.0, (self.board.low + self.board.high) / 2.0),
            keys: (0, 0),
            slow: false,
            paint: false,
            spraying: false,
            phase: TouchPhase::Going,
            turns: 0,
            leaving: false,
            sent: false,
            share: 0.0,
        });
    }

    fn touch_now(&self, touch: &Touch) -> SprayAt {
        let turning = matches!(touch.phase, TouchPhase::Turning(_));
        SprayAt {
            coat: self.coat,
            place: Some(touch.face),
            along: None,
            waiting: self.held,
            facing: touch.face as f32 + if turning { touch.share } else { 0.0 },
            turning: turning || touch.phase == TouchPhase::Clearing,
            wants_turn: false,
            moving: false,
            moved: (self.coat - 1) as f32,
            off: None,
            by_hand: true,
            paint: touch.spraying,
            hand: (touch.phase == TouchPhase::Live).then_some(touch.at),
        }
    }

    fn touch_figure(&self, touch: &Touch) -> String {
        let what = match touch.phase {
            TouchPhase::Going => "getting there",
            TouchPhase::Clearing => "standing clear of the object",
            TouchPhase::Turning(_) => "the object is turning",
            TouchPhase::Live if touch.leaving => "shutting the paint",
            TouchPhase::Live if touch.spraying => "paint on",
            TouchPhase::Live => "paint off",
        };
        format!(
            "by hand  ·  {}  ·  {what}{}",
            STATION_NAMES[touch.face.min(PLACES - 1)],
            if self.held { "  ·  on hold" } else { "" }
        )
    }
}

/// The most strokes the arm makes over bare patches of one face by itself.
const TOUCH_UPS: usize = 6;
/// A face narrower than this is gone over up and down, not across (metres).
const NARROW_M: f32 = 0.03;

impl Spray {
    /// The face the arm is at has had all its strokes, and the leg that is done was the last
    /// at it. If the meter finds some of it bare, and it has not been gone over already: the
    /// legs that go over it (to the patch with the paint shut, open, a stroke over it, shut;
    /// for each patch), how many strokes, and how much of the face was painted.
    fn touch_up(&mut self) -> Option<(VecDeque<Leg>, usize, f32)> {
        let leg = self.legs.get(self.at)?.clone();
        let place = leg.place.filter(|p| *p < PLACES)?;
        if self.touched[place] || self.legs.get(self.at + 1).is_some_and(|l| l.place == Some(place))
        {
            return None;
        }
        let face = self.cover.faces.get(place)?;
        let share = face.painted().0;
        if share >= ALL_OVER || share <= 0.0 {
            return None;
        }
        self.touched[place] = true;
        let (sheet, g, reach) = (self.sheets[place], self.geometry, face.reach);
        let (low, high) = (self.board.low, self.board.high);
        let mut left = face.clone();
        let mut strokes: Vec<Stroke2> = Vec::new();
        while strokes.len() < TOUCH_UPS {
            let Some(first) = left.cells.iter().position(|c| *c == 0) else {
                break;
            };
            let (_, z0) = left.centre(first);
            let stroke: Stroke2 = if sheet.across < NARROW_M {
                // Up the middle of a narrow face, over all that is bare of it.
                let bare: Vec<f32> = (0..left.cells.len())
                    .filter(|k| left.cells[*k] == 0)
                    .map(|k| left.centre(k).1)
                    .collect();
                let (a, b) = (
                    bare.iter().copied().fold(f32::MAX, f32::min),
                    bare.iter().copied().fold(f32::MIN, f32::max),
                );
                let (a, b) = (a.clamp(low, high), b.clamp(low, high));
                let (a, b) = if b - a < 0.01 {
                    (
                        ((a + b) / 2.0 - 0.005).max(low),
                        ((a + b) / 2.0 + 0.005).min(high),
                    )
                } else {
                    (a, b)
                };
                ((sheet.across / 2.0, a), (sheet.across / 2.0, b))
            } else {
                // Across, a little above the lowest bare square, over the bare squares the
                // spray reaches from that height.
                let z = (z0 + 0.5 * reach).clamp(low, high);
                let bare: Vec<f32> = (0..left.cells.len())
                    .filter(|k| left.cells[*k] == 0)
                    .map(|k| left.centre(k))
                    .filter(|p| (p.1 - z).abs() <= 0.8 * reach)
                    .map(|p| p.0)
                    .collect();
                let inset = (0.5 * reach).min(sheet.across / 2.0 - 0.005).max(0.0);
                let (a, b) = (
                    bare.iter().copied().fold(f32::MAX, f32::min),
                    bare.iter().copied().fold(f32::MIN, f32::max),
                );
                let (a, b) = (
                    a.clamp(inset, sheet.across - inset),
                    b.clamp(inset, sheet.across - inset),
                );
                let (a, b) = if b - a < 0.01 {
                    let mid = ((a + b) / 2.0).clamp(0.005, sheet.across - 0.005);
                    (mid - 0.005, mid + 0.005)
                } else {
                    (a, b)
                };
                ((a, z), (b, z))
            };
            // What this stroke will have painted (so that the next is over what is left).
            let before = left.cells.iter().filter(|c| **c == 0).count();
            for k in 0..=60 {
                let t = k as f32 / 60.0;
                left.stamp(
                    (
                        stroke.0 .0 + (stroke.1 .0 - stroke.0 .0) * t,
                        stroke.0 .1 + (stroke.1 .1 - stroke.0 .1) * t,
                    ),
                    BY_PROGRAM,
                );
            }
            // (The square it was aimed at is out of the spray's reach from anywhere the tool
            // may go: it is left, and so is whatever else is.)
            if left.cells[first] == 0 || left.cells.iter().filter(|c| **c == 0).count() == before {
                break;
            }
            strokes.push(stroke);
        }
        if strokes.is_empty() {
            return None;
        }
        self.learnt.retain(|key, _| key.1 != 2);
        let ids = g.ids();
        let name = STATION_NAMES[place];
        let at = |motion: Motion, name: String| Leg {
            motion,
            name,
            place: Some(place),
            face: leg.face,
        };
        let mut legs: VecDeque<Leg> = VecDeque::new();
        let n = strokes.len();
        for (i, (from, to)) in strokes.iter().enumerate() {
            let mut there: Vec<(u8, i32)> = Vec::new();
            if let Some(pose) = g.pose(sheet.point(*from)) {
                there.extend(ids.iter().zip(pose).map(|(id, p)| (*id, p.round() as i32)));
            } else {
                continue;
            }
            if g.pose(sheet.point(*to)).is_none() {
                continue;
            }
            if let Some((id, turned)) = self.hand.roll {
                there.push((id, turned[place]));
            }
            legs.push_back(at(
                Motion::Move {
                    targets: there,
                    speed: self.pace.travel,
                },
                format!("{name}  ·  touching up  ·  getting there"),
            ));
            if let Some((id, _, open)) = self.hand.grip {
                legs.push_back(at(
                    Motion::Move {
                        targets: vec![(id, open)],
                        speed: self.pace.grip,
                    },
                    format!("{name}  ·  touching up  ·  opening the gripper"),
                ));
            }
            let length = (to.0 - from.0).hypot(to.1 - from.1);
            let mut trail = Trail {
                sheet,
                pieces: vec![Piece::Line {
                    from: *from,
                    to: *to,
                }],
                ends: vec![length],
                labels: vec![format!("touching up {} of {n}", i + 1)],
                pass: vec![0],
                upright: sheet.across < NARROW_M,
                plan: Plan::default(),
                extra: true,
            };
            trail.plan = plan(&g, &trail, 0.0, &self.pace);
            legs.push_back(at(Motion::Trail(Box::new(trail)), name.to_string()));
            if let Some((id, shut, _)) = self.hand.grip {
                legs.push_back(at(
                    Motion::Move {
                        targets: vec![(id, shut)],
                        speed: self.pace.grip,
                    },
                    format!("{name}  ·  touching up  ·  closing the gripper"),
                ));
            }
        }
        if legs.is_empty() {
            return None;
        }
        Some((legs, n, share))
    }
}

impl Controller {
    /// One line for an object in `production.csv`, beside the settings: when, which object of
    /// this spray, how long it took, how much of it is painted (and by hand, and how even the
    /// film is), and how steady the arm was. For whoever keeps the cell's numbers.
    fn write_production(&mut self, object: u32, seconds: f32, painted: &Painted, rough: [f32; 2]) {
        if crate::arm::quiet() {
            return;
        }
        use std::io::Write;
        let path = ArmConfig::folder().join("production.csv");
        let new = !path.exists();
        let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) else {
            return;
        };
        if new {
            let _ = writeln!(file, "finished,object,seconds,painted_pct,front_pct,left_pct,back_pct,right_pct,by_hand_pct,film_thin_pct,film_heavy_pct,rough_across_deg_s,rough_up_down_deg_s");
        }
        let pct = |x: f32| format!("{:.1}", x * 100.0);
        let _ = writeln!(
            file,
            "{},{object},{seconds:.0},{},{},{},{},{},{},{},{},{:.1},{:.1}",
            clock_text(),
            pct(painted.all),
            pct(painted.faces[0]),
            pct(painted.faces[1]),
            pct(painted.faces[2]),
            pct(painted.faces[3]),
            pct(painted.by_hand),
            pct(painted.thin),
            pct(painted.heavy),
            rough[0],
            rough[1],
        );
    }

    /// The cell's own motor for the object, if it has one (Spray tab, Object, Turntable): it
    /// is sent to the quarter the object is to stand at (0 the front towards the arm, 1 its
    /// left side, …), in so many seconds. Four places a quarter of a turn apart from the low
    /// end of its travel; from the fourth it goes back to the first the way it came.
    pub(crate) fn turn_table(&mut self, quarter: usize, seconds: f32) {
        let Some(id) = self.config.spray.turntable else {
            return;
        };
        if self.config.spray.turn_by_hand {
            return;
        }
        let Some(cal) = self.config.find(id).cloned() else {
            return;
        };
        let (lo, hi) = if cal.free_rotation {
            (0, POSITION_MAX)
        } else {
            (cal.min_counts, cal.max_counts)
        };
        // Where it rests is where the object's front is towards the arm; the other three
        // places are a quarter of a turn on from there, each further up its travel.
        let quarter_counts = COUNTS_PER_TURN / 4;
        let front = cal.rest_counts.unwrap_or(lo + 30);
        if !cal.calibrated || self.view(id).is_none() {
            self.say_once(true, format!("{}, the turntable's motor, is not calibrated or is not answering: the object is not turned by it.", cal.name));
            return;
        }
        if front < lo || front + 3 * quarter_counts > hi {
            self.say_once(true, format!("{}, the turntable's motor, needs three quarters of a turn of travel above where it rests. Turn it to the low end of its travel with the object's front towards the arm, and make that its rest pose (Setup, Rest pose). The object is not turned by it.", cal.name));
            return;
        }
        if self.ensure_held(id).is_err() {
            return;
        }
        let target = (front + quarter_counts * (quarter % PLACES) as i32) as f32;
        if let Some(joint) = self.joints.get_mut(&id) {
            let far = (target - joint.axis.pos).abs();
            joint.posing = false;
            joint.axis.drive = Drive::Goto {
                target,
                speed: (far / seconds.max(0.5) * 1.15).clamp(counts(10.0), counts(300.0)),
            };
        }
    }

    /// By hand, on or off (see the head of this file).
    pub(crate) fn spray_by_hand(&mut self, on: bool) -> Result<()> {
        if on && (self.spray_stopped.is_some() || self.spray_when_back.is_some()) {
            bail!("The spray is on hold: press Enter first, then By hand.");
        }
        let Program::Spray(spray) = &mut self.program else {
            if on {
                bail!("By hand is for touching up what the spray has left on the object in front of the arm: switch Spray on first.");
            }
            return Ok(());
        };
        match (on, spray.touch.is_some()) {
            (true, false) => {
                if let Some(why) = spray.not_by_hand() {
                    bail!("{why}");
                }
                spray.by_hand_begins();
                let face = STATION_NAMES[spray.touch.as_ref().map_or(0, |t| t.face)];
                self.off_the_trail();
                self.log(
                    &format!("Spray: by hand. The program waits; the arrow keys take the tool over the {face} of the object (Shift: slowly), P opens and shuts the paint, O turns the object. M again and the program goes on where it was."),
                    false,
                );
            }
            (false, true) => {
                if let Some(touch) = spray.touch.as_mut() {
                    touch.leaving = true;
                    touch.keys = (0, 0);
                    touch.paint = false;
                    touch.turns = ((touch.home + PLACES - touch.face) % PLACES) as u32;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// One tick of the arm in a person's hands. (Always true: the spray is still on.)
    fn drive_touch(&mut self, spray: &mut Spray) -> bool {
        let Some(mut touch) = spray.touch.take() else {
            return true;
        };
        let g = spray.geometry;
        let ids = g.ids();
        let sheet = spray.sheets[touch.face.min(PLACES - 1)];
        // A joint that has let go is held again (once a second at the most); nothing is asked
        // of the arm until it is.
        let mine = spray.joints();
        if mine
            .iter()
            .any(|id| self.view(*id).is_some() && !self.holding(*id))
        {
            if self.t - spray.tried >= 1.0 {
                spray.tried = self.t;
                for id in &mine {
                    if self.view(*id).is_some() && !self.cooling.contains(id) {
                        let _ = self.ensure_held(*id);
                    }
                }
            }
            touch.sent = false;
            touch.keys = (0, 0);
            spray.touch = Some(touch);
            return true;
        }
        // The keys are let go if the window stops saying they are held.
        if self.keys_idle_for() > self.watchdog_s() {
            touch.keys = (0, 0);
        }
        // Where the gripper is: the paint is on when it is nearer open than shut. An arm with
        // no gripper to show it sprays as it is told.
        let grip_open = match spray.hand.grip {
            Some((id, shut, open)) => self
                .measured(id)
                .map(|at| (at - shut as f32).abs() > (at - open as f32).abs()),
            None => Some(touch.paint),
        };
        let grip_to = |c: &mut Controller, open_it: bool| {
            if let Some((id, shut, open)) = spray.hand.grip {
                let target = if open_it { open } else { shut } as f32;
                if let Some(joint) = c.joints.get_mut(&id) {
                    let there = (joint.axis.pos - target).abs() < 1.0;
                    let going = matches!(joint.axis.drive, Drive::Goto { target: t, .. } if (t - target).abs() < 0.5);
                    if !there && !going {
                        joint.axis.drive = Drive::Goto {
                            target,
                            speed: counts(spray.pace.grip),
                        };
                        joint.posing = false;
                    }
                }
            }
        };
        // Whether the joints sent somewhere have got there.
        let arrived = |c: &Controller, targets: &[(u8, i32)]| {
            targets.iter().all(|(id, to)| {
                c.joints.get(id).is_none_or(|j| {
                    matches!(j.axis.drive, Drive::Hold) && (j.axis.pos - *to as f32).abs() < 2.0
                }) && c
                    .measured(*id)
                    .is_none_or(|at| (at - *to as f32).abs() < counts(4.0))
            })
        };
        let pose_at = |at: (f32, f32), face: usize| -> Vec<(u8, i32)> {
            let mut targets: Vec<(u8, i32)> = Vec::new();
            if let Some(pose) = g.pose(spray.sheets[face.min(PLACES - 1)].point(at)) {
                targets.extend(ids.iter().zip(pose).map(|(id, p)| (*id, p.round() as i32)));
            }
            if let Some((id, turned)) = spray.hand.roll {
                targets.push((id, turned[face.min(PLACES - 1)]));
            }
            targets
        };
        touch.spraying = false;
        match touch.phase {
            TouchPhase::Going => {
                grip_to(self, false);
                let targets = pose_at(touch.at, touch.face);
                if !touch.sent {
                    self.spray_ramp(Some(&spray.pace));
                    let share = spray.keeps[2];
                    let _ = self.go_together(&targets, counts(spray.pace.travel) * share, false);
                    touch.sent = true;
                } else if arrived(self, &targets) || targets.is_empty() {
                    touch.sent = false;
                    touch.phase = TouchPhase::Live;
                }
            }
            TouchPhase::Live => {
                if touch.turns > 0 || touch.leaving {
                    // The paint is shut first (and stays shut until it is opened again by
                    // hand); then away from the face, or on with the program.
                    touch.paint = false;
                    grip_to(self, false);
                    if grip_open != Some(true) {
                        self.off_the_trail();
                        if touch.turns > 0 {
                            touch.phase = TouchPhase::Clearing;
                            touch.sent = false;
                        } else {
                            let face = STATION_NAMES[touch.face.min(PLACES - 1)];
                            self.log(
                                &format!(
                                    "Spray: by hand is off (the {face} is towards the arm; the object is {}). The program goes on where it was.",
                                    spray.cover.said(false)
                                ),
                                false,
                            );
                            spray.forgiven_until = self.t + 1.0;
                            return true;
                        }
                    }
                } else {
                    // The keys take the mark over the face: never off it, and never further
                    // from the tool than a moment's travel.
                    let speed = if touch.slow { HAND_SLOW_M_S } else { HAND_M_S };
                    let mut to = (
                        (touch.at.0 + touch.keys.0 as f32 * speed * TICK_S).clamp(0.0, sheet.across),
                        (touch.at.1 + touch.keys.1 as f32 * speed * TICK_S)
                            .clamp(spray.board.bottom(), spray.board.top()),
                    );
                    let mut pose = g.pose(sheet.point(to));
                    if pose.is_none() {
                        to = touch.at;
                        pose = g.pose(sheet.point(to));
                    }
                    if let Some(pose) = pose {
                        let before = g.pose(sheet.point(touch.at)).unwrap_or(pose);
                        for (k, id) in ids.iter().enumerate() {
                            if let Some(joint) = self.joints.get_mut(id) {
                                joint.posing = false;
                                joint.axis.drive = Drive::Follow {
                                    target: pose[k],
                                    vel: (pose[k] - before[k]) / TICK_S,
                                    limit: counts(spray.pace.joints[k]),
                                };
                            }
                        }
                    }
                    touch.at = to;
                    grip_to(self, touch.paint);
                    // Paint lands where the tool really is, while the gripper is open and the
                    // tool is at the face.
                    let readings = ids.map(|id| self.measured(id));
                    if let ([Some(a), Some(b), Some(c), Some(d)], Some(true), true) =
                        (readings, grip_open, touch.paint)
                    {
                        let tip = skeleton(g.angles([a, b, c, d]))[4];
                        if (tip[0] - sheet.plane).abs() <= COVERS_M {
                            touch.spraying = true;
                            let at = (sheet.across / 2.0 - tip[1], tip[2]);
                            spray.cover.stamp(touch.face, at, BY_HAND);
                            spray.cover.expose(touch.face, at);
                        }
                    }
                }
            }
            TouchPhase::Clearing => {
                grip_to(self, false);
                let mut targets: Vec<(u8, i32)> = Vec::new();
                if let Some(pose) = g.pose(spray.board.clear()) {
                    targets.extend(ids.iter().zip(pose).map(|(id, p)| (*id, p.round() as i32)));
                }
                if !touch.sent {
                    let share = spray.keeps[2];
                    let _ = self.go_together(&targets, counts(spray.pace.travel) * share, false);
                    touch.sent = true;
                } else if arrived(self, &targets) || targets.is_empty() {
                    touch.sent = false;
                    touch.share = 0.0;
                    touch.phase = TouchPhase::Turning(self.t);
                    self.turn_table(touch.face + 1, spray.turn_s);
                }
            }
            TouchPhase::Turning(since) => {
                touch.share = ((self.t - since) as f32 / spray.turn_s.max(0.1)).clamp(0.0, 1.0);
                if touch.share >= 1.0 {
                    touch.face = (touch.face + 1) % PLACES;
                    touch.turns = touch.turns.saturating_sub(1);
                    touch.share = 0.0;
                    let sheet = spray.sheets[touch.face];
                    touch.at = (sheet.across / 2.0, (spray.board.low + spray.board.high) / 2.0);
                    touch.phase = if touch.turns > 0 {
                        self.turn_table(touch.face + 1, spray.turn_s);
                        TouchPhase::Turning(self.t)
                    } else if touch.leaving {
                        // (Straight on with the program from where the arm stands clear.)
                        TouchPhase::Live
                    } else {
                        TouchPhase::Going
                    };
                }
            }
        }
        spray.touch = Some(touch);
        true
    }
}
