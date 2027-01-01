//! Where a launch would go, worked out in an instant.
//!
//! A much simpler model than the launch itself: the balloon is one heavy lump of air with the drag of
//! a sphere, and the box hangs below it on a line. The person walks by the same rules as in the launch. Its
//! few measured numbers come from full launches, see `the_forecast_agrees_with_the_launch`.

use crate::field::{Kind, Rod, TOWER_HEIGHT_M};
use crate::params::{Controls, Params};
use crate::thermal::{GRAVITY_M_S2, air_density};
use crate::world::{Held, Hit, LaunchWalk, heads_for, wind_at};
use glam::DVec3;
use std::f64::consts::PI;

const STEP_S: f64 = 0.02;
/// The path has a point this often.
const POINT_EVERY: usize = 25;
/// Gives up after this long.
const MOST_S: f64 = 300.0;
/// For a sphere that holds as much as the film does. Measured.
const DRAG_COEFFICIENT: f64 = 0.43;
/// Held against the wind, the slack film catches more of it. Measured from how far the cord leans.
const HELD_DRAG: f64 = 1.5;
const ADDED_MASS: f64 = 0.5;
/// From the middle of the film to the hoop, as a part of the diameter. Measured.
pub(crate) const HOOP_BELOW: f64 = 0.62;
/// Lowest the middle of the film gets when blown over, and its widest radius, likewise.
const LOWEST: f64 = 0.46;
const WIDEST: f64 = 0.47;
/// Where its middle is when the film is just high enough to be walked, likewise.
const LOW: f64 = 0.85;
const LOW_WITH_WIND: f64 = 0.64;
/// Cool air below the warm air, compared with it: in a balloon that stands upright, and what the wind
/// adds to that when it blows the balloon over. Once let go, that leaves again in this time. Measured.
const COOL_LEFT: f64 = 0.14;
const COOL_BLOWN_IN: f64 = 0.19;
const COOL_LEAVES_IN_S: f64 = 30.0;
/// How quickly the air inside warms up towards the temperature it would settle at. Measured.
const WARMS_IN_S: f64 = 600.0;

/// Where everything is when the forecast starts.
pub(crate) struct Start<'a> {
    pub params: &'a Params,
    pub controls: &'a Controls,
    pub obstacles: &'a [Rod],
    pub balloon: DVec3,
    pub balloon_velocity: DVec3,
    /// Bottom of the line.
    pub box_at: DVec3,
    pub box_velocity: DVec3,
    /// `None` once the box is let go.
    pub walk: Option<LaunchWalk>,
    pub hand_height_m: f64,
    pub cord_m: f64,
    pub volume_m3: f64,
    pub warm_m3: f64,
    pub warm_kg: f64,
    /// What the warm air lifts now, and would in the end.
    pub lift_kg: f64,
    pub lift_coming_kg: f64,
    /// Film, hoop and line.
    pub own_kg: f64,
    /// From the hoop to where its lines meet, and from there to the box.
    pub cords_m: f64,
    pub line_m: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Forecast {
    /// Of the box, from where it is now until it is above everything, or the balloon is caught.
    pub path: Vec<DVec3>,
    pub hit: Option<Hit>,
    /// What it gets closest to once it is let go, and how close, in metres.
    pub nearest: Option<(Kind, f64)>,
    /// Whether the box gets above everything.
    pub gets_away: bool,
    /// What the person has to stop for, still holding the balloon.
    pub stops: Option<Kind>,
}

/// Closer than this, the forecast is not good enough to tell whether the balloon stays clear.
const CLOSE_M: f64 = 8.0;

impl Forecast {
    pub(crate) fn stopped(at: DVec3, kind: Kind) -> Self {
        Self {
            path: vec![at],
            stops: Some(kind),
            ..Self::default()
        }
    }

    /// Whether it gets past everything, but only just.
    pub fn is_close(&self) -> bool {
        self.hit.is_none() && self.nearest.is_some_and(|n| n.1 < CLOSE_M)
    }
}

/// Drag for each (m/s)^2. With more cool air inside, the film is wide and flat, and catches more wind.
fn drag_kg_m(outside: f64, volume_m3: f64, warm_m3: f64, held: bool) -> f64 {
    let radius_m = (0.75 * volume_m3 / PI).cbrt();
    let wide = (volume_m3 / ((1.0 + COOL_LEFT) * warm_m3)).powi(2);
    let shape = wide.max(if held { HELD_DRAG } else { 0.0 });
    0.5 * outside * shape * DRAG_COEFFICIENT * PI * radius_m * radius_m
}

