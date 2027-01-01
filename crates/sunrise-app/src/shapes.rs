//! Turns the state of the launch into triangles.

use glam::{DVec3, Vec3, Vec4};
use sunrise_sim::envelope::{RINGS, SEAMS, SEGMENTS, point, seam_points};
use sunrise_sim::{
    Controls, World,
    forecast::Forecast,
    world::{CORD_SEGMENTS, wind_at},
};

/// Position, normal, color, gloss.
pub const FLOATS_PER_VERTEX: usize = 10;

// Colors follow photos of a real one: clear film dusted with charcoal, dark tape on the seams,
// a light blue cooler, and an orange parachute. The hoop is a thin carbon rod.
const FILM_GLOSS: f32 = 0.9;
const TAPE: Vec4 = Vec4::new(0.03, 0.03, 0.033, 0.6);
const TARP: Vec4 = Vec4::new(0.42, 0.44, 0.46, 0.15);
const FAN: Vec4 = Vec4::new(0.80, 0.80, 0.78, 0.2);
const FAN_INSIDE: Vec4 = Vec4::new(0.05, 0.05, 0.055, 0.1);
const FAN_BLADE: Vec4 = Vec4::new(0.30, 0.42, 0.52, 0.4);
const PARACHUTE: Vec4 = Vec4::new(0.90, 0.13, 0.02, 0.1);
const HOOP: Vec4 = Vec4::new(0.02, 0.02, 0.022, 0.5);
const STRING: Vec4 = Vec4::new(0.75, 0.68, 0.5, 0.0);
const PARACORD: Vec4 = Vec4::new(0.04, 0.16, 0.62, 0.05);
const FOAM: Vec4 = Vec4::new(0.10, 0.48, 0.68, 0.1);
const FOAM_LID: Vec4 = Vec4::new(0.16, 0.58, 0.78, 0.1);
const CAMERA: Vec4 = Vec4::new(0.03, 0.03, 0.035, 1.0);
const SKIN: Vec4 = Vec4::new(0.62, 0.42, 0.30, 0.05);
const SHIRT: Vec4 = Vec4::new(0.10, 0.28, 0.55, 0.0);
const TROUSERS: Vec4 = Vec4::new(0.16, 0.15, 0.13, 0.0);
const HAT: Vec4 = Vec4::new(0.70, 0.56, 0.30, 0.0);
const SOCK: Vec4 = Vec4::new(0.95, 0.30, 0.05, 0.0);
const SOCK_WHITE: Vec4 = Vec4::new(0.92, 0.92, 0.92, 0.0);
const POLE: Vec4 = Vec4::new(0.6, 0.6, 0.62, 0.3);

/// Instead of a gloss: leaves, a wire that must stay visible from afar, and something that is not really
/// there and needs no light.
pub const LEAVES: f32 = -1.0;
pub const WIRE: f32 = -2.0;
const GLOWS: f32 = -3.0;
const GOAL: Vec4 = Vec4::new(1.0, 1.0, 1.0, GLOWS);
const PATH_CLEAR: Vec4 = Vec4::new(0.10, 0.85, 0.25, GLOWS);
const PATH_CLOSE: Vec4 = Vec4::new(1.0, 0.55, 0.02, GLOWS);
const PATH_HITS: Vec4 = Vec4::new(1.0, 0.10, 0.04, GLOWS);

/// Two inches.
const TAPE_WIDTH_M: f32 = 0.0508;

#[derive(Default)]
pub struct Shapes {
    pub vertices: Vec<f32>,
    pub indices: Vec<u32>,
    /// Which of the indices are the balloon's film, which is see-through.
    pub film: std::ops::Range<u32>,
    /// The indices from here on are the predicted path, which casts no shadow.
    pub path_start: u32,
    pub origin: DVec3,
}

/// Where point `i` of the film lies across a fold, 0 on its ridge and 1 in its valley, and how deep the
/// fold is in metres. A wave of length L and height a takes up a part (pi a / L)^2 / 4 more film than
/// its length, so the slack gives the height.
fn fold(world: &World, i: usize) -> (f32, f32) {
    if i == 0 {
        return (0.0, 0.0);
    }
    let (ring, k) = ((i - 1) / SEGMENTS, (i - 1) % SEGMENTS);
    let side = |points: &[DVec3], s: usize| {
        points[point(ring, s) as usize].distance(points[point(ring, s + 1) as usize])
    };
    // Over four segments each way, so that the folds do not change from one to the next.
    let (mut wide, mut flat) = (0.0, 0.0);
    for s in k + SEGMENTS - 4..k + SEGMENTS + 4 {
        wide += side(world.film_points(), s);
        flat += side(&world.envelope().full_shape, s);
    }
    // Crumpled film on the ground has more slack than folds this regular can show.
    let slack = (flat / wide.max(1e-6) - 1.0).clamp(0.0, 0.1);
    let length = 2.0 * wide / 8.0;
    let uneven = 1.0 + 0.45 * (2.4 * k as f64).sin() * (1.1 * k as f64 + 1.0).cos();
    let depth = uneven * length * 2.0 * slack.sqrt() / std::f64::consts::PI;
    ((k % 2) as f32, depth as f32)
}

