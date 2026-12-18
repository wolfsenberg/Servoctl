//! The LiDAR: a 2D laser scanner at the arm's base, watching a plane level with the table the
//! arm stands on, and the guard that holds the arm while anything is inside its fields.
//!
//! For now the scanner is simulated (`World`): people walk in and out of the cell, objects are
//! put down and taken away, and the scan is worked out beam by beam from where they really are,
//! with the noise, the gaps and the stray returns a real scanner has. The guard (`Guard`) does
//! not know any of that: it is given scans, as it will be given them by the real scanner, and
//! decides from the points alone. Swapping the simulation for a real LiDAR is swapping where the
//! scans come from (see LIDAR.md).
//!
//! The defaults are a SLAMTEC RPLIDAR C1's: ten scans a second, 500 points a scan (0.72°
//! apart), 0.05 to 12 m, ±30 mm.
//!
//! **The fields.** Three rings round the arm's base, worked out the way ISO 13855 works out how
//! far from a hazard a protective device must see a person (S = K × T + C):
//!
//! - the **reach**: as far as any part of the arm can get from its base, its tool at full
//!   stretch. This is the motion range the arm must not share with anyone;
//! - the **protective field**: the reach, plus as far as a person walking at 1.6 m/s (the
//!   standard's K) gets in the time it takes to see them in two scans running, for the program to
//!   hear of it, and for the arm to stop (T), plus the LiDAR's own error. Anything in it, and the
//!   arm is held where it is: by the time a person walking in could reach anything the arm can,
//!   it has stopped;
//! - the **warning field**: 0.3 m further out. Anything in it is shown and said, and nothing more.
//!
//! The booth the arm paints into, when there is one, is a fixed part of the cell: its walls are
//! seen, and are no one, so the fields stop at its front.
//!
//! **What holds the arm.** A cluster of at least three points next to each other (a single stray
//! return is not a person), inside the protective field, in two scans running. It goes on by
//! itself when the protective field has been clear for a whole second. A scanner that stops
//! sending scans holds the arm too (`SILENT_S`): a guard that cannot see is not a guard.

use std::f32::consts::TAU;

/// Scans a second.
pub const SCAN_HZ: f32 = 10.0;
/// Points a scan, all the way round.
pub const BEAMS: usize = 500;
/// What the scanner sees, from and to (metres).
pub const RANGE_LEAST_M: f32 = 0.05;
pub const RANGE_MOST_M: f32 = 12.0;
/// How far a reading is off, at random (one standard deviation), and at the most (the
/// datasheet's figure, counted into the fields).
pub const NOISE_M: f32 = 0.01;
pub const ACCURACY_M: f32 = 0.03;
/// The share of beams that come back with nothing, and that come back from nothing (dust, a
/// glint): the guard must not be fooled by either.
pub const DROPOUT: f32 = 0.01;
pub const SPECKLE: f32 = 0.002;
/// How fast a person is taken to come at the arm (ISO 13855's K, metres a second).
pub const APPROACH_M_S: f32 = 1.6;
/// In how many scans running a thing must be seen before the arm is held for it.
pub const CONFIRM_SCANS: u32 = 2;
/// From a scan to the arm being told (the control loop and the bus), and from then until it has
/// stopped (seconds). The arm's servos hold where they are told at once; a tenth of a second
/// is the most a loaded joint takes to come to a stand from the speed it sprays at.
pub const LOOP_S: f32 = 0.02;
pub const ARM_STOP_S: f32 = 0.1;
/// How much further out than the protective field the warning field goes (metres).
pub const WARN_MORE_M: f32 = 0.3;
/// How near and how far the protective field can be set by hand (metres from the base's axis).
pub const PROTECT_LEAST_M: f32 = 1.0;
pub const PROTECT_MOST_M: f32 = 8.0;
/// How long the protective field must be clear before the arm goes on (seconds).
pub const CLEAR_S: f64 = 1.0;
/// A scanner silent this long (three and a half scans) holds the arm.
pub const SILENT_S: f64 = 0.35;
/// Points further apart than this are two things, not one; and fewer than this many in a row
/// are noise.
pub const CLUSTER_GAP_M: f32 = 0.08;
pub const CLUSTER_LEAST: usize = 3;
/// Inside this the points are the arm's own base and the scanner's mount: never anything else.
pub const OWN_M: f32 = 0.1;
/// How far in front of a fixed part of the cell its readings are still taken to be it.
pub const FIXED_SPARE_M: f32 = 0.05;
/// A thing at least this wide (metres) is spoken of as person-sized.
pub const PERSON_SIZED_M: f32 = 0.2;
/// How tall a person is drawn, and how long their stride is (a step each way).
pub const PERSON_TALL_M: f32 = 1.7;
pub const STRIDE_M: f32 = 1.4;

/// Where a beam points: anticlockwise from straight ahead of the arm, seen from above.
pub fn beam_angle(beam: usize) -> f32 {
    beam as f32 * TAU / BEAMS as f32
}

/// Where a reading of `range` on `beam` is, in the arm's frame (x ahead, y to its left).
pub fn point(beam: usize, range: f32) -> [f32; 2] {
    let (sin, cos) = beam_angle(beam).sin_cos();
    [range * cos, range * sin]
}

// -- the fields ---------------------------------------------------------------------------

/// The fields round the arm (see the module's notes). Distances are from the base's axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fields {
    pub reach: f32,
    pub protect: f32,
    pub warn: f32,
    /// The booth: its front (metres ahead of the base) and how far it goes to the arm's left and
    /// to its right. No field goes into it.
    pub booth: Option<[f32; 3]>,
    /// From a person stepping in to the arm standing still (seconds): the T of S = K × T + C.
    pub response_s: f32,
    /// The arm's own base, round its axis: what is seen in here is the arm.
    pub own: f32,
    /// The protective field as the standard works it out for this arm (`protect` is this
    /// unless it was set by hand for the simulation: see `with_protect`).
    pub advised: f32,
}

/// Which field a point is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Protect,
    Warn,
    Outside,
    /// A fixed part of the cell: the booth, and whatever the scanner learnt standing on the
    /// empty floor (see `Guard::learn`).
    Booth,
    /// The arm's own base.
    Own,
}

impl Fields {
    pub fn around(reach: f32, booth: Option<[f32; 3]>) -> Fields {
        let response_s = CONFIRM_SCANS as f32 / SCAN_HZ + LOOP_S + ARM_STOP_S;
        let protect = reach + APPROACH_M_S * response_s + ACCURACY_M;
        Fields {
            reach,
            protect,
            warn: protect + WARN_MORE_M,
            booth,
            response_s,
            own: OWN_M,
            advised: protect,
        }
    }