impl Start<'_> {
    /// Puts the balloon where the wind holds it, at the end of the cord.
    pub fn lean(&mut self) {
        let p = self.params;
        let outside = air_density(p.air_temperature_k, p.air_pressure_pa);
        let hand = self.walk.expect("still held").spot + DVec3::Z * self.hand_height_m;
        let long_m = HOOP_BELOW * p.diameter_m + self.cords_m + self.cord_m;
        let lowest_m = LOWEST * p.diameter_m;
        let up_n = GRAVITY_M_S2 * (self.lift_kg - self.own_kg);
        self.balloon = hand + DVec3::Z * long_m;
        for _ in 0..30 {
            let wind = wind_at(self.controls, self.balloon.z);
            let over = (1.2 - self.balloon.z / p.diameter_m) / 0.45;
            self.volume_m3 =
                self.warm_m3 * (1.0 + COOL_LEFT + COOL_BLOWN_IN * over.clamp(0.0, 1.0));
            let drag = drag_kg_m(outside, self.volume_m3, self.warm_m3, true);
            let drag = drag * wind.length() * wind;
            let mut at = hand + (drag + DVec3::Z * up_n).normalize() * long_m;
            if at.z < lowest_m {
                let level_m = (long_m.powi(2) - (hand.z - lowest_m).powi(2))
                    .max(0.0)
                    .sqrt();
                at = hand + wind.normalize_or(DVec3::X) * level_m;
                at.z = lowest_m;
            }
            self.balloon = self.balloon.midpoint(at);
        }
        self.balloon_velocity = DVec3::ZERO;
    }

    /// Whether the film is too close to the grass to walk the balloon, with the wind or another way.
    pub fn too_low_to_walk(&self, with_wind: bool) -> bool {
        self.balloon.z < if with_wind { LOW_WITH_WIND } else { LOW } * self.params.diameter_m
    }
}