impl Shapes {
    pub fn clear(&mut self, origin: DVec3) {
        self.vertices.clear();
        self.indices.clear();
        self.path_start = u32::MAX;
        self.origin = origin;
    }

    fn next(&self) -> u32 {
        (self.vertices.len() / FLOATS_PER_VERTEX) as u32
    }

    fn local(&self, p: DVec3) -> Vec3 {
        (p - self.origin).as_vec3()
    }

    fn vertex(&mut self, p: Vec3, n: Vec3, color: Vec4) {
        self.vertices.extend([
            p.x, p.y, p.z, n.x, n.y, n.z, color.x, color.y, color.z, color.w,
        ]);
    }

    /// A tube along a path, with a radius at each point.
    pub fn tube(&mut self, path: &[(Vec3, f32)], sides: u32, color: impl Fn(usize) -> Vec4) {
        let start = self.next();
        let mut across = Vec3::ZERO;
        for (i, &(p, radius)) in path.iter().enumerate() {
            let before = path[i.saturating_sub(1)].0;
            let after = path[(i + 1).min(path.len() - 1)].0;
            let along = (after - before).normalize_or(Vec3::Z);
            // Carry the frame along the path so the tube does not twist.
            across = (across - along * across.dot(along))
                .try_normalize()
                .unwrap_or(along.any_orthonormal_vector());
            let up = along.cross(across);
            for s in 0..sides {
                let (sin, cos) = (std::f32::consts::TAU * s as f32 / sides as f32).sin_cos();
                let n = across * cos + up * sin;
                self.vertex(p + n * radius, n, color(i));
            }
        }
        for i in 0..path.len() as u32 - 1 {
            for s in 0..sides {
                let [a, b] = [start + i * sides + s, start + i * sides + (s + 1) % sides];
                self.indices
                    .extend([a, b, a + sides, b, b + sides, a + sides]);
            }
        }
    }

    /// A rod with round ends.
    pub fn capsule(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, color: Vec4) {
        let along = (b - a).normalize_or(Vec3::Z);
        let mut path = Vec::new();
        for i in 0..5 {
            let t = i as f32 / 4.0 * std::f32::consts::FRAC_PI_2;
            path.push((a - along * ra * t.cos(), (ra * t.sin()).max(1e-4)));
        }
        for i in 0..5 {
            let t = i as f32 / 4.0 * std::f32::consts::FRAC_PI_2;
            path.push((b + along * rb * t.sin(), (rb * t.cos()).max(1e-4)));
        }
        self.tube(&path, 12, |_| color);
    }

    /// An uneven ball.
    pub fn lump(&mut self, middle: Vec3, radius: f32, seed: f32, color: Vec4) {
        const AROUND: u32 = 10;
        const DOWN: u32 = 7;
        let start = self.next();
        for i in 0..=DOWN {
            let (sin, cos) = (std::f32::consts::PI * i as f32 / DOWN as f32).sin_cos();
            for s in 0..AROUND {
                let around = std::f32::consts::TAU * s as f32 / AROUND as f32;
                let n = Vec3::new(sin * around.cos(), sin * around.sin(), cos);
                let uneven =
                    (3.0 * around + 5.0 * cos + seed).sin() * (4.0 * cos + 2.0 * seed).cos();
                self.vertex(middle + n * radius * (1.0 + 0.13 * sin * uneven), n, color);
            }
        }
        for i in 0..DOWN {
            for s in 0..AROUND {
                let [a, b] = [s, (s + 1) % AROUND].map(|s| start + i * AROUND + s);
                self.indices
                    .extend([a, a + AROUND, b, b, a + AROUND, b + AROUND]);
            }
        }
    }