    /// The same fields with the protective field set by hand, `protect` metres from the base's
    /// axis (the warning field goes with it, as much further out as ever). For trying things in
    /// the simulation: a real cell's is never nearer than `advised`.
    pub fn with_protect(mut self, protect: f32) -> Fields {
        self.protect = protect.clamp(PROTECT_LEAST_M, PROTECT_MOST_M);
        self.warn = self.protect + WARN_MORE_M;
        self
    }

    /// The same fields round an arm whose base is `own` round its axis.
    pub fn with_base(mut self, own: f32) -> Fields {
        self.own = own;
        self
    }

    /// Whether `p` is the booth: its walls, and `FIXED_SPARE_M` in front of them, so that the
    /// readings of its walls, which scatter by a centimetre or more either way, are never taken
    /// for something in the field. (A real scanner's fields are drawn the same way, clear of
    /// the fixed parts of the cell.)
    pub fn in_booth(&self, p: [f32; 2]) -> bool {
        self.booth.is_some_and(|[front, left, right]| {
            p[0] >= front - FIXED_SPARE_M
                && p[1] <= left + FIXED_SPARE_M
                && p[1] >= -right - FIXED_SPARE_M
        })
    }

    pub fn zone(&self, p: [f32; 2]) -> Zone {
        let r = p[0].hypot(p[1]);
        if r < self.own {
            Zone::Own
        } else if self.in_booth(p) {
            Zone::Booth
        } else if r <= self.protect {
            Zone::Protect
        } else if r <= self.warn {
            Zone::Warn
        } else {
            Zone::Outside
        }
    }
}

// -- the simulated cell -------------------------------------------------------------------

/// A doorway in one of the walls, where people come in and go out: which wall (0 behind the arm,
/// 1 ahead of it, 2 to its right, 3 to its left), and from where to where along it (metres, in
/// the arm's frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    pub wall: usize,
    pub from: f32,
    pub to: f32,
}

/// Where the arm stands: the floor's walls and doorways, the booth, what else stands fixed on
/// the floor, and how big the things put down on it are. Everything in metres, in the arm's
/// frame (x ahead of it, y to its left, its foot at nought).
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    /// From behind the arm to ahead of it, from its right to its left.
    pub walls: [f32; 4],
    pub doors: Vec<Door>,
    /// The booth (see `Fields::booth`), and how deep it is.
    pub booth: Option<[f32; 3]>,
    pub booth_deep: f32,
    /// What else stands fixed on the floor, in the fields or outside them: from corner to
    /// corner, and how tall. Nobody walks through any of it; the scanner sees those that stand
    /// taller than its plane (a pallet lies under it).
    pub fixed: Vec<([f32; 2], [f32; 2], f32)>,
    /// Where nobody stands and nothing is put down: the arm's platform, the conveyor.
    pub keep_clear: Vec<([f32; 2], [f32; 2])>,
    /// The arm's base round its axis.
    pub base_r: f32,
    /// Half the size of the things put down on the floor, from the smallest to the biggest, and
    /// how tall they are, from the lowest to the tallest.
    pub things: [f32; 2],
    pub things_tall: [f32; 2],
    /// The floor and the scan plane, for the picture: how far below the arm's foot the floor
    /// is, and how high the plane is.
    pub floor_z: f32,
    pub plane_z: f32,
}

impl Site {
    /// The arm on its own, as an SO-101 on a table with a LiDAR at its base is: a small room
    /// round it, a doorway behind it and one on either side. (The tests' floor; and where to
    /// begin when the real scanner is fitted to the real arm.)
    #[allow(dead_code)]
    pub fn bench(booth: Option<[f32; 3]>) -> Site {
        Site {
            walls: [-2.4, 2.6, -2.4, 2.4],
            doors: vec![
                Door { wall: 0, from: 1.2, to: 1.9 },
                Door { wall: 2, from: -2.0, to: -1.3 },
                Door { wall: 3, from: -2.0, to: -1.3 },
            ],
            booth,
            booth_deep: 0.6,
            fixed: Vec::new(),
            keep_clear: Vec::new(),
            base_r: OWN_M,
            things: [0.03, 0.15],
            things_tall: [0.05, 0.3],
            floor_z: -0.09,
            plane_z: 0.03,
        }
    }

    /// The middle of a doorway, `inside` metres in from its wall (less than nought: outside).
    pub fn door_at(&self, door: &Door, inside: f32) -> [f32; 2] {
        let [x0, x1, y0, y1] = self.walls;
        let along = (door.from + door.to) / 2.0;
        match door.wall {
            0 => [x0 + inside, along],
            1 => [x1 - inside, along],
            2 => [along, y0 + inside],
            _ => [along, y1 - inside],
        }
    }

    /// The fixed things the scan plane cuts.
    pub fn scanned(&self) -> impl Iterator<Item = &([f32; 2], [f32; 2], f32)> {
        let plane = self.plane_z - self.floor_z;
        self.fixed.iter().filter(move |(_, _, tall)| *tall > plane)
    }

    /// How far along `dir` (a unit vector) from the arm's base the fixed cell is: its walls,
    /// the booth, whatever stands on the floor taller than the scan plane.
    pub fn still_along(&self, dir: [f32; 2]) -> f32 {
        let [x0, x1, y0, y1] = self.walls;
        let mut nearest = f32::INFINITY;
        for (k, lo, hi) in [(0, x0, x1), (1, y0, y1)] {
            if dir[k] > 1e-6 {
                nearest = nearest.min(hi / dir[k]);
            } else if dir[k] < -1e-6 {
                nearest = nearest.min(lo / dir[k]);
            }
        }
        if let Some([front, left, right]) = self.booth {
            if let Some(t) = slab([0.0, 0.0], dir, [front, -right], [front + self.booth_deep, left]) {
                nearest = nearest.min(t);
            }
        }
        for (lo, hi, _) in self.scanned() {
            if let Some(t) = slab([0.0, 0.0], dir, *lo, *hi) {
                nearest = nearest.min(t);
            }
        }
        nearest
    }

    /// The empty floor as the scanner sees it: a range for every beam, with nobody and nothing
    /// on it but what is fixed. (What a real scanner is taught when it is fitted: its fields
    /// are drawn clear of the fixed parts of the cell.)
    pub fn still(&self) -> Vec<f32> {
        (0..BEAMS)
            .map(|beam| {
                let (sin, cos) = beam_angle(beam).sin_cos();
                self.still_along([cos, sin])
            })
            .collect()
    }

    /// Whether the scanner sees `p`: nothing fixed stands between it and the arm's base.
    pub fn in_sight(&self, p: [f32; 2]) -> bool {
        let r = p[0].hypot(p[1]);
        r < 1e-6 || self.still_along([p[0] / r, p[1] / r]) > r
    }