pub(crate) fn forecast(s: &Start) -> Forecast {
    let p = s.params;
    let outside = air_density(p.air_temperature_k, p.air_pressure_pa);
    let box_kg = p.payload_mass_kg;
    let to_knot_m = HOOP_BELOW * p.diameter_m + s.cords_m;
    let lowest_m = LOWEST * p.diameter_m;

    let (mut balloon, mut velocity) = (s.balloon, s.balloon_velocity);
    let (mut box_at, mut box_velocity) = (s.box_at, s.box_velocity);
    let (mut walk, mut cord_m) = (s.walk, s.cord_m);
    let mut volume_m3 = s.volume_m3;
    let mut out = Forecast {
        path: vec![box_at],
        ..Forecast::default()
    };
    let (mut moved_m, mut next_look_m) = (0.0, 0.0);
    let steps = (MOST_S / STEP_S) as usize;
    for step in 1..=steps {
        let time_s = step as f64 * STEP_S;
        let lift_kg =
            s.lift_coming_kg + (s.lift_kg - s.lift_coming_kg) * (-time_s / WARMS_IN_S).exp();
        if walk.is_none() {
            let left_m3 = volume_m3.min((1.0 + COOL_LEFT) * s.warm_m3);
            volume_m3 += (left_m3 - volume_m3) * (STEP_S / COOL_LEAVES_IN_S);
        }
        let inertia_kg = s.own_kg
            + s.warm_kg
            + (volume_m3 - s.warm_m3).max(0.0) * outside
            + ADDED_MASS * outside * volume_m3;
        let wind = wind_at(s.controls, balloon.z);
        let relative = wind - velocity;
        let drag = drag_kg_m(outside, volume_m3, s.warm_m3, walk.is_some());
        let force =
            drag * relative.length() * relative + DVec3::Z * GRAVITY_M_S2 * (lift_kg - s.own_kg);
        velocity += force * (STEP_S / inertia_kg);
        let (was, box_was) = (balloon, box_at);
        balloon += velocity * STEP_S;
        balloon.z = balloon.z.max(lowest_m);

        if let Some(w) = &mut walk {
            let hand = w.spot + DVec3::Z * s.hand_height_m;
            let held = Held {
                spot: w.spot,
                velocity: w.velocity,
                next: w.next_way(wind),
                balloon,
                wind,
                cord_m,
            };
            if let Some(kind) = heads_for(p, s.obstacles, &held) {
                out.path.push(box_at);
                out.stops = Some(kind);
                return out;
            }
            let taut = balloon.distance(box_at) >= to_knot_m + s.line_m;
            w.step(velocity, balloon - hand, true, taut, STEP_S);
            cord_m = w.cord_m(cord_m, p, STEP_S);
            let hand = w.spot + DVec3::Z * s.hand_height_m;
            balloon = hand + (balloon - hand).clamp_length_max(to_knot_m + cord_m);
            box_at = DVec3::new(w.spot.x, w.spot.y, s.box_at.z);
            box_velocity = w.velocity;
            velocity = (balloon - was) / STEP_S;
            if w.over() {
                walk = None;
                next_look_m = moved_m; // from here on, how close it gets counts
            }
        } else {
            box_velocity.z -= GRAVITY_M_S2 * STEP_S;
            box_at += box_velocity * STEP_S;
            box_at.z = box_at.z.max(0.5 * p.box_size_m);
            let line = box_at - balloon;
            let over_m = line.length() - (to_knot_m + s.line_m);
            if over_m > 0.0 {
                // Goes tight without a jerk: both ends then move along the line equally fast.
                let shared = 1.0 / (1.0 / inertia_kg + 1.0 / box_kg);
                let along = line.normalize();
                balloon += along * (over_m * shared / inertia_kg);
                box_at -= along * (over_m * shared / box_kg);
                let apart = (box_velocity - velocity).dot(along).max(0.0);
                velocity += along * (apart * shared / inertia_kg);
                box_velocity -= along * (apart * shared / box_kg);
            }
            if box_at.z <= 0.5 * p.box_size_m {
                box_velocity.z = box_velocity.z.max(0.0);
            }
            // Swings die out in the air.
            let settled = DVec3::new(velocity.x, velocity.y, box_velocity.z);
            box_velocity = box_velocity.lerp(settled, 3.0 * STEP_S);
        }
        if balloon.z <= lowest_m {
            velocity.z = velocity.z.max(0.0);
        }

        moved_m += balloon.distance(was).max(box_at.distance(box_was));
        if moved_m >= next_look_m {
            // Nothing can come closer than this before it has moved further.
            let (rod, gap_m, place) = closest(s, balloon, box_at);
            next_look_m = moved_m + 0.3 * gap_m;
            if let Some(rod) = rod {
                if walk.is_none() && out.nearest.is_none_or(|n| gap_m < n.1) {
                    out.nearest = Some((rod.kind, gap_m));
                }
                if gap_m <= 0.0 {
                    out.path.push(box_at);
                    out.hit = Some(Hit {
                        kind: rod.kind,
                        place,
                    });
                    return out;
                }
            }
        }
        if step.is_multiple_of(POINT_EVERY) {
            out.path.push(box_at);
        }
        if box_at.z > TOWER_HEIGHT_M + 2.0 {
            out.gets_away = true;
            break;
        }
    }
    out
}

/// What is closest to the balloon, its line or the box, how far away it is, and where.
fn closest<'a>(s: &Start<'a>, balloon: DVec3, box_at: DVec3) -> (Option<&'a Rod>, f64, DVec3) {
    let p = s.params;
    let radius_m = WIDEST * p.diameter_m;
    let down = (box_at - balloon).normalize_or(-DVec3::Z);
    let hoop_m = HOOP_BELOW * p.diameter_m;
    let hoop = balloon + down * hoop_m;
    // The film narrows towards the hoop. Below that is the line, and then the box.
    let mut parts = vec![
        (balloon, radius_m),
        (balloon.lerp(hoop, 0.5), 0.75 * radius_m),
        (hoop, p.hoop_radius_m()),
        (box_at, 0.5 * p.box_size_m),
    ];
    let pieces = (hoop.distance(box_at) / 0.5).ceil();
    parts.extend((1..pieces as usize).map(|i| (hoop.lerp(box_at, i as f64 / pieces), 0.0)));
    let middle = balloon.midpoint(box_at);
    let reach_m = 0.5 * balloon.distance(box_at) + radius_m;
    let mut best = (None, f64::INFINITY, balloon);
    for rod in s.obstacles {
        if rod.distance_m(middle) - reach_m > best.1 {
            continue;
        }
        for &(part, part_radius_m) in &parts {
            let gap_m = rod.distance_m(part) - part_radius_m - crate::world::TOUCHES_M;
            if gap_m < best.1 {
                best = (Some(rod), gap_m, part);
            }
        }
    }
    best
}