    /// Dashes along where the box will go. Green if it stays clear of everything, orange if only just, and
    /// otherwise red up to a ball where it gets caught. Comes last. `eye` is the camera.
    /// A ring on the grass, where the person was asked to go.
    pub fn goal(&mut self, place: DVec3, eye: DVec3) {
        let thick = (place.distance(eye) * 0.0022).max(0.035) as f32;
        for radius_m in [0.15, 0.6] {
            let ring: Vec<_> = (0..=24)
                .map(|i| {
                    let (s, c) = (std::f64::consts::TAU * f64::from(i) / 24.0).sin_cos();
                    let p = place + DVec3::new(radius_m * c, radius_m * s, 0.06);
                    (self.local(p), thick)
                })
                .collect();
            self.tube(&ring, 6, |_| GOAL);
        }
    }

    pub fn path(&mut self, forecast: &Forecast, eye: DVec3) {
        self.path_start = self.indices.len() as u32;
        let color = if forecast.hit.is_some() {
            PATH_HITS
        } else if forecast.is_close() || !forecast.gets_away {
            PATH_CLOSE
        } else {
            PATH_CLEAR
        };
        // Wide enough to see from any distance.
        let wide = |p: DVec3, part: f64| (p.distance(eye) * part).max(0.035) as f32;
        let (mut gone_m, mut dash) = (0.0, Vec::new());
        for ends in forecast.path.windows(2) {
            let pieces = (ends[0].distance(ends[1]) / 0.25).ceil().max(1.0) as usize;
            for i in 0..pieces {
                let p = ends[0].lerp(ends[1], i as f64 / pieces as f64);
                if gone_m % 2.0 < 1.3 {
                    dash.push((self.local(p), wide(p, 0.0022)));
                } else if dash.len() > 1 {
                    self.tube(&std::mem::take(&mut dash), 6, |_| color);
                }
                gone_m += ends[0].distance(ends[1]) / pieces as f64;
            }
        }
        if dash.len() > 1 {
            self.tube(&dash, 6, |_| color);
        }
        if let Some(hit) = &forecast.hit {
            let (p, r) = (self.local(hit.place), wide(hit.place, 0.009));
            self.capsule(p, p + Vec3::Z * 1e-3, r, r, color);
        }
    }

    /// A block from its eight corners, numbered with one bit per axis.
    fn block(&mut self, c: [Vec3; 8], color: Vec4) {
        let middle = c.iter().sum::<Vec3>() / 8.0;
        for f in [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ] {
            let p = f.map(|i: usize| c[i]);
            let mut n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Z);
            if n.dot(p[0] - middle) < 0.0 {
                n = -n;
            }
            let i = self.next();
            p.iter().for_each(|&q| self.vertex(q, n, color));
            self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
    }

    pub fn balloon(&mut self, world: &World) {
        let points: Vec<Vec3> = world.film_points().iter().map(|&p| self.local(p)).collect();
        let mut normals = vec![Vec3::ZERO; points.len()];
        let film = &world.envelope().film;
        for t in film {
            let [a, b, c] = t.map(|i| points[i as usize]);
            let n = (b - a).cross(c - a);
            t.iter().for_each(|&i| normals[i as usize] += n);
        }
        let start = self.next();
        for (&p, n) in points.iter().zip(&normals) {
            // Cloth points are too far apart to show the folds in slack film, so the shader draws them,
            // one for every two segments. In place of a colour it gets where across a fold this is,
            // and how deep the fold is.
            let i = self.next() - start;
            let (across, depth) = fold(world, i as usize);
            self.vertex(
                p,
                n.normalize_or(Vec3::Z),
                Vec4::new(across, depth, 0.0, FILM_GLOSS),
            );
        }
        let first = self.indices.len() as u32;
        self.indices
            .extend(film.iter().flatten().map(|i| start + i));
        self.film = first..self.indices.len() as u32;

        for seam in 0..SEAMS {
            let s = seam * SEGMENTS / SEAMS;
            // Sideways along the film, from the points on either side.
            let across = |i: u32| {
                let ring = (i as usize).saturating_sub(1) / SEGMENTS;
                let [a, b] = [s + SEGMENTS - 1, s + 1].map(|k| points[point(ring, k) as usize]);
                (b - a).normalize_or(Vec3::X) * (0.5 * TAPE_WIDTH_M)
            };
            let start = self.next();
            for &i in &seam_points(seam) {
                let n = normals[i as usize].normalize_or(Vec3::Z);
                // Clear of the film, so that the two never flicker.
                let middle = points[i as usize] + n * 0.008;
                for side in [-1.0, 1.0] {
                    self.vertex(middle + across(i) * side, n, TAPE);
                }
            }
            for i in (start..self.next() - 2).step_by(2) {
                self.indices.extend([i, i + 2, i + 1, i + 1, i + 2, i + 3]);
            }
        }
    }