    fn in_box(p: [f32; 2], lo: [f32; 2], hi: [f32; 2], spare: f32) -> bool {
        p[0] >= lo[0] - spare && p[0] <= hi[0] + spare && p[1] >= lo[1] - spare && p[1] <= hi[1] + spare
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Person,
    Object,
}

/// Something in the cell, as the scan plane cuts it: a person's body at the height of the table
/// (an ellipse, longest across their shoulders), or an object put down on it (a box).
#[derive(Clone, Debug)]
pub struct Body {
    pub kind: Kind,
    pub at: [f32; 2],
    /// Which way it faces (radians, anticlockwise from straight ahead of the arm).
    pub heading: f32,
    /// Half its depth (along `heading`) and half its width.
    pub half: [f32; 2],
    /// How tall it is (metres), for the picture.
    pub tall: f32,
    /// A person: walking just now, and how far through their stride (radians, a step each π).
    pub walking: bool,
    pub stride: f32,
    walk: Option<Walk>,
}

/// Where a person walks: from point to point at `speed`, standing `linger` seconds at the one
/// marked to linger at, and gone when the last is reached.
#[derive(Clone, Debug)]
struct Walk {
    points: Vec<[f32; 2]>,
    next: usize,
    speed: f32,
    stop_at: Option<usize>,
    linger: f32,
}

impl Body {
    fn person(at: [f32; 2], walk: Walk) -> Body {
        Body {
            kind: Kind::Person,
            at,
            heading: 0.0,
            half: [0.13, 0.22],
            tall: PERSON_TALL_M,
            walking: false,
            stride: 0.0,
            walk: Some(walk),
        }
    }

    /// The nearest of it to the arm's base.
    #[allow(dead_code)]
    pub fn nearest(&self) -> f32 {
        self.outline().iter().map(|p| p[0].hypot(p[1])).fold(f32::INFINITY, f32::min)
    }

    /// Its outline, for the picture.
    pub fn outline(&self) -> Vec<[f32; 2]> {
        let (sin, cos) = self.heading.sin_cos();
        let to_world = |u: f32, v: f32| [self.at[0] + u * cos - v * sin, self.at[1] + u * sin + v * cos];
        match self.kind {
            Kind::Person => (0..24)
                .map(|k| {
                    let a = k as f32 * TAU / 24.0;
                    to_world(self.half[0] * a.cos(), self.half[1] * a.sin())
                })
                .collect(),
            Kind::Object => [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .into_iter()
                .map(|(u, v)| to_world(u * self.half[0], v * self.half[1]))
                .collect(),
        }
    }

    /// Where a ray from the arm's base along `dir` (a unit vector) first meets it.
    fn hit(&self, dir: [f32; 2]) -> Option<f32> {
        // Into its own frame: the ray starts at -at, turned by -heading.
        let (sin, cos) = (-self.heading).sin_cos();
        let turn = |v: [f32; 2]| [v[0] * cos - v[1] * sin, v[0] * sin + v[1] * cos];
        let o = turn([-self.at[0], -self.at[1]]);
        let d = turn(dir);
        match self.kind {
            Kind::Person => {
                // An ellipse: scaled to a circle of radius 1.
                let (o, d) = (
                    [o[0] / self.half[0], o[1] / self.half[1]],
                    [d[0] / self.half[0], d[1] / self.half[1]],
                );
                let a = d[0] * d[0] + d[1] * d[1];
                let b = 2.0 * (o[0] * d[0] + o[1] * d[1]);
                let c = o[0] * o[0] + o[1] * o[1] - 1.0;
                let disc = b * b - 4.0 * a * c;
                if disc < 0.0 {
                    return None;
                }
                let t = (-b - disc.sqrt()) / (2.0 * a);
                (t > 0.0).then_some(t)
            }
            Kind::Object => slab(o, d, [-self.half[0], -self.half[1]], [self.half[0], self.half[1]]),
        }
    }
}

/// Where a ray from `o` along `d` first meets the box from `lo` to `hi`, from outside it.
fn slab(o: [f32; 2], d: [f32; 2], lo: [f32; 2], hi: [f32; 2]) -> Option<f32> {
    let (mut near, mut far) = (f32::NEG_INFINITY, f32::INFINITY);
    for k in 0..2 {
        if d[k].abs() < 1e-9 {
            if o[k] < lo[k] || o[k] > hi[k] {
                return None;
            }
        } else {
            let (a, b) = ((lo[k] - o[k]) / d[k], (hi[k] - o[k]) / d[k]);
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
    }
    (near <= far && near > 0.0).then_some(near)
}

/// The cell round the arm, simulated: its walls, the booth, and whoever and whatever is in it.
pub struct World {
    /// Where the arm stands: the walls, the doorways, the booth and the rest.
    pub site: Site,
    pub bodies: Vec<Body>,
    /// People come and go by themselves, now and then.
    pub traffic: bool,
    /// The scanner has failed: no scans come.
    pub fault: bool,
    seed: u64,
    t: f64,
    next_visit: f64,
}

impl World {
    pub fn new(site: Site, seed: u64) -> World {
        World {
            site,
            bodies: Vec::new(),
            traffic: false,
            fault: false,
            seed: seed | 1,
            t: 0.0,
            next_visit: 2.0,
        }
    }

    /// A number from 0 to 1, the same ones every time for the same seed.
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }

    fn gauss(&mut self) -> f32 {
        let (u, v) = (self.rand().max(1e-6), self.rand());
        (-2.0 * u.ln()).sqrt() * (TAU * v).cos()
    }

    fn between(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.rand()
    }

    /// Whether a person may stand at `p`: on the floor, clear of its walls, of the booth, of
    /// what stands fixed on it and of the arm's platform, and not where the arm's base is.
    fn walkable(&self, p: [f32; 2]) -> bool {
        let [x0, x1, y0, y1] = self.site.walls;
        p[0] > x0 + 0.2 && p[0] < x1 - 0.2 && p[1] > y0 + 0.2 && p[1] < y1 - 0.2 && self.free(p, 0.3)
    }

    /// Whether `p` is clear, by `spare`, of everything that stands on the floor (the walls
    /// aside): the booth, the fixed things, the arm's platform and its base.
    fn free(&self, p: [f32; 2], spare: f32) -> bool {
        let site = &self.site;
        let in_booth = site.booth.is_some_and(|[front, left, right]| {
            p[0] >= front - spare && p[1] <= left + spare && p[1] >= -right - spare
        });
        !in_booth
            && p[0].hypot(p[1]) > site.base_r + spare
            && !site.fixed.iter().any(|(lo, hi, _)| Site::in_box(p, *lo, *hi, spare))
            && !site.keep_clear.iter().any(|(lo, hi)| Site::in_box(p, *lo, *hi, spare))
    }

    /// Whether someone can walk straight from `a` to `b` without coming nearer the arm than
    /// `least`, and clear of everything that stands on the floor.
    fn clear_way(&self, a: [f32; 2], b: [f32; 2], least: f32) -> bool {
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (long / 0.1).ceil().max(1.0) as usize;
        (0..=n).all(|k| {
            let s = k as f32 / n as f32;
            let p = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
            p[0].hypot(p[1]) >= least && self.free(p, 0.3)
        })
    }

    /// A doorway picked by chance: a point outside it, where someone comes from or goes to,
    /// and one just inside it.
    fn doorway(&mut self) -> Option<([f32; 2], [f32; 2])> {
        if self.site.doors.is_empty() {
            return None;
        }
        let k = (self.rand() * self.site.doors.len() as f32) as usize % self.site.doors.len();
        let door = self.site.doors[k];
        Some((self.site.door_at(&door, -0.7), self.site.door_at(&door, 0.6)))
    }

    /// Whether someone walking straight from `a` to `b` is in the scanner's sight wherever
    /// they are within `within` of the arm: nothing fixed hides them from it there.
    fn seen_way(&self, a: [f32; 2], b: [f32; 2], within: f32) -> bool {
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (long / 0.1).ceil().max(1.0) as usize;
        (0..=n).all(|k| {
            let s = k as f32 / n as f32;
            let p = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
            p[0].hypot(p[1]) > within || self.site.in_sight(p)
        })
    }

    /// A person comes in by a door to a spot inside the protective field (where a person
    /// working at the cell might come to look), stands there a few seconds watching the arm,
    /// and goes out by a door. They keep where the scanner can see them: nobody is sent to
    /// stand behind a cabinet.
    pub fn send_person(&mut self, fields: &Fields) {
        let least = self.site.base_r + 0.3;
        // Where they come to stand: in the protective field beyond the arm's reach; with the
        // field set nearer than the reach, wherever in it a person can stand; and with a field
        // so small that nobody can stand in it at all, as near it as they can get.
        let rings = [
            ((fields.reach + 0.1).min(fields.protect - 0.3), fields.protect - 0.08, 0.7, 80),
            (least + 0.2, fields.protect - 0.08, 1.7, 160),
            (fields.protect, fields.protect + 1.2, 1.7, 160),
        ];
        for (from_r, to_r, spread, tries) in rings {
            if to_r <= from_r.max(least) {
                continue;
            }
            for _ in 0..tries {
                let (Some((from, come)), Some((out, go))) = (self.doorway(), self.doorway()) else {
                    return;
                };
                // (Towards the door they came by, more or less: they walk up to the arm.)
                let towards = come[1].atan2(come[0]) + self.between(-spread, spread);
                let r = self.between(from_r.max(least), to_r);
                let spot = [r * towards.cos(), r * towards.sin()];
                if self.walkable(spot)
                    && self.site.in_sight(spot)
                    && self.clear_way(come, spot, least)
                    && self.clear_way(spot, go, least)
                    && self.seen_way(come, spot, fields.warn)
                    && self.seen_way(spot, go, fields.warn)
                {
                    let speed = self.between(1.0, 1.5);
                    let linger = self.between(3.0, 6.0);
                    self.bodies.push(Body::person(
                        from,
                        Walk {
                            points: vec![from, come, spot, go, out],
                            next: 1,
                            speed,
                            stop_at: Some(2),
                            linger,
                        },
                    ));
                    return;
                }
            }
        }
    }

    /// A person walks across the floor from one door to another, never nearer the arm than the
    /// warning field: nothing should be held up for them.
    pub fn pass_by(&mut self, fields: &Fields) {
        for _ in 0..120 {
            let (Some((from, come)), Some((out, go))) = (self.doorway(), self.doorway()) else {
                return;
            };
            let towards = self.open_angle();
            let d = self.between(fields.warn + 0.2, fields.warn + 1.2);
            let mid = [d * towards.cos(), d * towards.sin()];
            let least = fields.warn + 0.15;
            if come != go && self.walkable(mid) && self.clear_way(come, mid, least) && self.clear_way(mid, go, least) {
                let speed = self.between(1.0, 1.6);
                self.bodies.push(Body::person(
                    from,
                    Walk {
                        points: vec![from, come, mid, go, out],
                        next: 1,
                        speed,
                        stop_at: None,
                        linger: 0.0,
                    },
                ));
                return;
            }
        }
    }

    /// An angle from the arm that points away from the booth, to the sides or behind.
    fn open_angle(&mut self) -> f32 {
        // (From 70° on the left round behind the arm to 70° on its right.)
        let a = self.between(70f32.to_radians(), 290f32.to_radians());
        a.rem_euclid(TAU)
    }

    /// Something is put down: a box of some size, somewhere between the arm and the walls,
    /// inside the fields or outside them.
    pub fn drop_object(&mut self, fields: &Fields) {
        for _ in 0..60 {
            let towards = self.between(0.0, TAU);
            let r = self.between(fields.reach * 0.7, fields.warn + 0.3 + self.site.things[1]);
            let at = [r * towards.cos(), r * towards.sin()];
            let [least, most] = self.site.things;
            let half = [self.between(least, most), self.between(least, most)];
            let big = half[0].hypot(half[1]);
            let [x0, x1, y0, y1] = self.site.walls;
            // (Put down where the scanner can see it, when it is put down in a field.)
            if self.free(at, big + 0.1)
                && (r > fields.warn + big || self.site.in_sight(at))
                && at[0] > x0 + 0.2 + big
                && at[0] < x1 - 0.2 - big
                && at[1] > y0 + 0.2 + big
                && at[1] < y1 - 0.2 - big
            {
                let heading = self.between(0.0, TAU);
                let [low, high] = self.site.things_tall;
                let tall = self.between(low, high);
                self.bodies.push(Body {
                    kind: Kind::Object,
                    at,
                    heading,
                    half,
                    tall,
                    walking: false,
                    stride: 0.0,
                    walk: None,
                });
                return;
            }
        }
    }

    /// Everyone and everything out of the cell.
    pub fn clear(&mut self) {
        self.bodies.clear();
    }

    /// `dt` seconds pass: people walk, stand and go; and now and then someone comes in by
    /// themselves, when people are let come and go.
    pub fn step(&mut self, dt: f32, fields: &Fields) {
        self.t += dt as f64;
        for body in &mut self.bodies {
            let Some(walk) = body.walk.as_mut() else {
                continue;
            };
            body.walking = false;
            if walk.next >= walk.points.len() {
                continue;
            }
            if walk.stop_at == Some(walk.next - 1) && walk.linger > 0.0 {
                // (Standing there, they turn to watch the arm.)
                walk.linger -= dt;
                let want = (-body.at[1]).atan2(-body.at[0]);
                let turn = (want - body.heading + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
                body.heading += turn.clamp(-3.0 * dt, 3.0 * dt);
                continue;
            }
            let to = walk.points[walk.next];
            let d = [to[0] - body.at[0], to[1] - body.at[1]];
            let left = d[0].hypot(d[1]);
            let step = walk.speed * dt;
            if left > 1e-6 {
                // (They turn into the way they walk, not all at once.)
                let want = d[1].atan2(d[0]);
                let turn = (want - body.heading + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI;
                body.heading += turn.clamp(-6.0 * dt, 6.0 * dt);
            }
            body.walking = true;
            body.stride = (body.stride + left.min(step) * TAU / STRIDE_M).rem_euclid(TAU);
            if left <= step {
                body.at = to;
                walk.next += 1;
            } else {
                body.at = [body.at[0] + d[0] / left * step, body.at[1] + d[1] / left * step];
            }
        }
        self.bodies.retain(|b| {
            b.walk
                .as_ref()
                .is_none_or(|w| w.next < w.points.len())
        });
        if self.traffic && self.t >= self.next_visit {
            let people = self.bodies.iter().filter(|b| b.kind == Kind::Person).count();
            if people < 3 {
                if self.rand() < 0.35 {
                    self.send_person(fields);
                } else {
                    self.pass_by(fields);
                }
            }
            self.next_visit = self.t + self.between(5.0, 12.0) as f64;
        }
    }

    /// One scan, beam by beam, as the scanner would send it: the nearest thing each beam meets,
    /// with its noise; nothing on some beams, and a stray return on a few. None while the
    /// scanner has failed.
    pub fn scan(&mut self, at: f64) -> Option<Scan> {
        if self.fault {
            return None;
        }
        let mut ranges = Vec::with_capacity(BEAMS);
        for beam in 0..BEAMS {
            let (sin, cos) = beam_angle(beam).sin_cos();
            let dir = [cos, sin];
            // The fixed cell: its walls from inside, the booth, what stands on the floor.
            let mut nearest = self.site.still_along(dir);
            for body in &self.bodies {
                if let Some(t) = body.hit(dir) {
                    nearest = nearest.min(t);
                }
            }
            let roll = self.rand();
            let range = if roll < DROPOUT {
                f32::NAN
            } else if roll < DROPOUT + SPECKLE {
                self.between(RANGE_LEAST_M, nearest.min(3.0))
            } else {
                nearest + NOISE_M * self.gauss()
            };
            ranges.push(if (RANGE_LEAST_M..=RANGE_MOST_M).contains(&range) {
                range
            } else {
                f32::NAN
            });
        }
        Some(Scan { at, ranges })
    }
}

// -- the guard ----------------------------------------------------------------------------

/// One scan: a range for every beam, in order round from straight ahead (NaN: nothing came
/// back), and when it was taken (seconds, the control loop's clock).
#[derive(Clone, Debug)]
pub struct Scan {
    pub at: f64,
    pub ranges: Vec<f32>,
}

/// Points next to each other in a scan, taken to be one thing.
#[derive(Clone, Debug)]
pub struct Cluster {
    /// (Kept for whoever reads the scans while the real LiDAR is brought up.)
    #[allow(dead_code)]
    pub points: Vec<[f32; 2]>,
    /// The nearest of them to the arm's base, and how far its two ends are apart (metres).
    pub nearest: f32,
    pub size: f32,
    /// The innermost field any of it is in.
    pub zone: Zone,
}

/// Why the arm is held.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// Something is inside the protective field: how wide it is, and how near the arm.
    Inside { size: f32, distance: f32 },
    /// No scans are coming.
    Silent,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Clear,
    Warning { distance: f32 },
    Stopped(Why),
}

/// Decides from scans alone whether the arm may move.
pub struct Guard {
    pub verdict: Verdict,
    /// Scans running with something inside the protective field, and inside the warning field.
    inside: u32,
    near: u32,
    /// Since when the protective field has been clear, while held.
    clear_since: Option<f64>,
    /// When the last scan came (or the guard was started).
    last: f64,
    /// The last scan's points and clusters, for the picture.
    pub points: Vec<([f32; 2], Zone)>,
    pub clusters: Vec<Cluster>,
    /// The empty floor, beam by beam, as it was learnt (see `learn`): a reading that far or
    /// further is the cell itself, and no one. Empty: nothing was learnt, and only the booth
    /// is known to be fixed.
    still: Vec<f32>,
}

impl Guard {
    pub fn new(t: f64) -> Guard {
        Guard {
            verdict: Verdict::Clear,
            inside: 0,
            near: 0,
            clear_since: None,
            last: t,
            points: Vec::new(),
            clusters: Vec::new(),
            still: Vec::new(),
        }
    }

    /// The empty floor, a range for every beam: what stands fixed in the fields (a cabinet, a
    /// column, a wall the field reaches) is learnt once, with nobody about, and is no one from
    /// then on. Whoever stands in front of any of it is nearer than it, and is seen as ever.
    pub fn learn(&mut self, still: Vec<f32>) {
        self.still = still;
    }

    pub fn holds(&self) -> bool {
        matches!(self.verdict, Verdict::Stopped(_))
    }

    /// A scan came.
    pub fn take(&mut self, scan: &Scan, fields: &Fields) {
        self.last = scan.at;
        self.points = scan
            .ranges
            .iter()
            .enumerate()
            .filter(|(_, r)| r.is_finite())
            .map(|(beam, r)| {
                let p = point(beam, *r);
                let zone = match fields.zone(p) {
                    Zone::Protect | Zone::Warn if is_still(&self.still, beam, *r) => Zone::Booth,
                    zone => zone,
                };
                (p, zone)
            })
            .collect();
        self.clusters = clusters(scan, fields, &self.still);
        let inside = self
            .clusters
            .iter()
            .filter(|c| c.zone == Zone::Protect)
            .min_by(|a, b| a.nearest.total_cmp(&b.nearest));
        let near = self
            .clusters
            .iter()
            .filter(|c| matches!(c.zone, Zone::Protect | Zone::Warn))
            .map(|c| c.nearest)
            .fold(f32::INFINITY, f32::min);
        self.inside = if inside.is_some() { self.inside + 1 } else { 0 };
        self.near = if near.is_finite() { self.near + 1 } else { 0 };
        match inside {
            Some(c) if self.inside >= CONFIRM_SCANS => {
                self.verdict = Verdict::Stopped(Why::Inside {
                    size: c.size,
                    distance: c.nearest,
                });
                self.clear_since = None;
            }
            Some(c) if self.holds() => {
                // (Still there: the arm stays held, and the figures follow it.)
                if let Verdict::Stopped(Why::Inside { .. }) = self.verdict {
                    self.verdict = Verdict::Stopped(Why::Inside {
                        size: c.size,
                        distance: c.nearest,
                    });
                }
                self.clear_since = None;
            }
            _ if self.holds() => {
                let since = *self.clear_since.get_or_insert(scan.at);
                if scan.at - since >= CLEAR_S - 1e-6 {
                    self.clear_since = None;
                    self.verdict = self.free(near);
                }
            }
            _ => self.verdict = self.free(near),
        }
    }

    fn free(&self, near: f32) -> Verdict {
        if self.near >= CONFIRM_SCANS && near.is_finite() {
            Verdict::Warning { distance: near }
        } else {
            Verdict::Clear
        }
    }

    /// Time passes (the control loop's clock): a scanner that has gone quiet holds the arm.
    pub fn watch(&mut self, t: f64) {
        if t - self.last > SILENT_S && self.verdict != Verdict::Stopped(Why::Silent) {
            self.verdict = Verdict::Stopped(Why::Silent);
            self.clear_since = None;
            self.points.clear();
            self.clusters.clear();
        }
    }
}

/// Whether a reading of `range` on `beam` is the fixed cell, as the empty floor was learnt.
fn is_still(still: &[f32], beam: usize, range: f32) -> bool {
    still.get(beam).is_some_and(|s| range >= s - FIXED_SPARE_M)
}

/// The scan's points grouped into things: beams next to each other whose points are less than
/// `CLUSTER_GAP_M` apart, at least `CLUSTER_LEAST` of them. The arm's own base, the booth and
/// what was learnt standing on the empty floor (`still`) are left out.
pub fn clusters(scan: &Scan, fields: &Fields, still: &[f32]) -> Vec<Cluster> {
    let n = scan.ranges.len();
    let at = |beam: usize| -> Option<[f32; 2]> {
        let r = scan.ranges[beam % n];
        if !r.is_finite() {
            return None;
        }
        if is_still(still, beam % n, r) {
            return None;
        }
        let p = point(beam % n, r);
        match fields.zone(p) {
            Zone::Own | Zone::Booth => None,
            _ => Some(p),
        }
    };
    // Begin where a cluster cannot run on from the end of the scan round to its start.
    let start = (0..n)
        .find(|b| at(*b).is_none())
        .unwrap_or(0);
    let mut out = Vec::new();
    let mut run: Vec<[f32; 2]> = Vec::new();
    let close = |run: &mut Vec<[f32; 2]>, out: &mut Vec<Cluster>| {
        if run.len() >= CLUSTER_LEAST {
            let nearest = run
                .iter()
                .map(|p| p[0].hypot(p[1]))
                .fold(f32::INFINITY, f32::min);
            let (a, b) = (run[0], run[run.len() - 1]);
            let size = (a[0] - b[0]).hypot(a[1] - b[1]);
            let zone = run
                .iter()
                .map(|p| fields.zone(*p))
                .min_by_key(|z| match z {
                    Zone::Protect => 0,
                    Zone::Warn => 1,
                    _ => 2,
                })
                .unwrap_or(Zone::Outside);
            out.push(Cluster {
                points: std::mem::take(run),
                nearest,
                size,
                zone,
            });
        }
        run.clear();
    };
    for k in 1..=n {
        match at(start + k) {
            Some(p) => {
                if let Some(last) = run.last() {
                    if (p[0] - last[0]).hypot(p[1] - last[1]) > CLUSTER_GAP_M {
                        close(&mut run, &mut out);
                    }
                }
                run.push(p);
            }
            None => close(&mut run, &mut out),
        }
    }
    close(&mut run, &mut out);
    out
}

/// What the window draws: the fields, the last scan, what is really in the cell (it is a
/// simulation), and what the guard made of it.
#[derive(Clone, Debug)]
pub struct Picture {
    pub fields: Fields,
    pub site: Site,
    /// The last scan's points (shared: the picture is given out between scans too, with where
    /// everyone has walked to since, and the points are not copied each time).
    pub points: std::sync::Arc<Vec<([f32; 2], Zone)>>,
    pub bodies: Vec<BodyView>,
    pub verdict: Verdict,
    pub traffic: bool,
    pub fault: bool,
    pub scans: u64,
    /// The LiDAR is what holds the arm stopped (not a person's STOP).
    pub holding: bool,
}

/// Someone or something on the floor, for the picture.
#[derive(Clone, Debug)]
pub struct BodyView {
    pub kind: Kind,
    pub at: [f32; 2],
    pub heading: f32,
    pub half: [f32; 2],
    pub tall: f32,
    pub outline: Vec<[f32; 2]>,
    pub walking: bool,
    pub stride: f32,
    /// The innermost field any of it is in.
    pub zone: Zone,
}

impl BodyView {
    pub fn of(body: &Body, fields: &Fields) -> BodyView {
        let outline = body.outline();
        let zone = outline
            .iter()
            .map(|p| fields.zone(*p))
            .min_by_key(|z| match z {
                Zone::Own | Zone::Protect => 0,
                Zone::Warn => 1,
                _ => 2,
            })
            .unwrap_or(Zone::Outside);
        BodyView {
            kind: body.kind,
            at: body.at,
            heading: body.heading,
            half: body.half,
            tall: body.tall,
            outline,
            walking: body.walking,
            stride: body.stride,
            zone,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> Fields {
        Fields::around(0.46, Some([0.45, 0.45, 0.68]))
    }

    /// Scans of the world every tenth of a second for `seconds`, given to a guard: the verdict
    /// after each.
    fn watch(world: &mut World, guard: &mut Guard, fields: &Fields, t: &mut f64, seconds: f64) -> Vec<Verdict> {
        let mut seen = Vec::new();
        let end = *t + seconds;
        while *t < end - 1e-9 {
            for _ in 0..10 {
                *t += 0.01;
                world.step(0.01, fields);
                guard.watch(*t);
            }
            if let Some(scan) = world.scan(*t) {
                guard.take(&scan, fields);
            }
            guard.watch(*t);
            seen.push(guard.verdict.clone());
        }
        seen
    }

    #[test]
    fn the_fields_are_the_reach_and_what_a_person_walking_in_covers_before_the_arm_has_stopped() {
        let f = fields();
        // T: two scans (0.2 s), the loop (0.02 s), the arm coming to a stand (0.1 s).
        assert!((f.response_s - 0.32).abs() < 1e-6);
        // S = reach + K × T + the LiDAR's own error: 0.46 + 1.6 × 0.32 + 0.03.
        assert!((f.protect - (0.46 + 0.512 + 0.03)).abs() < 1e-5, "{}", f.protect);
        assert!((f.warn - f.protect - 0.3).abs() < 1e-6);
        assert_eq!(f.zone([0.05, 0.0]), Zone::Own);
        assert_eq!(f.zone([0.6, 0.0]), Zone::Booth);
        assert_eq!(f.zone([-0.6, 0.0]), Zone::Protect);
        assert_eq!(f.zone([0.0, 1.2]), Zone::Warn);
        assert_eq!(f.zone([0.0, -1.5]), Zone::Outside);
    }

    #[test]
    fn an_empty_cell_never_holds_the_arm_however_long_it_is_watched() {
        // The walls, the booth, the noise, the gaps and the stray returns: ten minutes of
        // scans of an empty cell, and the arm is never held nor warned for.
        let f = fields();
        let mut world = World::new(Site::bench(f.booth), 7);
        let mut guard = Guard::new(0.0);
        let mut t = 0.0;
        let seen = watch(&mut world, &mut guard, &f, &mut t, 600.0);
        assert!(seen.iter().all(|v| *v == Verdict::Clear), "{:?}", seen.iter().find(|v| **v != Verdict::Clear));
    }

    #[test]
    fn a_person_walking_in_holds_the_arm_before_they_could_reach_anything_it_can() {
        // Wherever they come in from and stand, at whatever walking pace: held by the time they
        // are within the reach plus what they cover in the stopping time, and held for as long
        // as they are inside; free a second after they have gone.
        let f = fields();
        for seed in 1..60u64 {
            let mut world = World::new(Site::bench(f.booth), seed * 7919);
            let mut guard = Guard::new(0.0);
            let mut t = 0.0;
            world.send_person(&f);
            assert_eq!(world.bodies.len(), 1, "seed {seed}");
            let mut was_held = false;
            let mut gone_at = None;
            while t < 30.0 {
                for _ in 0..10 {
                    t += 0.01;
                    world.step(0.01, &f);
                }
                if let Some(scan) = world.scan(t) {
                    guard.take(&scan, &f);
                }
                let Some(person) = world.bodies.first() else {
                    gone_at.get_or_insert(t);
                    continue;
                };
                // The nearest of the person's body to the arm.
                let nearest = person.nearest();
                // Inside the reach plus a stopping time's walk (less a scan's worth of walking
                // and the noise): the arm must already be held.
                if nearest < f.reach + APPROACH_M_S * ARM_STOP_S {
                    assert!(guard.holds(), "seed {seed}: {nearest:.2} m from the arm and not held");
                }
                was_held |= guard.holds();
            }
            assert!(was_held, "seed {seed}");
            let gone = gone_at.expect("they left");
            assert!(!guard.holds(), "seed {seed}: still held at {t:.1}, gone at {gone:.1}");
        }
    }

    #[test]
    fn a_person_passing_outside_the_fields_holds_nothing_up() {
        let f = fields();
        for seed in 1..40u64 {
            let mut world = World::new(Site::bench(f.booth), seed * 104_729);
            let mut guard = Guard::new(0.0);
            let mut t = 0.0;
            world.pass_by(&f);
            assert_eq!(world.bodies.len(), 1, "seed {seed}: no way past was found");
            let seen = watch(&mut world, &mut guard, &f, &mut t, 16.0);
            assert!(seen.iter().all(|v| !matches!(v, Verdict::Stopped(_))), "seed {seed}: {seen:?}");
            assert!(world.bodies.is_empty(), "seed {seed}: still on the floor after 16 s");
        }
    }

    #[test]
    fn an_object_put_down_inside_holds_the_arm_until_it_is_taken_away_and_one_outside_does_not() {
        let f = fields();
        let (mut inside, mut outside) = (0, 0);
        for seed in 1..80u64 {
            let mut world = World::new(Site::bench(f.booth), seed * 15_485_863);
            let mut guard = Guard::new(0.0);
            let mut t = 0.0;
            world.drop_object(&f);
            let object = world.bodies[0].clone();
            let nearest = object
                .outline()
                .iter()
                .map(|p| p[0].hypot(p[1]))
                .fold(f32::INFINITY, f32::min);
            let seen = watch(&mut world, &mut guard, &f, &mut t, 1.0);
            // (Seen from the arm, the side of a box towards it is nearer than its corners: what
            // is well inside is held for, what is well outside is not.)
            if nearest < f.protect - 0.05 {
                inside += 1;
                assert!(guard.holds(), "seed {seed}: {object:?}, {seen:?}");
                world.clear();
                let seen = watch(&mut world, &mut guard, &f, &mut t, 0.9);
                assert!(guard.holds(), "held for a second after: {seen:?}");
                watch(&mut world, &mut guard, &f, &mut t, 0.5);
                assert!(!guard.holds());
            } else if nearest > f.protect + 0.08 {
                outside += 1;
                assert!(seen.iter().all(|v| !matches!(v, Verdict::Stopped(_))), "seed {seed}: {seen:?}");
            }
        }
        assert!(inside > 10 && outside > 10, "{inside} in, {outside} out");
    }

    /// A person standing still at `at`, facing the arm.
    fn standing(at: [f32; 2]) -> Body {
        Body {
            kind: Kind::Person,
            at,
            heading: (-at[1]).atan2(-at[0]),
            half: [0.13, 0.22],
            tall: PERSON_TALL_M,
            walking: false,
            stride: 0.0,
            walk: None,
        }
    }

    #[test]
    fn what_stands_fixed_in_the_danger_zone_is_learnt_and_is_no_one_and_whoever_steps_in_front_of_it_is_seen() {
        let f = fields();
        // A cabinet beside the arm, well inside the danger zone, taller than the scan plane;
        // and a pallet nearer still, lying under the plane.
        let mut site = Site::bench(f.booth);
        site.fixed.push(([-0.3, 0.55], [0.1, 0.8], 0.5));
        site.fixed.push(([-0.6, -0.5], [-0.3, -0.2], 0.08));
        assert_eq!(site.scanned().count(), 1, "the pallet lies under the scan");
        // A scanner that was never taught the floor takes the cabinet for someone, for good.
        let mut world = World::new(site.clone(), 7);
        let mut untaught = Guard::new(0.0);
        let mut t = 0.0;
        watch(&mut world, &mut untaught, &f, &mut t, 1.0);
        assert!(untaught.holds(), "an unlearnt cabinet in the zone holds the arm");
        // Taught the empty floor, it holds nothing however long it is watched, and the
        // cabinet's points are the cell's, not the danger zone's.
        let mut guard = Guard::new(0.0);
        guard.learn(site.still());
        let mut t = 0.0;
        let seen = watch(&mut world, &mut guard, &f, &mut t, 120.0);
        assert!(seen.iter().all(|v| *v == Verdict::Clear), "{:?}", seen.iter().find(|v| **v != Verdict::Clear));
        // (A stray return or two aside: see `SPECKLE`.)
        let strays = guard.points.iter().filter(|(_, zone)| matches!(zone, Zone::Protect | Zone::Warn)).count();
        assert!(strays <= 4, "{strays} points in the zones on an empty floor");
        assert!(guard.points.iter().filter(|(p, zone)| *zone == Zone::Booth && p[1] > 0.5 && p[0] < 0.15).count() > 20);
        // Someone steps in front of the cabinet: nearer than it, and seen as ever.
        world.bodies.push(standing([-0.1, 0.35]));
        watch(&mut world, &mut guard, &f, &mut t, 0.3);
        assert!(guard.holds(), "{:?}", guard.verdict);
        // They go: a second later the arm goes on.
        world.clear();
        watch(&mut world, &mut guard, &f, &mut t, 1.2);
        assert!(!guard.holds());
        // Behind the cabinet is where the scanner cannot see, and nobody is sent to stand
        // there, nor anything put down there.
        assert!(!site.in_sight([-0.15, 0.95]) && site.in_sight([-0.1, 0.35]) && site.in_sight([-0.9, 0.0]));
        for seed in 1..60u64 {
            let mut world = World::new(site.clone(), seed * 2_654_435_761);
            world.send_person(&f);
            world.drop_object(&f);
            let mut guard = Guard::new(0.0);
            guard.learn(site.still());
            let mut t = 0.0;
            for _ in 0..200 {
                watch(&mut world, &mut guard, &f, &mut t, 0.1);
                for body in &world.bodies {
                    let r = body.at[0].hypot(body.at[1]);
                    assert!(r > f.warn || site.in_sight(body.at), "seed {seed}: {body:?} hidden in the fields");
                }
            }
        }
    }

    #[test]
    fn the_danger_zone_set_by_hand_is_the_one_the_arm_is_held_by_and_someone_can_always_be_sent_in() {
        let advised = fields();
        // Set by hand, the warning zone goes with it; what the standard says is kept.
        let wide = advised.with_protect(1.6);
        assert!((wide.protect - 1.6).abs() < 1e-6 && (wide.warn - 1.9).abs() < 1e-6);
        assert_eq!(wide.advised, advised.protect);
        assert_eq!(advised.with_protect(0.2).protect, PROTECT_LEAST_M);
        assert_eq!(advised.with_protect(40.0).protect, PROTECT_MOST_M);
        // Someone 1.3 m from the arm: outside the zone as the standard has it, inside it as
        // it is set.
        for (f, held) in [(advised, false), (wide, true)] {
            let mut world = World::new(Site::bench(f.booth), 11);
            let mut guard = Guard::new(0.0);
            guard.learn(world.site.still());
            let mut t = 0.0;
            world.bodies.push(standing([-1.5, 0.0]));
            watch(&mut world, &mut guard, &f, &mut t, 1.0);
            assert_eq!(guard.holds(), held, "protect {}: {:?}", f.protect, guard.verdict);
        }
        // However it is set, someone can be sent in: into the zone where there is room to
        // stand in it (and then the arm is held while they are there).
        for metres in [1.0f32, 1.3, 1.6, 2.0] {
            let f = advised.with_protect(metres);
            let mut sent = 0;
            for seed in 1..30u64 {
                let mut world = World::new(Site::bench(f.booth), seed * 40_503);
                let mut guard = Guard::new(0.0);
                guard.learn(world.site.still());
                let mut t = 0.0;
                world.send_person(&f);
                if world.bodies.is_empty() {
                    continue;
                }
                sent += 1;
                let seen = watch(&mut world, &mut guard, &f, &mut t, 14.0);
                assert!(
                    seen.iter().any(|v| matches!(v, Verdict::Stopped(_))),
                    "zone {metres} m, seed {seed}: nobody was seen"
                );
                assert!(world.bodies.is_empty() && !guard.holds(), "zone {metres} m, seed {seed}");
            }
            assert!(sent >= 25, "zone {metres} m: sent {sent} of 29");
        }
    }

    #[test]
    fn a_scanner_that_goes_quiet_holds_the_arm_and_lets_it_go_a_second_after_it_is_back() {
        let f = fields();
        let mut world = World::new(Site::bench(f.booth), 3);
        let mut guard = Guard::new(0.0);
        let mut t = 0.0;
        watch(&mut world, &mut guard, &f, &mut t, 1.0);
        assert_eq!(guard.verdict, Verdict::Clear);
        world.fault = true;
        let seen = watch(&mut world, &mut guard, &f, &mut t, 0.5);
        assert_eq!(seen.last(), Some(&Verdict::Stopped(Why::Silent)));
        // (Held within the silence allowed, three and a half scans.)
        assert!(seen.iter().take(3).all(|v| *v == Verdict::Clear), "{seen:?}");
        world.fault = false;
        watch(&mut world, &mut guard, &f, &mut t, 0.8);
        assert!(guard.holds());
        watch(&mut world, &mut guard, &f, &mut t, 0.4);
        assert_eq!(guard.verdict, Verdict::Clear);
    }

    #[test]
    fn a_single_stray_return_inside_is_not_a_person() {
        let f = fields();
        let mut guard = Guard::new(0.0);
        let mut ranges = vec![f32::NAN; BEAMS];
        for _ in 0..5 {
            ranges[200] = 0.5;
            guard.take(&Scan { at: 0.1, ranges: ranges.clone() }, &f);
        }
        assert_eq!(guard.verdict, Verdict::Clear);
        // Three beams next to each other, twice running: a thing.
        for b in 199..=201 {
            ranges[b] = 0.5;
        }
        guard.take(&Scan { at: 0.2, ranges: ranges.clone() }, &f);
        assert_eq!(guard.verdict, Verdict::Clear);
        guard.take(&Scan { at: 0.3, ranges: ranges.clone() }, &f);
        assert!(guard.holds());
    }

    #[test]
    fn people_coming_and_going_by_themselves_hold_the_arm_only_while_one_is_inside() {
        let f = fields();
        let mut world = World::new(Site::bench(f.booth), 99);
        world.traffic = true;
        let mut guard = Guard::new(0.0);
        let mut t = 0.0;
        let mut held_s = 0.0;
        let mut wrongly = 0;
        for _ in 0..3000 {
            for _ in 0..10 {
                t += 0.01;
                world.step(0.01, &f);
            }
            if let Some(scan) = world.scan(t) {
                guard.take(&scan, &f);
            }
            let someone_inside = world.bodies.iter().any(|b| {
                b.outline().iter().any(|p| f.zone(*p) == Zone::Protect)
            });
            if guard.holds() {
                held_s += 0.1;
                // Held with no one inside: only in the second after someone has left.
                if !someone_inside {
                    wrongly += 1;
                }
            }
        }
        assert!(held_s > 10.0, "{held_s}");
        // (Each visit leaves a second's hold behind it: never more than that.)
        assert!((wrongly as f32) * 0.1 < held_s * 0.5, "{wrongly} scans held with no one inside, of {held_s} s");
    }
}