    /// A sheet on the ground under the balloon. `half` reaches from its middle to one side.
    pub fn tarp(&mut self, centre: DVec3, half: DVec3) {
        let side = DVec3::Z.cross(half);
        let corners = std::array::from_fn(|i| {
            let sign = |bit: usize| if i & bit != 0 { 1.0 } else { -1.0 };
            let top = if i & 4 != 0 { -0.004 } else { -0.05 };
            self.local(centre + half * sign(1) + side * sign(2) + DVec3::Z * top)
        });
        self.block(corners, TARP);
    }

    /// A box fan standing on the ground. It blows along `towards`. `turned` is its blades' angle.
    pub fn fan(&mut self, foot: DVec3, towards: DVec3, turned: f32) {
        const HALF: f32 = 0.27;
        const DEPTH: f32 = 0.06;
        let front = towards.as_vec3().normalize_or(Vec3::X);
        let left = Vec3::Z.cross(front);
        let middle = self.local(foot) + Vec3::Z * HALF;
        let at = |f: f32, l: f32, z: f32| middle + front * f + left * l + Vec3::Z * z;
        // Four boards around the opening.
        let bars = [
            (0.0, HALF - 0.02, HALF, 0.02),
            (0.0, 0.02 - HALF, HALF, 0.02),
            (HALF - 0.02, 0.0, 0.02, HALF),
            (0.02 - HALF, 0.0, 0.02, HALF),
        ];
        for (l, z, wide, high) in bars {
            let corners = std::array::from_fn(|i| {
                let sign = |bit: usize| if i & bit != 0 { 1.0 } else { -1.0 };
                at(DEPTH * sign(1), l + wide * sign(2), z + high * sign(4))
            });
            self.block(corners, FAN);
        }
        self.capsule(
            at(-0.03, 0.0, 0.0),
            at(0.03, 0.0, 0.0),
            0.05,
            0.05,
            FAN_INSIDE,
        );
        for blade in 0..5 {
            let angle = turned + std::f32::consts::TAU * blade as f32 / 5.0;
            let point =
                |r: f32, a: f32, f: f32| at(f, r * (angle + a).cos(), r * (angle + a).sin());
            let (p, i) = (
                [
                    point(0.04, 0.0, -0.02),
                    point(0.22, -0.3, -0.03),
                    point(0.22, 0.3, 0.03),
                    point(0.04, 0.6, 0.02),
                ],
                self.next(),
            );
            p.iter().for_each(|&q| self.vertex(q, front, FAN_BLADE));
            self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
        // The guard: thin rings in front.
        for r in [0.09, 0.16, 0.23] {
            let ring: Vec<_> = (0..=25)
                .map(|k| {
                    let (sin, cos) = (std::f32::consts::TAU * k as f32 / 24.0).sin_cos();
                    (at(DEPTH, r * cos, r * sin), 0.002)
                })
                .collect();
            self.tube(&ring, 4, |_| FAN);
        }
    }

    /// The hoop, and the three cords from it that meet at the top of the tether.
    pub fn hoop(&mut self, world: &World) {
        let film = world.film_points();
        let rim = |s: usize| self.local(film[point(RINGS - 1, s) as usize]);
        // One piece past the start, so the ring has no gap.
        let ring: Vec<_> = (0..=SEGMENTS + 1).map(|s| (rim(s), 0.006)).collect();
        let cords = CORD_SEGMENTS.map(rim);
        let knot = self.local(world.tether_points()[0]);
        self.tube(&ring, 8, |_| HOOP);
        for cord in cords {
            self.tube(&[(cord, 0.005), (knot, 0.005)], 5, |_| STRING);
        }
    }

    pub fn tether(&mut self, world: &World) {
        let path: Vec<_> = world
            .tether_points()
            .iter()
            .map(|&p| (self.local(p), 0.005))
            .collect();
        self.tube(&path, 5, |_| STRING);
        // The folded parachute hangs in the line, about a third of the way down.
        let (top, bottom) = (path[2].0, path[4].0);
        let folds = [0.0, 0.03, 0.09, 0.11, 0.08, 0.02, 0.0];
        let chute: Vec<_> = folds
            .iter()
            .enumerate()
            .map(|(i, &r)| (top.lerp(bottom, i as f32 / 6.0), r + 0.001))
            .collect();
        self.tube(&chute, 10, |_| PARACHUTE);
        let end = path[path.len() - 1].0;
        for corner in &world.box_corners()[4..] {
            let c = self.local(*corner);
            self.tube(&[(end, 0.004), (c, 0.004)], 5, |_| STRING);
        }
        // A small tracker, just below where the cords meet.
        let (top, along) = (path[0].0, (path[1].0 - path[0].0).normalize_or(-Vec3::Z));
        self.capsule(
            top + along * 0.08,
            top + along * 0.16,
            0.035,
            0.035,
            SOCK_WHITE,
        );
    }

    /// The cord by which the person holds the balloon. It runs from the hands through the point where
    /// the hoop's lines meet, and back. `held` is the length of the loop and
    /// whether the person has both ends, or nothing once it is out.
    pub fn launch_cord(
        &mut self,
        world: &World,
        feet: DVec3,
        hand: DVec3,
        held: Option<(f64, bool)>,
    ) {
        const THICK: f32 = 0.007;
        if let Some((loop_m, both_ends)) = held {
            let knot = self.local(world.tether_points()[0]);
            let hand = self.local(hand);
            let across = (knot - hand).cross(Vec3::Z).normalize_or(Vec3::X) * 0.03;
            let ground = self.local(feet).z + 0.015;
            let straight = (knot - hand).length();
            let slack = if world.on_cord() {
                (world.cord_m() as f32 - straight).max(0.0)
            } else {
                0.0
            };
            // A cord a little longer than the gap it spans hangs about this far down in the middle.
            let sag = (0.375 * straight * slack).sqrt();
            let strand = |from: Vec3| -> Vec<(Vec3, f32)> {
                (0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.0;
                        let p = from.lerp(knot, t) - Vec3::Z * (4.0 * sag * t * (1.0 - t));
                        (Vec3::new(p.x, p.y, p.z.max(ground)), THICK)
                    })
                    .collect()
            };
            self.tube(&strand(hand + across), 5, |_| PARACORD);
            let hanging_m = (2.0 * loop_m as f32 - straight).max(0.0);
            let end = if both_ends {
                hand - across
            } else {
                // One end has been let go. It hangs from the hoop, and is pulled up and through.
                knot - Vec3::Z * hanging_m.min(knot.z - self.local(feet).z)
            };
            self.tube(&strand(end), 5, |_| PARACORD);
        } else {
            // Dropped at the person's feet.
            let foot = self.local(feet);
            let loose: Vec<_> = (0..30)
                .map(|i| {
                    let t = i as f32 / 29.0;
                    let at = Vec3::new(0.35 + 0.9 * t, -0.3 + 0.16 * (9.0 * t).sin(), 0.02);
                    (foot + at, THICK)
                })
                .collect();
            self.tube(&loose, 5, |_| PARACORD);
        }
    }

    pub fn payload(&mut self, world: &World) {
        let c: Vec<Vec3> = world.box_corners().iter().map(|&p| self.local(p)).collect();
        let middle = c.iter().sum::<Vec3>() / 8.0;
        // Between two heights in the box, widened a little.
        let slab = |lo: f32, hi: f32, widen: f32| {
            std::array::from_fn(|i| {
                let (bottom, top) = (c[i & 3], c[i | 4]);
                let axis = middle + (top - bottom) * (if i & 4 != 0 { hi } else { lo } - 0.5);
                let side = (bottom + top) * 0.5 - middle;
                axis + side * widen
            })
        };
        self.block(slab(0.0, 0.76, 0.96), FOAM);
        self.block(slab(0.76, 1.0, 1.04), FOAM_LID);
        // The 360-degree camera, on a short stalk at the side.
        let side = (c[1] - c[0]).normalize_or(Vec3::X);
        let up = (c[4] - c[0]).normalize_or(Vec3::Z);
        let foot = middle + side * (c[1] - c[0]).length() * 0.5;
        self.capsule(foot, foot + side * 0.07, 0.008, 0.008, POLE);
        self.capsule(
            foot + side * 0.09 - up * 0.02,
            foot + side * 0.09 + up * 0.035,
            0.018,
            0.018,
            CAMERA,
        );
    }

    /// The person launching the balloon. `hands` are world positions to reach for.
    pub fn person(&mut self, feet: DVec3, facing: DVec3, hands: [Option<DVec3>; 2]) {
        let feet = self.local(feet);
        let front = facing.as_vec3().normalize_or(Vec3::X);
        let left = Vec3::Z.cross(front);
        let at = |f: f32, l: f32, z: f32| feet + front * f + left * l + Vec3::Z * z;
        for s in [-1.0, 1.0] {
            self.capsule(
                at(0.0, 0.09 * s, 0.84),
                at(0.02, 0.11 * s, 0.45),
                0.085,
                0.06,
                TROUSERS,
            );
            self.capsule(
                at(0.02, 0.11 * s, 0.45),
                at(-0.01, 0.12 * s, 0.05),
                0.06,
                0.05,
                TROUSERS,
            );
            self.capsule(
                at(-0.02, 0.12 * s, 0.03),
                at(0.13, 0.13 * s, 0.02),
                0.045,
                0.04,
                CAMERA,
            );
        }
        self.capsule(
            at(0.0, -0.05, 0.93),
            at(0.0, 0.05, 0.93),
            0.13,
            0.13,
            TROUSERS,
        );
        self.capsule(at(0.0, 0.0, 1.06), at(0.01, 0.0, 1.30), 0.15, 0.165, SHIRT);
        self.capsule(at(0.0, -0.13, 1.36), at(0.0, 0.13, 1.36), 0.08, 0.08, SHIRT);
        self.capsule(at(0.01, 0.0, 1.42), at(0.02, 0.0, 1.54), 0.055, 0.05, SKIN);
        self.capsule(at(0.03, 0.0, 1.62), at(0.03, 0.0, 1.67), 0.095, 0.095, SKIN);
        let brim = [
            (at(0.03, 0.0, 1.70), 0.001),
            (at(0.03, 0.0, 1.70), 0.2),
            (at(0.03, 0.0, 1.715), 0.2),
        ];
        self.tube(&brim, 20, |_| HAT);
        let crown = [
            (at(0.03, 0.0, 1.715), 0.2),
            (at(0.03, 0.0, 1.72), 0.115),
            (at(0.03, 0.0, 1.81), 0.095),
            (at(0.03, 0.0, 1.83), 0.001),
        ];
        self.tube(&crown, 20, |_| HAT);

        for (hand, s) in hands.into_iter().zip([-1.0, 1.0]) {
            const ARM: f32 = 0.31; // upper arm, and also forearm with hand
            let shoulder = at(0.0, 0.2 * s, 1.36);
            let resting = at(0.06, 0.27 * s, 0.80);
            let target = hand.map_or(resting, |h| self.local(h));
            let reach = target - shoulder;
            let distance = reach.length().clamp(0.1, 1.98 * ARM);
            let direction = reach.normalize_or(-Vec3::Z);
            let hand = shoulder + direction * distance;
            // The elbow drops below the line from shoulder to hand.
            let droop = (ARM * ARM - 0.25 * distance * distance).max(0.0).sqrt();
            let down = (-Vec3::Z + left * s * 0.5 - front * 0.3)
                .reject_from_normalized(direction)
                .normalize_or(-front);
            let elbow = shoulder + direction * 0.5 * distance + down * droop;
            self.capsule(shoulder, elbow, 0.055, 0.045, SHIRT);
            self.capsule(elbow, hand, 0.04, 0.035, SKIN);
            self.capsule(hand, hand + direction * 0.03, 0.045, 0.035, SKIN);
        }
    }

    /// Points away from the wind, and hangs down when there is little.
    pub fn windsock(&mut self, foot: DVec3, controls: &Controls, time_s: f64) {
        const HEIGHT: f64 = 2.6;
        let top = foot + DVec3::Z * HEIGHT;
        self.tube(
            &[(self.local(foot), 0.02), (self.local(top), 0.015)],
            8,
            |_| POLE,
        );
        let wind = wind_at(controls, HEIGHT).as_vec3();
        let speed = wind.length();
        let level = speed * speed / (speed * speed + 9.0);
        let heading = wind.normalize_or(Vec3::X);
        let droop = std::f32::consts::FRAC_PI_2 * (1.0 - level);
        let mut p = self.local(top) + heading * 0.02;
        let mut path = Vec::new();
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            path.push((p, 0.13 - 0.06 * t));
            let flap = 0.12 * level * t * ((time_s as f32) * (3.0 + speed) - 5.0 * t).sin();
            let angle = droop * (0.75 + 0.25 * t) + flap;
            p += (heading * angle.cos() - Vec3::Z * angle.sin()) * 0.085;
        }
        self.tube(
            &path,
            16,
            |i| if (i / 2) % 2 == 0 { SOCK } else { SOCK_WHITE },
        );
    }
}
