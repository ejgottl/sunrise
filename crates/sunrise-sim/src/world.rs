//! The launch: film, air, tether, box, hands, wind and grass.
//!
//! Motion is solved with small-step XPBD (Macklin et al. 2019): many short substeps, each
//! correcting every constraint once.
//!
//! The air carried along by the balloon weighs far more than the balloon (about 175 kg against
//! 4 kg), so it dominates how slowly things move. It is included as extra *inertia* of the
//! film points. It adds no weight: gravity on the air is already in the pressure difference
//! between inside and outside, which is what produces the lift.
//!
//! The mouth is open, so the pressure there is almost the same inside and outside. Above it, warm
//! air pushes the film out. Below it, for instance when the wind tips the balloon over, the film is
//! pushed in. Air passes through the mouth in either direction, driven by the small difference that
//! is left.
//!
//! Air that comes in after filling is cool and stays at the bottom, below the warm air. Cool air
//! weighs the same as the air outside, so it neither lifts nor pushes the film out: the warm air
//! makes a round lump at the top, and the film below it hangs slack.

use crate::envelope::{
    Envelope, POINTS, RINGS, SEGMENTS, area_vector, mouth_points, point, volume,
};
use crate::field::{self, Kind, Rod};
use crate::forecast::{self, Forecast};
use crate::params::{Controls, Params, Steer};
use crate::shade::shadow_area;
use crate::thermal::{Flows, GRAVITY_M_S2, Heat, Surroundings, air_density};
use glam::{DQuat, DVec2, DVec3};
use std::sync::Arc;

const TETHER_POINTS: usize = 10;
const TETHER_START: usize = POINTS;
const BOX_START: usize = TETHER_START + TETHER_POINTS;
const TOTAL_POINTS: usize = BOX_START + 8;
/// Thickness of the layer of air dragged along by loose film.
const CLINGING_AIR_M: f64 = 0.03;
/// Extra inertia of a sphere moving through air, as a fraction of the air it displaces.
const ADDED_MASS_SPHERE: f64 = 0.5;
/// With this on wind-facing film, a sphere's drag coefficient comes out as 0.5, as in EarthSHAB.
const WINDWARD_PRESSURE_COEFFICIENT: f64 = 1.0;
const BOX_DRAG_COEFFICIENT: f64 = 1.05;
/// Roughness length of short grass, for the change of wind with height.
const GRASS_ROUGHNESS_M: f64 = 0.02;
const WIND_REFERENCE_HEIGHT_M: f64 = 2.0;
/// Rate at which neighbouring film points lose their relative motion.
const FILM_DAMPING_PER_S: f64 = 4.0;
/// Part of the ideal flow that gets through a sharp-edged opening.
const MOUTH_FLOW_COEFFICIENT: f64 = 0.6;
/// Below this fraction of the full volume, slack film increasingly blocks the mouth.
const COLLAPSED_FRACTION: f64 = 0.05;
/// And below this one it lets nothing out any more. Pockets of air stay in crumpled film.
const EMPTY_FRACTION: f64 = 0.01;
/// The hoop is set down once the warm air lifts this many times the film and the hoop. Before that,
/// the film would sink and squeeze the air out.
const STANDS_WITH_LIFT: f64 = 1.05;
/// Air gets through between the blades even when the hoop lies on the grass.
const GRASS_GAP_M: f64 = 0.01;
/// Upwind from the middle of the tarp to the mouth, while it is held up to the fan.
pub const MOUTH_FROM_MIDDLE_M: f64 = 2.97;
/// The builder: "If the wind is above 2 m/s not needed".
const FAN_UP_TO_WIND_M_S: f64 = 2.0;
/// When the wind turns, the person walks round the tarp, so that the balloon stays over it.
const WALK_ROUND_M_S: f64 = 0.7;
/// Length of the launch cord until the balloon carries itself, and how fast it is let out.
const SHORT_CORD_M: f64 = 1.6;
const CORD_OUT_M_S: f64 = 0.15;
/// How quickly the person gets up to speed and slows down. Anything sudden jerks the balloon, which
/// has some 200 kg of air to move.
const SET_OFF_M_S2: f64 = 0.02;
const SLOW_DOWN_M_S2: f64 = 0.1;
const TURN_M_S2: f64 = 0.25;
/// Once it stands, the person walks the balloon upwind, to have room to go along with it at the
/// launch: as far as the wind blows in this time, a guess. The builder: the distance "depends on the
/// wind speed", up to "a light jog", and it is "not feasible at higher wind speeds".
const ROOM_FOR_LAUNCH_S: f64 = 10.0;
const WALK_UP_TO_WIND_M_S: f64 = 2.5;
/// A slow walk, because the balloon lags behind and would be pulled down to the grass.
const WALK_UPWIND_M_S: f64 = 0.25;
/// Asked to go somewhere, the person goes as fast as leaves this much wind on the balloon, or the wind
/// there is and the pace above, and never faster than a walk.
const WIND_WHILE_WALKED_M_S: f64 = 0.6;
const WALK_M_S: f64 = 1.0;
/// With the wind, which makes the balloon rise, and to a stop.
const GENTLY_M_S2: f64 = 0.06;
/// Slowest when asked to run another way than the wind blows at the launch.
const RUN_AT_LEAST_M_S: f64 = 1.3;
/// As near to the place as anyone would ask for.
const THERE_M: f64 = 0.05;
/// Walking pulls the balloon down, and its film must not drag over the grass. So the person sets out
/// with the film this far off the ground, walks at full pace only above the second height, and at the
/// last stops and puts the box down again, until it has risen.
const CLEAR_TO_SET_OUT_M: f64 = 2.0;
/// Asked to go, they set out a little sooner.
const CLEAR_WHEN_ASKED_M: f64 = 1.7;
/// With the wind, which lets the balloon rise, this is enough to set out, and then to go on. Measured:
/// from 3 m/s on, the film lies on the grass, and would be dragged all the way.
const CLEAR_WITH_WIND_M: f64 = 0.5;
const CLEAR_TO_GO_ON_WITH_WIND_M: f64 = 0.2;
const CLEAR_TO_WALK_FAST_M: f64 = 1.5;
const CLEAR_TO_WALK_M: f64 = 1.0;
/// The builder stops if the balloon, still held, heads for something. This much is left between them. And
/// this much wind holds the balloon almost level with the hand.
const STAYS_CLEAR_M: f64 = 1.0;
const BLOWN_OVER_BY_M_S: f64 = 2.0;
/// Once the person stands, the balloon swings on past the hand, as far as it would have gone in this
/// time. Measured without wind: 4 m after walking at 0.6 m/s.
const SWINGS_ON_S: f64 = 6.7;
/// Slowest part of the full pace, so that the walk always ends.
const SLOWEST_PACE: f64 = 0.2;
/// How long it takes to pick up the box, and to put it down again.
const PICK_UP_BOX_S: f64 = 2.5;
/// Where the box is carried: behind the cord hand, to the side, and above the ground.
const CARRIED_BEHIND_M: f64 = 0.4;
const CARRIED_ASIDE_M: f64 = 0.42;
const CARRIED_UP_M: f64 = 0.4;
/// Where the person holds the launch cord: distance upwind of the mouth's first place, and height.
const CORD_HAND_UPWIND_M: f64 = 1.0;
const CORD_HAND_HEIGHT_M: f64 = 1.5;
/// Where the box waits on the ground: this far upwind of the hand that holds the cord at most, and to
/// the side.
const BOX_BEHIND_HAND_M: f64 = 1.6;
const BOX_ASIDE_M: f64 = 0.9;
/// Once there is enough lift, the person walks with the wind, which takes it off the balloon, so that it
/// climbs and straightens overhead. The builder: "walking, jogging or running". A jog, at most:
const JOG_M_S: f64 = 2.5;
pub(crate) const JOG_OFF_M_S2: f64 = 0.5;
/// Goes this much faster or slower than the balloon for each metre the balloon is ahead or behind.
const KEEP_UNDER_PER_S: f64 = 0.5;
/// It counts as overhead once its middle is less than this far aside, per height above the hand, for
/// this long.
const OVERHEAD_LEAN: f64 = 0.5;
const OVERHEAD_FOR_S: f64 = 1.0;
/// In strong wind it never gets there, and then this is how long the person tries.
const WALK_ALONG_AT_MOST_S: f64 = 15.0;
/// Then the cord is let out at this speed, until the balloon pulls on the box with more than its
/// weight. The builder gives slack on the cord to see whether the payload is pulled. Holding on for
/// longer than this would stop the balloon, which then bounces, and drops the box.
const LET_OUT_M_S: f64 = 0.5;
const CARRIES_BOX_FOR_S: f64 = 0.1;
/// Too much wind for a jog can keep it from ever doing so. Then this is how long the person tries.
const LET_OUT_AT_MOST_S: f64 = 15.0;
/// Points on the hoop where the three cords to the tether are tied.
pub const CORD_SEGMENTS: [usize; 3] = [0, 13, 27];
/// Volume of a warm open balloon that is about to lift its load, as a fraction of a full sphere.
/// Measured in this model, see `forecasts_agree_with_the_launch`.
/// Part of the air put in that is still there once the hoop hangs free, in calm air. Wind makes it
/// less: about 0.87 at 1 m/s.
const KEPT: f64 = 0.955;
const NATURAL_FILL: f64 = 0.955;
/// Height at which the launch is over. The model has no weather or altitude effects.
pub const FINISH_HEIGHT_M: f64 = 80.0;
/// Anything this close counts as touching. The points of the film and the line are up to twice as far
/// apart, so nothing thin gets through between them.
pub(crate) const TOUCHES_M: f64 = 0.3;
/// No sunlight warms the air inside by more than this.
const MOST_WARMTH_K: f64 = 100.0;
/// How long there must be enough lift before the launch walk starts.
const RELEASE_DELAY_S: f64 = 2.0;
/// Lowest height of the hoop's middle while it is held up to the fan.
const HANDS_HEIGHT_M: f64 = 0.7;
/// Gap left between a held hoop and the ground.
const HELD_CLEAR_M: f64 = 0.1;
/// How far the hoop is tipped towards the grass before it is let go. Laid flat, it can turn over as
/// it lifts off, and then the mouth faces the wrong way.
const TIPPED_RAD: f64 = 0.25 * std::f64::consts::PI;
/// Filling is over when the pressure inside reaches this part of what the fan and wind can give.
const STALLED: f64 = 0.95;
/// For this long, because a change of the wind upsets the pressure for a moment.
const STALLED_FOR_S: f64 = 3.0;
/// Time for the hands to pick the hoop up off the grass.
const PICK_UP_S: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Blowing air in through the open mouth with a fan. Any wind helps.
    Filling,
    /// Setting the hoop down on the grass, so the balloon stands over it.
    Standing,
    /// Warming in the sun, pulling on the cord in the person's hands. The box lies on the ground.
    Heating,
    /// Walking with the wind, box in hand, until the balloon is overhead and pulls on the box.
    Launching,
    /// Box let go.
    Released,
    /// Past the finish height, or caught in something. Nothing moves any more.
    Finished,
}

/// Where the balloon, its line or the box touched something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub kind: Kind,
    pub place: DVec3,
}

/// What a person watching with instruments would write down.
#[derive(Clone, Copy, Debug)]
pub struct Readout {
    pub phase: Phase,
    pub time_s: f64,
    pub air_inside_k: f64,
    pub film_k: f64,
    /// All that the film encloses, cool air at the bottom included.
    pub volume_m3: f64,
    pub warm_m3: f64,
    pub full_volume_m3: f64,
    /// Upward force of the surrounding air minus the weight of the air inside, as a mass.
    pub lift_kg: f64,
    /// Film, hoop, tether and payload.
    pub weight_kg: f64,
    /// Height of the bottom of the box above the grass.
    pub box_height_m: f64,
    pub climb_m_s: f64,
    /// Extra pressure inside at the height of the mouth, averaged over a moment.
    pub overpressure_pa: f64,
    /// All the air that has come in and gone out through the mouth since the start.
    pub air_in_kg: f64,
    pub air_out_kg: f64,
    pub sunlit_area_m2: f64,
    pub flows: Flows,
}

#[derive(Clone)]
struct Link {
    a: usize,
    b: usize,
    length_m: f64,
    /// A rod keeps its length. A cord only stops the ends moving further apart.
    rod: bool,
}

#[derive(Clone)]
pub struct World {
    params: Params,
    /// Shared between copies of the world. It never changes.
    envelope: Arc<Envelope>,
    pos: Vec<DVec3>,
    prev: Vec<DVec3>,
    vel: Vec<DVec3>,
    inv_inertia: Vec<f64>,
    force: Vec<DVec3>,
    gradient: Vec<DVec3>,
    /// Wind at each film point, refreshed once per step.
    wind: Vec<DVec3>,
    links: Vec<Link>,
    /// The hoop's points in its own plane, around its centre.
    hoop_shape: Vec<DVec2>,
    /// Where the mouth points lay before being picked up.
    mouth_on_grass: Vec<DVec3>,
    /// Where the mouth was at the start.
    site: DVec3,
    upwind_at_start: DVec3,
    /// The side of the tarp the person works on. Follows the wind.
    upwind: DVec3,
    /// How much of the launch cord is out.
    cord_m: f64,
    /// How far the balloon has been walked upwind.
    walked_m: f64,
    /// Walking speed upwind, and round the tarp.
    walk_m_s: f64,
    turn_m_s: f64,
    /// 0 with the box on the ground, 1 while it is carried.
    carried: f64,
    /// Whether the walk before the launch is going on, or still has to start.
    walks: bool,
    /// Where the person stands, and how fast they walk, once they were asked to go somewhere.
    place: Option<DVec3>,
    velocity: DVec3,
    /// What they were asked before the launch walk began, which is over then. `None` until the first step
    /// of a launch that was started by hand.
    asked_before: Option<Steer>,
    launch: LaunchWalk,
    /// Upward pull of the line on the box.
    box_pull_n: f64,
    phase: Phase,
    phase_time_s: f64,
    time_s: f64,
    ready_time_s: f64,
    /// The warm air.
    gas_kg: f64,
    /// Air at the outside temperature below it.
    cool_m3: f64,
    /// Height of the boundary between the two.
    boundary_m: f64,
    /// Part of the film above the boundary.
    warm_part: f64,
    heat: Heat,
    flows: Flows,
    sunlit_area_m2: f64,
    frames: u64,
    volume_m3: f64,
    overpressure_pa: f64,
    /// Pressure of the wind and the fan blowing into the mouth.
    ram_pa: f64,
    /// Whether it has been filled as far as it should be.
    filled: bool,
    /// How long no more air has gone in.
    stalled_s: f64,
    air_in_kg: f64,
    air_out_kg: f64,
    /// Shared between copies, like the envelope. Empty for an open field.
    obstacles: Arc<[Rod]>,
    hit: Option<Hit>,
    stopped: Option<Stopped>,
    /// What they had been asked when they called off a launch. It no longer counts after that.
    spent: Option<Steer>,
}

/// The person stopped, because the balloon they hold was heading for something.
#[derive(Clone, Copy)]
struct Stopped {
    before: Kind,
    /// What they had been asked to do, and the wind.
    steer: Steer,
    wind: DVec3,
}

/// The walk with the wind, once there is enough lift.
#[derive(Clone, Copy, Default)]
pub(crate) struct LaunchWalk {
    /// Below the hand that holds the cord, on the ground.
    pub spot: DVec3,
    pub velocity: DVec3,
    walked_s: f64,
    overhead_s: f64,
    /// Whether the cord is being let out.
    pub lets_out: bool,
    let_out_s: f64,
    carries_box_s: f64,
    pub steer: Steer,
}

impl LaunchWalk {
    /// Goes on for a moment. `balloon` is how fast the balloon moves, and `up` goes from the hand to its
    /// middle. Stands still unless it `goes`.
    pub fn step(&mut self, balloon: DVec3, up: DVec3, goes: bool, carries_box: bool, dt: f64) {
        let overhead = up.truncate().length() < OVERHEAD_LEAN * up.z;
        let count = |so_far: f64, goes_on: bool| if goes_on { so_far + dt } else { 0.0 };
        let along = DVec3::new(balloon.x, balloon.y, 0.0);
        let under = along + KEEP_UNDER_PER_S * DVec3::new(up.x, up.y, 0.0);
        let wanted = match way(self.steer, self.spot) {
            _ if !goes => DVec3::ZERO,
            None => under,
            Some((way, far_m)) => {
                let fast = under.dot(way).clamp(RUN_AT_LEAST_M_S, JOG_M_S);
                way * fast.min((2.0 * JOG_OFF_M_S2 * far_m).sqrt())
            }
        };
        self.velocity +=
            (wanted.clamp_length_max(JOG_M_S) - self.velocity).clamp_length_max(JOG_OFF_M_S2 * dt);
        let next = self.spot + self.velocity * dt;
        self.spot = field::walkable(next);
        let at_edge = self.spot != next;
        if at_edge {
            self.velocity = DVec3::ZERO;
        }
        self.walked_s = count(self.walked_s, goes);
        self.overhead_s = count(self.overhead_s, goes && overhead);
        self.lets_out |=
            self.overhead_s >= OVERHEAD_FOR_S || self.walked_s >= WALK_ALONG_AT_MOST_S || at_edge;
        self.lets_out &= goes;
        self.let_out_s = count(self.let_out_s, self.lets_out);
        self.carries_box_s = count(self.carries_box_s, self.lets_out && carries_box);
    }

    /// Which way the person will go, or let the balloon go.
    pub fn next_way(&self, wind: DVec3) -> DVec3 {
        way(self.steer, self.spot)
            .map(|w| w.0)
            .filter(|w| *w != DVec3::ZERO)
            .unwrap_or(wind)
    }

    /// Whether it is time to let go of the box.
    pub fn over(&self) -> bool {
        self.carries_box_s >= CARRIES_BOX_FOR_S || self.let_out_s >= LET_OUT_AT_MOST_S
    }

    /// The length of the launch cord a moment later.
    pub fn cord_m(&self, now_m: f64, params: &Params, dt: f64) -> f64 {
        let more_m = if self.lets_out {
            params.tether_length_m
        } else {
            0.0
        };
        let most = LET_OUT_M_S * dt;
        now_m + (params.launch_cord_m + more_m - now_m).clamp(-most, most)
    }
}

/// Which way the person was asked to go from where they are, and how far. No way at all means to stand still.
fn way(steer: Steer, from: DVec3) -> Option<(DVec3, f64)> {
    match steer {
        Steer::Unasked => None,
        Steer::To(place) => {
            let to_go = field::launch_place(place) - from;
            let far_m = to_go.truncate().length();
            Some((to_go.normalize_or_zero(), far_m))
        }
        Steer::Way(way) => Some((way.normalize_or_zero().extend(0.0), f64::INFINITY)),
    }
}

/// Whether going this way takes enough of the wind off the balloon for it to rise.
fn with_wind(wind: DVec3, way: DVec3) -> bool {
    wind.dot(way) > 0.5 * wind.length().max(0.2)
}

/// How fast the person can walk this way with the balloon, for so much more wind on it.
fn walking_speed_m_s(wind: DVec3, way: DVec3, more_m_s: f64) -> f64 {
    let (along, most) = (wind.dot(way), wind.length() + more_m_s);
    let fastest = along + (along.powi(2) + most.powi(2) - wind.length_squared()).sqrt();
    fastest.min(WALK_M_S)
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Steady wind at a height: slower near the grass, following the usual logarithmic profile.
pub fn wind_at(c: &Controls, height_m: f64) -> DVec3 {
    let z0 = GRASS_ROUGHNESS_M;
    let factor = (height_m.max(z0) / z0).ln() / (WIND_REFERENCE_HEIGHT_M / z0).ln();
    c.wind_speed_m_s * factor * DVec3::new(c.wind_heading_rad.cos(), c.wind_heading_rad.sin(), 0.0)
}

/// A balloon on the launch cord, and the person who holds it.
pub(crate) struct Held {
    pub spot: DVec3,
    pub velocity: DVec3,
    /// Which way they will go, or let the balloon go, if they stand now.
    pub next: DVec3,
    pub balloon: DVec3,
    pub wind: DVec3,
    pub cord_m: f64,
}

/// What the held balloon would run into if the person stopped as soon as they can. Then the wind holds it
/// downwind of them, and it swings on the way they went.
pub(crate) fn heads_for(p: &Params, obstacles: &[Rod], h: &Held) -> Option<Kind> {
    let way = if h.velocity == DVec3::ZERO {
        h.next
    } else {
        h.velocity
    };
    if way == DVec3::ZERO {
        return None;
    }
    let stop_m = h.velocity.length_squared() / (2.0 * JOG_OFF_M_S2);
    let stop = field::walkable(h.spot + h.velocity.normalize_or_zero() * stop_m);
    let long_m = h.cord_m + World::cords_drop_m(p) + forecast::HOOP_BELOW * p.diameter_m;
    let leans = h.wind.normalize_or_zero() * (h.wind.length() / BLOWN_OVER_BY_M_S).min(1.0);
    let aside = (leans * long_m + h.velocity * SWINGS_ON_S).clamp_length_max(long_m);
    let wide_m = 0.5 * p.diameter_m + STAYS_CLEAR_M;
    field::in_the_way(obstacles, h.balloon, stop + aside, way, wide_m)
}

impl World {
    /// Lays the empty balloon on the grass, downwind of the box, with the mouth towards the wind.
    pub fn new(params: Params, controls: &Controls) -> Self {
        params.validate();
        controls.validate();
        let envelope = Envelope::new(&params);
        let r = 0.5 * params.diameter_m;
        let downwind = DVec3::new(
            controls.wind_heading_rad.cos(),
            controls.wind_heading_rad.sin(),
            0.0,
        );
        let side = DVec3::Z.cross(downwind);

        // A sphere pressed almost flat. This shortens distances, so no film starts out stretched.
        let mouth_along = envelope.full_shape[POINTS - 1].z;
        let mut pos: Vec<DVec3> = envelope
            .full_shape
            .iter()
            .map(|q| {
                downwind * (q.z - mouth_along) + side * q.x + DVec3::Z * (0.04 * (r + q.y) + 0.01)
            })
            .collect();
        // `downwind, side, up` must keep the triangles facing outwards.
        assert!(
            volume(&pos, envelope.closed_surface()) > 0.0,
            "balloon starts inside out"
        );

        let half = 0.5 * params.box_size_m;
        let (behind_m, aside_m) = Self::box_from_hand_m(&params);
        let box_centre = -downwind * (CORD_HAND_UPWIND_M + behind_m) - side * aside_m;
        let radius = params.hoop_radius_m();
        let drop = Self::cords_drop_m(&params);
        // The slack line lies on the ground in a bow.
        let line_m = Self::line_m(&params);
        let straight_m = box_centre.length();
        let bow_m =
            (2.0 / std::f64::consts::PI) * (straight_m * (line_m - straight_m).max(0.0)).sqrt();
        for i in 0..TETHER_POINTS {
            let t = i as f64 / (TETHER_POINTS - 1) as f64;
            let from = DVec3::Z * 0.05 - downwind * 0.1;
            let to = box_centre + DVec3::Z * (params.box_size_m + 0.05);
            let aside = bow_m * (std::f64::consts::PI * t).sin();
            pos.push(from.lerp(to, t) - side * aside);
        }
        for i in 0..8 {
            let sign = |bit: usize| if i & bit != 0 { half } else { -half };
            pos.push(
                box_centre + downwind * sign(1) + side * sign(2) + DVec3::Z * (half + sign(4)),
            );
        }

        let mut links = Vec::new();
        // Three cords from the hoop meet at the top of the tether.
        for s in CORD_SEGMENTS {
            links.push(Link {
                a: point(RINGS - 1, s) as usize,
                b: TETHER_START,
                length_m: radius.hypot(drop),
                rod: false,
            });
        }
        let piece = line_m / (TETHER_POINTS - 1) as f64;
        for i in TETHER_START..BOX_START - 1 {
            links.push(Link {
                a: i,
                b: i + 1,
                length_m: piece,
                rod: false,
            });
        }
        // Short lines from the tether to the top corners of the box.
        for i in 4..8 {
            links.push(Link {
                a: BOX_START - 1,
                b: BOX_START + i,
                length_m: params.box_size_m,
                rod: false,
            });
        }
        for a in BOX_START..TOTAL_POINTS {
            for b in a + 1..TOTAL_POINTS {
                links.push(Link {
                    a,
                    b,
                    length_m: pos[a].distance(pos[b]),
                    rod: true,
                });
            }
        }

        let site = if params.at_upwind_end {
            field::site(-downwind)
        } else {
            DVec3::ZERO
        };
        for p in &mut pos {
            *p += site;
        }

        let volume_m3 = volume(&pos, envelope.closed_surface());
        let gas_kg = volume_m3 * air_density(params.air_temperature_k, params.air_pressure_pa);
        let heat = Heat {
            film_k: params.air_temperature_k,
            gas_k: params.air_temperature_k,
        };
        let hoop_shape = envelope.full_shape[mouth_points()]
            .iter()
            .map(|q| q.truncate())
            .collect();
        let mouth_on_grass = pos[mouth_points()].to_vec();
        let mut world = Self {
            prev: pos.clone(),
            vel: vec![DVec3::ZERO; TOTAL_POINTS],
            inv_inertia: vec![0.0; TOTAL_POINTS],
            force: vec![DVec3::ZERO; TOTAL_POINTS],
            gradient: vec![DVec3::ZERO; POINTS],
            wind: vec![DVec3::ZERO; POINTS],
            pos,
            links,
            hoop_shape,
            mouth_on_grass,
            site,
            upwind_at_start: -downwind,
            upwind: -downwind,
            cord_m: SHORT_CORD_M.min(params.launch_cord_m),
            walked_m: 0.0,
            walk_m_s: 0.0,
            turn_m_s: 0.0,
            carried: 0.0,
            walks: false,
            place: None,
            velocity: DVec3::ZERO,
            asked_before: None,
            launch: LaunchWalk::default(),
            box_pull_n: 0.0,
            phase: Phase::Filling,
            phase_time_s: 0.0,
            time_s: 0.0,
            ready_time_s: 0.0,
            gas_kg,
            cool_m3: 0.0,
            boundary_m: 0.0,
            warm_part: 1.0,
            heat,
            flows: Flows::default(),
            sunlit_area_m2: 0.0,
            frames: 0,
            volume_m3,
            overpressure_pa: 0.0,
            ram_pa: 0.0,
            filled: false,
            stalled_s: 0.0,
            air_in_kg: 0.0,
            air_out_kg: 0.0,
            obstacles: field::obstacles(&params).into(),
            hit: None,
            stopped: None,
            spent: None,
            envelope: Arc::new(envelope),
            params,
        };
        world.update_inertia();
        world
    }

    pub fn params(&self) -> &Params {
        &self.params
    }

    pub fn envelope(&self) -> &Envelope {
        &self.envelope
    }

    pub fn film_points(&self) -> &[DVec3] {
        &self.pos[..POINTS]
    }

    /// From where the three cords meet, down to the box.
    pub fn tether_points(&self) -> &[DVec3] {
        &self.pos[TETHER_START..BOX_START]
    }

    /// Bit 0 of the index is downwind at the start, bit 1 is sideways, bit 2 is up.
    pub fn box_corners(&self) -> &[DVec3] {
        &self.pos[BOX_START..]
    }

    pub fn mouth_centre(&self) -> DVec3 {
        self.pos[mouth_points()].iter().sum::<DVec3>() / SEGMENTS as f64
    }

    pub fn balloon_centre(&self) -> DVec3 {
        self.film_points().iter().sum::<DVec3>() / POINTS as f64
    }

    pub fn box_centre(&self) -> DVec3 {
        self.box_corners().iter().sum::<DVec3>() / 8.0
    }

    /// Where the mouth of the balloon was when the launch was set up.
    pub fn site(&self) -> DVec3 {
        self.site
    }

    /// Unit vector from the balloon towards the wind when the launch was set up.
    pub fn upwind_at_start(&self) -> DVec3 {
        self.upwind_at_start
    }

    pub fn towards_sun(&self) -> DVec3 {
        let (e, a) = (self.params.sun_elevation_rad, self.params.sun_azimuth_rad);
        DVec3::new(e.cos() * a.cos(), e.cos() * a.sin(), e.sin())
    }

    /// Whether there is enough lift, and nothing in the way, to start the launch walk.
    pub fn can_launch(&self, controls: &Controls) -> bool {
        self.phase == Phase::Heating
            && self.lift_kg() > self.weight_kg()
            && self.still_stopped(controls).is_none()
    }

    /// What the person stopped for, if the balloon was heading for something while they held it.
    pub fn stopped_for(&self, controls: &Controls) -> Option<Kind> {
        let stopped = self.still_stopped(controls).filter(|_| self.on_cord());
        stopped.map(|s| s.before)
    }

    /// They go on once they are asked something else, or the wind changes.
    fn still_stopped(&self, controls: &Controls) -> Option<Stopped> {
        let asks = !matches!(controls.steer, Steer::Unasked | Steer::Way(DVec2::ZERO));
        let wind = wind_at(controls, WIND_REFERENCE_HEIGHT_M);
        self.stopped
            .filter(|s| s.wind == wind && !(asks && s.steer != controls.steer))
    }

    /// Starts the launch walk. If that is not possible, or if it has begun, lets go at once.
    pub fn launch(&mut self, controls: &Controls) {
        if self.can_launch(controls) {
            self.stopped = None;
            self.asked_before = None; // a place asked for just now was for before the launch
            self.enter(Phase::Launching);
        } else {
            self.release();
        }
    }

    /// Lets go of the box at once, whether or not the balloon can lift it.
    pub fn release(&mut self) {
        if matches!(self.phase, Phase::Heating | Phase::Launching) {
            self.enter(Phase::Released);
        }
    }

    fn enter(&mut self, phase: Phase) {
        if phase == Phase::Launching {
            let hand = self.cord_hand();
            let along = DVec3::Z.cross(self.upwind);
            self.launch = LaunchWalk {
                spot: DVec3::new(hand.x, hand.y, 0.0),
                velocity: match self.place {
                    Some(_) => self.velocity,
                    None => self.upwind * self.walk_m_s + along * self.turn_m_s,
                },
                ..LaunchWalk::default()
            };
        }
        if phase == Phase::Released && self.phase == Phase::Launching {
            self.vel[BOX_START..].fill(self.launch.velocity); // it was carried along
        }
        self.phase = phase;
        self.phase_time_s = 0.0;
        if phase == Phase::Released {
            self.carried = 0.0; // lets go of the box too, if it is still in hand
        }
        self.update_inertia();
    }

    /// Where the box waits, as seen from the hand that holds the cord: how far behind it, and how far to
    /// the side. Near enough for the line to stay slack wherever the balloon is on the launch cord,
    /// because it is made to break easily.
    fn box_from_hand_m(params: &Params) -> (f64, f64) {
        let up_m = CORD_HAND_HEIGHT_M - params.box_size_m;
        // The balloon is furthest from the box when the cord points straight away from it.
        let most_m = (0.98 * Self::line_m(params) - params.launch_cord_m).max(0.0);
        let level_m2 = (most_m.powi(2) - up_m.powi(2)).max(0.0);
        let aside_m = level_m2.sqrt().min(BOX_ASIDE_M);
        let behind_m = (level_m2 - aside_m.powi(2)).max(0.0).sqrt();
        (behind_m.min(BOX_BEHIND_HAND_M), aside_m)
    }

    /// Length of the line, from where the hoop's three cords meet down to the box.
    fn line_m(params: &Params) -> f64 {
        params.tether_length_m - Self::cords_drop_m(params)
    }

    fn cords_drop_m(params: &Params) -> f64 {
        (2.0 * params.hoop_radius_m()).min(0.5 * params.tether_length_m)
    }

    fn outside_density(&self) -> f64 {
        air_density(self.params.air_temperature_k, self.params.air_pressure_pa)
    }

    fn inside_density(&self) -> f64 {
        air_density(self.heat.gas_k, self.params.air_pressure_pa)
    }

    fn warm_m3(&self) -> f64 {
        (self.volume_m3 - self.cool_m3).max(0.0)
    }

    /// Where the person holds the launch cord.
    pub fn cord_hand(&self) -> DVec3 {
        let spot = match self.place {
            _ if self.phase == Phase::Launching => self.launch.spot,
            Some(place) => place,
            None => self.mouth_place() + self.upwind * (CORD_HAND_UPWIND_M + self.walked_m),
        };
        spot + DVec3::Z * CORD_HAND_HEIGHT_M
    }

    /// The side of the tarp the person works on.
    pub fn upwind(&self) -> DVec3 {
        self.upwind
    }

    pub fn tarp_middle(&self) -> DVec3 {
        self.site - self.upwind_at_start * MOUTH_FROM_MIDDLE_M
    }

    /// The place on the tarp where the mouth is held while filling.
    pub fn mouth_place(&self) -> DVec3 {
        self.tarp_middle() + self.upwind * MOUTH_FROM_MIDDLE_M
    }

    /// How much of the launch cord is out.
    pub fn cord_m(&self) -> f64 {
        self.cord_m
    }

    /// Whether the fan is at the hoop and running. In more wind than this, the builder needs no fan.
    pub fn fan_runs(&self, controls: &Controls) -> bool {
        self.phase == Phase::Filling && controls.wind_speed_m_s <= FAN_UP_TO_WIND_M_S
    }

    /// Whether the hoop has turned over, so that its opening faces into the balloon.
    #[cfg(test)]
    fn hoop_turned_over(&self) -> bool {
        let middle = |ring: usize| {
            let sum: DVec3 = (0..SEGMENTS)
                .map(|k| self.pos[point(ring, k) as usize])
                .sum();
            sum / SEGMENTS as f64
        };
        let out: DVec3 = self
            .envelope
            .lid
            .iter()
            .map(|t| area_vector(&self.pos, t))
            .sum();
        out.dot(middle(RINGS - 4) - middle(RINGS - 1)) > 0.0
    }

    fn lowest_film_m(&self) -> f64 {
        let film = &self.pos[..POINTS];
        film.iter().map(|p| p.z).fold(f64::INFINITY, f64::min)
    }

    /// Whether it has been filled as far as it should be. The person then holds the hoop up until the
    /// balloon can carry itself.
    pub fn filled(&self) -> bool {
        self.filled
    }

    /// Whether the person has the box in one hand.
    pub fn box_carried(&self) -> bool {
        self.carried > 0.0
    }

    /// How far the balloon is walked upwind before the launch.
    fn room_for_launch_m(&self, c: &Controls, upwind: DVec3) -> f64 {
        if c.wind_speed_m_s > WALK_UP_TO_WIND_M_S {
            return 0.0;
        }
        (ROOM_FOR_LAUNCH_S * c.wind_speed_m_s).min(self.room_m(upwind))
    }

    /// How far it is from the tarp, this way, to where the balloon can still be walked.
    fn room_m(&self, upwind: DVec3) -> f64 {
        let from = self.tarp_middle() + upwind * (MOUTH_FROM_MIDDLE_M + CORD_HAND_UPWIND_M);
        field::room_m(from, upwind)
    }

    /// What the person goes by: after stopping for something, only what they are asked after that.
    fn steer(&self, controls: &Controls) -> Steer {
        if self.still_stopped(controls).is_some() || self.spent == Some(controls.steer) {
            Steer::Way(DVec2::ZERO)
        } else {
            controls.steer
        }
    }

    /// Stops walking, because the balloon heads for something.
    fn stop_for(&mut self, kind: Kind, controls: &Controls) {
        self.stopped = Some(Stopped {
            before: kind,
            steer: controls.steer,
            wind: wind_at(controls, WIND_REFERENCE_HEIGHT_M),
        });
        if self.phase == Phase::Launching {
            self.spent = Some(controls.steer);
            self.place = Some(self.launch.spot);
            self.velocity = self.launch.velocity;
            self.enter(Phase::Heating);
        }
    }

    /// Walks round the tarp as the wind turns, taking the box along. Once the balloon carries
    /// itself, lets the cord out and walks it upwind.
    fn tend(&mut self, controls: &Controls, dt: f64) {
        self.stopped = self.still_stopped(controls);
        self.spent = self.spent.filter(|s| *s == controls.steer);
        match self.phase {
            Phase::Launching => return self.walk_along(controls, dt),
            Phase::Released | Phase::Finished => return,
            _ => {}
        }
        let wind_m_s = controls.wind_speed_m_s;
        let radius_m = MOUTH_FROM_MIDDLE_M + CORD_HAND_UPWIND_M + self.walked_m;
        let round_m = if wind_m_s > 0.2 {
            let heading = controls.wind_heading_rad;
            let wanted = -DVec3::new(heading.cos(), heading.sin(), 0.0);
            let now = self.upwind;
            now.cross(wanted).z.atan2(now.dot(wanted)) * radius_m
        } else {
            0.0
        };
        // Slows down in time to stop there.
        let wanted = (2.0 * TURN_M_S2 * round_m.abs()).sqrt().min(WALK_ROUND_M_S);
        let most = TURN_M_S2 * dt;
        self.turn_m_s += (wanted.copysign(round_m) - self.turn_m_s).clamp(-most, most);
        let turn = DQuat::from_rotation_z(self.turn_m_s * dt / radius_m);
        self.upwind = turn * self.upwind;
        // Stays on the field while going round.
        self.walked_m = self.walked_m.min(self.room_m(self.upwind));
        if self.phase == Phase::Heating {
            // Well before the launch, also with a light box.
            let carries_itself = self.lift_kg()
                > (1.4 * (self.envelope.film_kg + self.params.hoop_mass_kg()))
                    .min(self.weight_kg());
            let wanted = if carries_itself {
                self.params.launch_cord_m
            } else {
                SHORT_CORD_M.min(self.params.launch_cord_m)
            };
            let most = CORD_OUT_M_S * dt;
            self.cord_m += (wanted - self.cord_m).clamp(-most, most);

            let ready = carries_itself && self.cord_m >= self.params.launch_cord_m - 1e-9;
            let asked = controls.steer != Steer::Unasked;
            if asked || self.place.is_some() {
                self.walk_as_asked(controls, ready, dt);
                return self.place_box(turn);
            }
            let left_m = self.room_for_launch_m(controls, self.upwind) - self.walked_m;
            let to_go = left_m > 0.01;
            let clear_m = self.lowest_film_m();
            let clear = clear_m > self.clear_to_go_m(false);
            let goes = to_go && ready && clear;
            self.walks = goes || self.walk_m_s > 0.0;
            if goes || self.walk_m_s == 0.0 {
                let carry = if goes { dt } else { -dt };
                self.carried = (self.carried + carry / PICK_UP_BOX_S).clamp(0.0, 1.0);
            }
            let pace = (clear_m - CLEAR_TO_WALK_M) / (CLEAR_TO_WALK_FAST_M - CLEAR_TO_WALK_M);
            let wanted = if goes && self.carried == 1.0 {
                (pace.clamp(SLOWEST_PACE, 1.0) * WALK_UPWIND_M_S)
                    .min((2.0 * SLOW_DOWN_M_S2 * left_m).sqrt())
            } else {
                0.0
            };
            self.walk_m_s +=
                (wanted - self.walk_m_s).clamp(-SLOW_DOWN_M_S2 * dt, SET_OFF_M_S2 * dt);
            self.walked_m += self.walk_m_s * dt;
        }
        self.place_box(turn);
    }

    /// Walks the balloon to where the person was asked to go, or that way, once it is `ready`.
    fn walk_as_asked(&mut self, controls: &Controls, ready: bool, dt: f64) {
        let here = self.place.unwrap_or_else(|| {
            let hand = self.cord_hand();
            DVec3::new(hand.x, hand.y, 0.0)
        });
        if self.place.is_none() {
            let along = DVec3::Z.cross(self.upwind);
            self.velocity = self.upwind * self.walk_m_s + along * self.turn_m_s;
        }
        self.place = Some(here);
        let wind = wind_at(controls, self.balloon_centre().z);
        let (mut way, far_m) = way(self.steer(controls), here).unwrap_or_default();
        let mut brakes = self.stopped.is_some();
        if !brakes
            && let Some(kind) = heads_for(
                &self.params,
                &self.obstacles,
                &Held {
                    spot: here,
                    velocity: self.velocity,
                    next: DVec3::ZERO,
                    balloon: self.balloon_centre(),
                    wind,
                    cord_m: self.cord_m,
                },
            )
        {
            brakes = true;
            // Already asked to turn back or to stand, they only have to slow down first.
            if way.dot(self.velocity) > 0.0 {
                self.stop_for(kind, controls);
                way = DVec3::ZERO;
            }
        }
        let to_go = way != DVec3::ZERO && far_m > THERE_M;
        let clear_m = self.lowest_film_m();
        let with_wind = with_wind(wind, way);
        let clear = clear_m > self.clear_to_go_m(with_wind);
        let goes = to_go && ready && clear;
        let moves = self.velocity != DVec3::ZERO;
        self.walks = to_go || moves;
        if goes || !moves {
            let carry = if goes { dt } else { -dt };
            self.carried = (self.carried + carry / PICK_UP_BOX_S).clamp(0.0, 1.0);
        }
        let wanted = if goes && self.carried == 1.0 {
            let pace = (clear_m - CLEAR_TO_WALK_M) / (CLEAR_TO_WALK_FAST_M - CLEAR_TO_WALK_M);
            let pace = if with_wind { 1.0 } else { pace };
            let more_m_s = WALK_UPWIND_M_S.max(WIND_WHILE_WALKED_M_S - wind.length());
            let fast = walking_speed_m_s(wind, way, pace.clamp(SLOWEST_PACE, 1.0) * more_m_s);
            way * fast.min((2.0 * GENTLY_M_S2 * far_m).sqrt())
        } else {
            DVec3::ZERO
        };
        let change = wanted - self.velocity;
        let speeds_up = wanted.length() > self.velocity.length();
        let most = if brakes {
            JOG_OFF_M_S2 // as `heads_for` expects
        } else if speeds_up && !with_wind {
            SET_OFF_M_S2
        } else if goes {
            GENTLY_M_S2
        } else if self.velocity.length() > WALK_M_S {
            JOG_OFF_M_S2 // after a launch that was called off
        } else {
            SLOW_DOWN_M_S2
        };
        self.velocity += change.clamp_length_max(most * dt);
        let next = here + self.velocity * dt;
        let there = field::walkable(next);
        if there != next {
            self.velocity = DVec3::ZERO;
        }
        self.place = Some(there);
    }

    /// How high the lowest film has to be to walk the balloon.
    fn clear_to_go_m(&self, with_wind: bool) -> f64 {
        if with_wind && self.carried > 0.0 {
            CLEAR_TO_GO_ON_WITH_WIND_M
        } else if with_wind {
            CLEAR_WITH_WIND_M
        } else if self.carried > 0.0 {
            CLEAR_TO_WALK_M
        } else if self.place.is_some() {
            CLEAR_WHEN_ASKED_M
        } else {
            CLEAR_TO_SET_OUT_M
        }
    }

    /// Whether the person was asked to go somewhere, but has to wait for the balloon to rise first.
    pub fn too_low_to_walk(&self) -> bool {
        self.phase == Phase::Heating
            && self.place.is_some()
            && self.walks
            && self.carried == 0.0
            && self.velocity == DVec3::ZERO
    }

    /// What the person was asked since the launch walk began.
    fn asked_at_launch(&self, controls: &Controls) -> Steer {
        match controls.steer {
            Steer::Way(DVec2::ZERO) => Steer::Unasked,
            Steer::Way(_) => controls.steer,
            steer if self.asked_before.is_none_or(|before| before == steer) => Steer::Unasked,
            steer => steer,
        }
    }

    /// Where the person was asked to go, until they are there.
    pub fn going_to(&self, controls: &Controls) -> Option<DVec3> {
        let steer = match self.phase {
            Phase::Launching => self.asked_at_launch(controls),
            Phase::Released | Phase::Finished => return None,
            _ => self.steer(controls),
        };
        let Steer::To(place) = steer else {
            return None;
        };
        let place = field::launch_place(place);
        let hand = self.cord_hand();
        (hand.truncate().distance(place.truncate()) > 0.3).then_some(place)
    }

    /// Walks with the wind until the balloon is overhead, and then lets the cord out until it pulls on
    /// the box. Stands still while there is not enough lift.
    fn walk_along(&mut self, controls: &Controls, dt: f64) {
        self.carried = (self.carried + dt / PICK_UP_BOX_S).min(1.0);
        let goes = self.carried == 1.0 && self.lift_kg() > self.weight_kg();
        let up = self.balloon_centre() - self.cord_hand();
        let carries_box = self.box_pull_n > self.params.payload_mass_kg * GRAVITY_M_S2;
        let wind = wind_at(controls, self.balloon_centre().z);
        self.launch.steer = self.asked_at_launch(controls);
        let held = Held {
            spot: self.launch.spot,
            velocity: self.launch.velocity,
            next: if goes {
                self.launch.next_way(wind)
            } else {
                DVec3::ZERO
            },
            balloon: self.balloon_centre(),
            wind,
            cord_m: self.cord_m,
        };
        if let Some(kind) = heads_for(&self.params, &self.obstacles, &held) {
            self.stop_for(kind, controls);
            return self.place_box(DQuat::IDENTITY);
        }
        let balloon = self.vel[..POINTS].iter().sum::<DVec3>() / POINTS as f64;
        self.launch.step(balloon, up, goes, carries_box, dt);
        self.cord_m = self.launch.cord_m(self.cord_m, &self.params, dt);
        self.place_box(DQuat::IDENTITY);
    }

    /// Puts the box where the person has it, in hand or on the ground, turned by `turn` since before.
    fn place_box(&mut self, turn: DQuat) {
        let t = smooth(self.carried);
        let blend = |on_ground: f64, carried: f64| on_ground + (carried - on_ground) * t;
        let hand = self.cord_hand();
        let (behind_m, aside_m) = Self::box_from_hand_m(&self.params);
        let place = DVec3::new(hand.x, hand.y, 0.0)
            + self.upwind * blend(behind_m, CARRIED_BEHIND_M)
            + DVec3::Z.cross(self.upwind) * blend(aside_m, CARRIED_ASIDE_M)
            + DVec3::Z * (0.5 * self.params.box_size_m + blend(0.0, CARRIED_UP_M));
        let was = self.box_centre();
        for x in &mut self.pos[BOX_START..] {
            *x = place + turn * (*x - was);
        }
    }

    /// Whether the balloon is still on the launch cord.
    pub fn on_cord(&self) -> bool {
        !matches!(self.phase, Phase::Released | Phase::Finished)
    }

    fn weight_kg(&self) -> f64 {
        let p = &self.params;
        self.envelope.film_kg + p.hoop_mass_kg() + p.tether_mass_kg + p.payload_mass_kg
    }

    fn lift_kg(&self) -> f64 {
        (self.outside_density() - self.inside_density()) * self.warm_m3()
    }

    /// How much warmer than outside the air inside must get before the box is let go, in kelvin.
    /// `None` if no temperature is enough.
    pub fn warmth_needed(params: &Params) -> Option<f64> {
        let envelope = Envelope::new(params);
        let total_kg = envelope.film_kg
            + params.hoop_mass_kg()
            + params.tether_mass_kg
            + params.payload_mass_kg
            + params.release_spare_kg;
        let outside = air_density(params.air_temperature_k, params.air_pressure_pa);
        let lift = |extra_k: f64| {
            let inside = air_density(params.air_temperature_k + extra_k, params.air_pressure_pa);
            // The air put in expands, until the balloon is full and some leaves.
            let part = (KEPT * params.cold_fill_fraction * outside / inside).min(NATURAL_FILL);
            (outside - inside) * part * envelope.full_volume_m3
        };
        let (mut lo, mut hi) = (0.0, MOST_WARMTH_K);
        if lift(hi) < total_kg {
            return None;
        }
        for _ in 0..50 {
            let middle = 0.5 * (lo + hi);
            if lift(middle) < total_kg {
                lo = middle
            } else {
                hi = middle
            }
        }
        Some(hi)
    }

    /// How much warmer than outside the air now inside must get before the balloon is let go. Warm air
    /// that weighs m lifts m (T_inside / T_outside - 1), as long as it has room to expand. `None` if so
    /// little is left that no temperature is enough.
    pub fn warmth_needed_now(&self) -> Option<f64> {
        let needed_kg = self.weight_kg() + self.params.release_spare_kg;
        let needed_k = self.params.air_temperature_k * needed_kg / self.gas_kg;
        (needed_k < MOST_WARMTH_K).then_some(needed_k)
    }

    /// How much warmer than outside the air inside would end up, in kelvin, if the sun and wind
    /// stayed as they are now.
    pub fn warmth_coming(&self, controls: &Controls) -> f64 {
        self.warmth_settled(self.surroundings(controls))
    }

    fn warmth_settled(&self, surroundings: Surroundings) -> f64 {
        // Once settled, no heat flows between film and air inside.
        let (mut lo, mut hi) = (-40.0, 150.0);
        for _ in 0..50 {
            let middle = 0.5 * (lo + hi);
            let k = self.params.air_temperature_k + middle;
            let f = Heat {
                film_k: k,
                gas_k: k,
            }
            .flows(&self.params, self.envelope.film_area_m2, surroundings);
            if f.light_to_film() > f.film_to_outside_air + f.film_to_sky_and_ground {
                lo = middle
            } else {
                hi = middle
            }
        }
        lo
    }

    /// Where the balloon will go if nothing changes. Before the launch, it is the launch that starts once there
    /// is enough lift, or now if there is. `None` if this sun will not give enough, or after the end.
    pub fn forecast(&self, controls: &Controls) -> Option<Forecast> {
        let p = &self.params;
        let held = self.on_cord();
        if let Some(kind) = self.stopped_for(controls) {
            return Some(Forecast::stopped(self.box_centre(), kind));
        }
        // Once the person is on the way, there is no more waiting for spare lift.
        let needed_kg = if self.phase == Phase::Launching {
            self.weight_kg()
        } else {
            self.weight_kg() + p.release_spare_kg
        };
        // How much it will hold, if it is still being filled.
        let filling = matches!(self.phase, Phase::Filling | Phase::Standing);
        let warm_kg = if filling {
            let enough_m3 = KEPT * p.cold_fill_fraction * self.envelope.full_volume_m3;
            self.gas_kg.max(enough_m3 * self.outside_density())
        } else {
            self.gas_kg
        };
        let coming_k = if filling {
            // As it will be once it stands.
            let radius_m = (0.75 * warm_kg / self.outside_density() / std::f64::consts::PI).cbrt();
            self.warmth_settled(Surroundings {
                sunlight_w_m2: controls.sunlight_w_m2,
                sunlit_area_m2: std::f64::consts::PI * radius_m * radius_m,
                fullness: p.cold_fill_fraction,
                warm_part: 1.0,
                air_speed_m_s: wind_at(controls, 0.5 * p.diameter_m).length(),
            })
        } else {
            self.warmth_coming(controls)
        };
        let coming_kg = warm_kg * coming_k / p.air_temperature_k;
        if self.phase == Phase::Finished || held && coming_kg.max(self.lift_kg()) < needed_kg {
            return None;
        }
        let lift_kg = if held {
            self.lift_kg().max(needed_kg)
        } else {
            self.lift_kg()
        };
        let warm_m3 = (warm_kg + lift_kg) / self.outside_density();
        let velocity = self.vel[..POINTS].iter().sum::<DVec3>() / POINTS as f64;
        let mut start = forecast::Start {
            params: p,
            controls,
            obstacles: &self.obstacles,
            balloon: self.balloon_centre(),
            balloon_velocity: velocity,
            box_at: self.box_centre(),
            box_velocity: self.vel[BOX_START..].iter().sum::<DVec3>() / 8.0,
            walk: None,
            hand_height_m: CORD_HAND_HEIGHT_M,
            cord_m: self.cord_m,
            volume_m3: self.volume_m3.max(warm_m3),
            warm_m3,
            warm_kg,
            lift_kg,
            lift_coming_kg: coming_kg,
            own_kg: self.weight_kg() - p.payload_mass_kg,
            cords_m: Self::cords_drop_m(p),
            line_m: Self::line_m(p),
        };
        if self.phase == Phase::Launching {
            start.walk = Some(LaunchWalk {
                steer: self.asked_at_launch(controls),
                ..self.launch
            });
        } else if held {
            let upwind = -wind_at(controls, WIND_REFERENCE_HEIGHT_M).normalize_or(-self.upwind);
            let from_tarp = |walked_m: f64| {
                let hand_m = MOUTH_FROM_MIDDLE_M + CORD_HAND_UPWIND_M + walked_m;
                let hand = self.tarp_middle() + upwind * hand_m;
                DVec3::new(hand.x, hand.y, 0.0)
            };
            let stand = |start: &mut forecast::Start, spot: DVec3| {
                start.walk = Some(LaunchWalk {
                    spot,
                    ..LaunchWalk::default()
                });
                start.box_at = spot + DVec3::Z * (CARRIED_UP_M + 0.5 * p.box_size_m);
                start.lean();
            };
            start.cord_m = p.launch_cord_m;
            let here = self.place.unwrap_or(from_tarp(self.walked_m));
            stand(&mut start, here);
            let room_m = self.room_for_launch_m(controls, upwind);
            let steer = self.steer(controls);
            let goal = match steer {
                Steer::To(place) => Some(field::launch_place(place)),
                Steer::Unasked if self.place.is_none() && room_m > self.walked_m => {
                    Some(from_tarp(room_m))
                }
                _ => None,
            };
            let too_low = |start: &forecast::Start| {
                let way = goal.map_or(DVec3::ZERO, |goal| (goal - here).normalize_or_zero());
                let wind = wind_at(controls, start.balloon.z);
                start.too_low_to_walk(with_wind(wind, way))
            };
            if matches!(steer, Steer::To(_)) {
                // They wait with that until the balloon has enough lift to rise off the grass.
                while too_low(&start) && start.lift_kg < 0.97 * coming_kg {
                    start.lift_kg += 0.1;
                    start.warm_m3 = (warm_kg + start.lift_kg) / self.outside_density();
                    start.lean();
                }
            }
            if let Some(goal) = goal
                && !too_low(&start)
            {
                stand(&mut start, goal);
            } else {
                start.lift_kg = lift_kg;
                start.warm_m3 = warm_m3;
                stand(&mut start, here);
            }
        }
        Some(forecast::forecast(&start))
    }

    pub fn readout(&self) -> Readout {
        let climb = self.vel[BOX_START..].iter().map(|v| v.z).sum::<f64>() / 8.0;
        Readout {
            phase: self.phase,
            time_s: self.time_s,
            air_inside_k: self.heat.gas_k,
            film_k: self.heat.film_k,
            volume_m3: self.volume_m3,
            warm_m3: self.warm_m3(),
            full_volume_m3: self.envelope.full_volume_m3,
            lift_kg: self.lift_kg(),
            weight_kg: self.weight_kg(),
            box_height_m: self
                .box_corners()
                .iter()
                .map(|c| c.z)
                .fold(f64::INFINITY, f64::min)
                .max(0.0),
            climb_m_s: climb,
            overpressure_pa: self.overpressure_pa,
            air_in_kg: self.air_in_kg,
            air_out_kg: self.air_out_kg,
            sunlit_area_m2: self.sunlit_area_m2,
            flows: self.flows,
        }
    }

    fn update_inertia(&mut self) {
        let p = &self.params;
        let carried_air = (self.gas_kg
            + self.cool_m3 * self.outside_density()
            + ADDED_MASS_SPHERE * self.outside_density() * self.volume_m3)
            / self.envelope.film_area_m2;
        let air_kg_m2 = carried_air.max(CLINGING_AIR_M * self.outside_density());
        for ((w, area), kg) in self
            .inv_inertia
            .iter_mut()
            .zip(&self.envelope.film_area_per_point_m2)
            .zip(&self.envelope.film_kg_per_point)
        {
            *w = 1.0 / (kg + air_kg_m2 * area);
        }
        for w in &mut self.inv_inertia[mouth_points()] {
            *w = 1.0 / (1.0 / *w + p.hoop_mass_kg() / SEGMENTS as f64);
        }
        self.inv_inertia[TETHER_START..BOX_START].fill(TETHER_POINTS as f64 / p.tether_mass_kg);
        let box_held = !matches!(self.phase, Phase::Released | Phase::Finished);
        self.inv_inertia[BOX_START..].fill(if box_held {
            0.0
        } else {
            8.0 / p.payload_mass_kg
        });
        if matches!(self.phase, Phase::Filling | Phase::Standing) {
            self.inv_inertia[mouth_points()].fill(0.0);
        }
    }

    /// Where the hands hold point `k` of the mouth.
    fn hand_target(&self, k: usize) -> DVec3 {
        let p = &self.params;
        let angle = std::f64::consts::TAU * k as f64 / SEGMENTS as f64;
        let side = self.upwind.cross(DVec3::Z);
        let held_height = HANDS_HEIGHT_M.max(p.hoop_radius_m() + HELD_CLEAR_M);
        // Upright at 0. At a quarter turn the hoop faces the grass.
        let (tip, height) = match self.phase {
            Phase::Filling => (0.0, held_height),
            _ => {
                let t = smooth(self.phase_time_s / p.standing_time_s);
                (TIPPED_RAD * t, held_height)
            }
        };
        let centre = self.mouth_place() + DVec3::Z * height;
        let up = DVec3::Z * tip.cos() + self.upwind * tip.sin();
        let held = centre + p.hoop_radius_m() * (side * angle.cos() + up * angle.sin());
        if self.phase == Phase::Filling && self.phase_time_s < PICK_UP_S {
            self.mouth_on_grass[k].lerp(held, smooth(self.phase_time_s / PICK_UP_S))
        } else {
            held
        }
    }

    /// Advances the launch by one [`crate::FRAME_DT_S`].
    pub fn step(&mut self, controls: &Controls) {
        controls.validate();
        if self.phase == Phase::Finished {
            return;
        }
        let dt = crate::FRAME_DT_S;
        self.time_s += dt;
        self.phase_time_s += dt;
        self.advance_phase(controls, dt);
        self.tend(controls, dt);
        self.exchange_heat(controls, dt);
        self.update_inertia();
        self.move_everything(controls, dt);
        self.volume_m3 = volume(&self.pos, self.envelope.closed_surface());
        assert!(
            self.volume_m3.is_finite() && self.volume_m3 > 0.0,
            "balloon volume is {} m3",
            self.volume_m3
        );
        self.frames += 1;
        self.hit = self.touched();
        if self.hit.is_some() {
            self.enter(Phase::Finished);
        }
    }

    /// What the balloon got caught in, if anything.
    pub fn hit(&self) -> Option<Hit> {
        self.hit
    }

    /// Whether the film, the line or the box is in something. The launch cord can slip off.
    fn touched(&self) -> Option<Hit> {
        let middle = self.balloon_centre();
        let reach_m = self
            .pos
            .iter()
            .map(|p| p.distance(middle))
            .fold(0.0, f64::max);
        self.obstacles
            .iter()
            .filter(|rod| rod.distance_m(middle) < reach_m + TOUCHES_M)
            .find_map(|rod| {
                let place = self.pos.iter().find(|p| rod.distance_m(**p) < TOUCHES_M)?;
                Some(Hit {
                    kind: rod.kind,
                    place: *place,
                })
            })
    }

    fn advance_phase(&mut self, controls: &Controls, dt: f64) {
        if self.phase != Phase::Launching || self.asked_before.is_none() {
            self.asked_before = Some(controls.steer);
        }
        match self.phase {
            Phase::Filling => {
                let enough = self.params.cold_fill_fraction * self.envelope.full_volume_m3;
                // Or as full as the fan and the wind can make it.
                let stalled = self.gas_volume() > 0.5 * enough
                    && self.ram_pa > 0.0
                    && self.turn_m_s.abs() < 0.01 // not while walking round to face the wind
                    && self.overpressure_pa > STALLED * self.ram_pa;
                self.stalled_s = if stalled { self.stalled_s + dt } else { 0.0 };
                self.filled |= self.gas_volume() >= enough || self.stalled_s >= STALLED_FOR_S;
                let own_kg = self.envelope.film_kg + self.params.hoop_mass_kg();
                if self.filled && self.lift_kg() > STANDS_WITH_LIFT * own_kg {
                    self.enter(Phase::Standing);
                }
            }
            Phase::Standing => {
                if self.phase_time_s >= self.params.standing_time_s {
                    self.enter(Phase::Heating);
                }
            }
            Phase::Heating => {
                let enough = self.lift_kg() > self.weight_kg() + self.params.release_spare_kg
                    && !self.walks
                    && self.stopped.is_none();
                self.ready_time_s = if enough { self.ready_time_s + dt } else { 0.0 };
                if controls.auto_release && self.ready_time_s >= RELEASE_DELAY_S {
                    self.enter(Phase::Launching);
                }
            }
            Phase::Launching => {
                if self.launch.over() {
                    self.enter(Phase::Released);
                }
            }
            Phase::Released => {
                if self.box_centre().z > FINISH_HEIGHT_M {
                    self.enter(Phase::Finished);
                }
            }
            Phase::Finished => {}
        }
    }

    /// Volume the warm air takes up at outside pressure.
    fn gas_volume(&self) -> f64 {
        self.gas_kg / self.inside_density()
    }

    /// Area through which air can pass between the inside and the outside.
    fn open_area(&self) -> f64 {
        let radius = self.params.hoop_radius_m();
        if self.phase == Phase::Filling {
            // Held up to the fan, which blows the loose film out of the way.
            return self.params.filling_opening * std::f64::consts::PI * radius * radius;
        }
        // Close to the grass, air can only pass through the gap below the hoop.
        let gap = std::f64::consts::TAU * radius * (self.mouth_centre().z.max(0.0) + GRASS_GAP_M);
        (std::f64::consts::PI * radius * radius).min(gap) * self.not_collapsed()
    }

    /// 1 for a mouth that is clear, falling to 0 as the last of the air leaves and film blocks it.
    fn not_collapsed(&self) -> f64 {
        let fraction = self.volume_m3 / self.envelope.full_volume_m3;
        ((fraction - EMPTY_FRACTION) / (COLLAPSED_FRACTION - EMPTY_FRACTION)).clamp(0.0, 1.0)
    }

    /// Lets a volume of air out through the mouth, or in if it is negative.
    fn pass_mouth(&mut self, out_m3: f64) {
        if out_m3 > 0.0 {
            // The mouth is at the bottom, so the cool air leaves first.
            let cool_m3 = out_m3.min(self.cool_m3);
            self.cool_m3 -= cool_m3;
            let warm_kg = (out_m3 - cool_m3) * self.inside_density();
            self.gas_kg -= warm_kg;
            self.air_out_kg += cool_m3 * self.outside_density() + warm_kg;
        } else {
            let kg = -out_m3 * self.outside_density();
            if self.phase == Phase::Filling {
                // The fan stirs it all.
                self.heat
                    .mix_in(self.gas_kg, kg, self.params.air_temperature_k);
                self.gas_kg += kg;
            } else {
                self.cool_m3 -= out_m3;
            }
            self.air_in_kg += kg;
        }
    }

    fn exchange_heat(&mut self, controls: &Controls, dt: f64) {
        if self.frames.is_multiple_of(6) {
            self.sunlit_area_m2 =
                shadow_area(&self.pos[..POINTS], &self.envelope.film, self.towards_sun());
        }
        let surroundings = self.surroundings(controls);
        self.flows = self.heat.step(
            &self.params,
            self.envelope.film_area_m2,
            self.envelope.film_kg,
            self.gas_kg,
            surroundings,
            dt,
        );
    }

    fn surroundings(&self, controls: &Controls) -> Surroundings {
        let centre = self.balloon_centre();
        let velocity = self.vel[..POINTS].iter().sum::<DVec3>() / POINTS as f64;
        Surroundings {
            sunlight_w_m2: controls.sunlight_w_m2,
            sunlit_area_m2: self.sunlit_area_m2,
            fullness: self.volume_m3 / self.envelope.full_volume_m3,
            warm_part: self.warm_part,
            air_speed_m_s: (wind_at(controls, centre.z) - velocity).length(),
        }
    }

    /// Finds the height above which the film encloses exactly the warm air.
    fn find_boundary(&mut self) {
        self.boundary_m = self.mouth_centre().z;
        self.warm_part = 1.0;
        if self.cool_m3 <= 0.0 {
            return;
        }
        // Middle height, upward part of the area, and area of each triangle.
        let pieces: Vec<(f64, f64, f64)> = self
            .envelope
            .closed_surface()
            .map(|t| {
                let area = area_vector(&self.pos, t);
                let height = t.iter().map(|&i| self.pos[i as usize].z).sum::<f64>() / 3.0;
                (height, area.z, area.length())
            })
            .collect();
        // Volume above a height, by the divergence theorem. The same sum as the lift.
        let above = |z: f64| -> f64 { pieces.iter().map(|p| (p.0 - z).max(0.0) * p.1).sum() };
        let warm_m3 = self.warm_m3();
        let heights = pieces.iter().map(|p| p.0);
        let mut lo = heights.clone().fold(f64::INFINITY, f64::min);
        let mut hi = heights.fold(f64::NEG_INFINITY, f64::max);
        for _ in 0..45 {
            let middle = 0.5 * (lo + hi);
            if above(middle) > warm_m3 {
                lo = middle
            } else {
                hi = middle
            }
        }
        self.boundary_m = lo;
        let total: f64 = pieces.iter().map(|p| p.2).sum();
        let warm: f64 = pieces.iter().filter(|p| p.0 > lo).map(|p| p.2).sum();
        self.warm_part = warm / total;
    }

    fn move_everything(&mut self, controls: &Controls, dt: f64) {
        let substeps = self.params.substeps;
        let h = dt / substeps as f64;
        let hands = matches!(self.phase, Phase::Filling | Phase::Standing);
        let mouth_from: Vec<DVec3> = self.pos[mouth_points()].to_vec();
        let mouth_to: Vec<DVec3> = (0..SEGMENTS).map(|k| self.hand_target(k)).collect();
        for (w, x) in self.wind.iter_mut().zip(&self.pos) {
            *w = wind_at(controls, x.z);
        }
        self.find_boundary();
        let open_area_m2 = self.open_area();
        // The fan can blow into an empty balloon, but the last of the air does not come out again.
        let way_out_m2 = if self.phase == Phase::Filling {
            open_area_m2 * self.not_collapsed()
        } else {
            open_area_m2
        };
        let (mut pressure_sum, mut pull_sum) = (0.0, 0.0);
        for substep in 0..substeps {
            self.add_up_forces(controls);
            self.prev.copy_from_slice(&self.pos);
            for i in 0..TOTAL_POINTS {
                self.vel[i] += h * self.inv_inertia[i] * self.force[i];
                self.pos[i] += h * self.vel[i];
            }
            if hands {
                let t = (substep + 1) as f64 / substeps as f64;
                for (k, i) in mouth_points().enumerate() {
                    self.pos[i] = mouth_from[k].lerp(mouth_to[k], t);
                }
            }
            pressure_sum += self.keep_volume(h, open_area_m2, way_out_m2);
            pull_sum += self.keep_lengths(h);
            self.keep_hoop_round();
            self.keep_above_grass();
            for i in 0..TOTAL_POINTS {
                self.vel[i] = (self.pos[i] - self.prev[i]) / h;
            }
        }
        self.damp_film(dt);
        // Averaged over about half a second.
        self.overpressure_pa += 0.03 * (pressure_sum / substeps as f64 - self.overpressure_pa);
        self.box_pull_n = pull_sum / substeps as f64;
    }

    /// Weight, lift and wind.
    fn add_up_forces(&mut self, controls: &Controls) {
        let p = &self.params;
        let outside = self.outside_density();
        // Pressure difference between inside and outside grows by this much per metre of height.
        let lift_gradient = (outside - self.inside_density()) * GRAVITY_M_S2;
        for (f, kg) in self.force.iter_mut().zip(&self.envelope.film_kg_per_point) {
            *f = DVec3::Z * (-GRAVITY_M_S2 * kg);
        }
        self.force[TETHER_START..BOX_START]
            .fill(DVec3::Z * (-GRAVITY_M_S2 * p.tether_mass_kg / TETHER_POINTS as f64));

        for f in &mut self.force[mouth_points()] {
            f.z -= GRAVITY_M_S2 * p.hoop_mass_kg() / SEGMENTS as f64;
        }

        // At the mouth, the pressure is the same on both sides. In cool air it stays the same all the
        // way up to the warm air.
        let cool = self.cool_m3 > 0.0;
        let level_m = if cool {
            self.boundary_m
        } else {
            self.mouth_centre().z
        };
        let mut ram = 0.0;
        let film_triangles = self.envelope.film.len();
        for (n, t) in self.envelope.closed_surface().enumerate() {
            let [a, b, c] = t.map(|i| i as usize);
            let outward = area_vector(&self.pos, t);
            let area = outward.length();
            if area < 1e-12 {
                continue;
            }
            let height = (self.pos[a].z + self.pos[b].z + self.pos[c].z) / 3.0;
            let above = height - level_m;
            let above = if cool { above.max(0.0) } else { above };
            let mut push = outward * (lift_gradient * above);
            let relative = [a, b, c]
                .iter()
                .map(|&i| self.wind[i] - self.vel[i])
                .sum::<DVec3>()
                / 3.0;
            let head_on = relative.dot(outward) / area;
            if head_on < 0.0 {
                let pressure = WINDWARD_PRESSURE_COEFFICIENT * 0.5 * outside * head_on * head_on;
                push -= outward * pressure;
                if n >= film_triangles {
                    // Air blowing into the mouth gives up its speed inside.
                    ram += pressure / self.envelope.lid.len() as f64;
                }
            }
            for i in [a, b, c] {
                self.force[i] += push / 3.0;
            }
        }

        // The fan works like a little more wind.
        if self.fan_runs(controls) && self.phase_time_s > PICK_UP_S {
            ram += p.fan_pressure_pa;
        }
        if self.phase == Phase::Filling {
            // Eases off when full, and then only makes up for what gets out.
            let enough = p.cold_fill_fraction * self.envelope.full_volume_m3;
            ram *= ((1.01 - self.gas_volume() / enough) / 0.02).clamp(0.0, 1.0);
        }
        self.ram_pa = ram;

        let centre = self.box_centre();
        let box_velocity = self.vel[BOX_START..].iter().sum::<DVec3>() / 8.0;
        let relative = wind_at(controls, centre.z) - box_velocity;
        let drag = 0.5
            * outside
            * BOX_DRAG_COEFFICIENT
            * p.box_size_m.powi(2)
            * relative.length()
            * relative;
        self.force[BOX_START..].fill((drag - DVec3::Z * GRAVITY_M_S2 * p.payload_mass_kg) / 8.0);
    }

    /// Makes the film enclose the volume the air needs, and lets air through the mouth. Returns the
    /// extra pressure inside at the height of the mouth, in pascals.
    fn keep_volume(&mut self, h: f64, way_in_m2: f64, way_out_m2: f64) -> f64 {
        self.gradient.fill(DVec3::ZERO);
        // Same sum as `volume`, sharing the area vectors with the gradient.
        let o = self.pos[0];
        let mut enclosed = 0.0;
        for t in self.envelope.film.iter().chain(&self.envelope.lid) {
            let share = area_vector(&self.pos, t) / 3.0;
            enclosed += (self.pos[t[0] as usize] - o).dot(share);
            t.iter().for_each(|&i| self.gradient[i as usize] += share);
        }
        let wanted = self.gas_volume() + self.cool_m3;
        let total: f64 = self
            .gradient
            .iter()
            .zip(&self.inv_inertia)
            .map(|(g, w)| w * g.length_squared())
            .sum();
        // The pressure p that makes these equal after this substep:
        //   film:  enclosed + total h^2 p
        //   air:   wanted - (wanted / P) p - out,   since air at pressure P has stiffness P / V
        //   mouth: out = flow sign(q) sqrt|q|,      q = p - ram
        let give = total * h * h + wanted / self.params.air_pressure_pa;
        let drive = wanted - enclosed - give * self.ram_pa;
        let open_area_m2 = if drive > 0.0 { way_out_m2 } else { way_in_m2 };
        let flow =
            MOUTH_FLOW_COEFFICIENT * open_area_m2 * h * (2.0 / self.outside_density()).sqrt();
        let root = if drive == 0.0 {
            0.0
        } else {
            2.0 * drive.abs() / (flow + (flow * flow + 4.0 * give * drive.abs()).sqrt())
        };
        let pressure = self.ram_pa + drive.signum() * root * root;
        self.pass_mouth(flow * drive.signum() * root);
        let push = pressure * h * h;
        for ((x, g), w) in self
            .pos
            .iter_mut()
            .zip(&self.gradient)
            .zip(&self.inv_inertia)
        {
            *x += *g * (w * push);
        }
        pressure
    }

    /// Puts the hoop's points back on a rigid ring, without changing their total momentum or spin.
    fn keep_hoop_round(&mut self) {
        let points = mouth_points();
        if self.inv_inertia[points.start] == 0.0 {
            return; // in someone's hands
        }
        let ring = &mut self.pos[points.clone()];
        let inertia = self.inv_inertia[points].iter().map(|w| 1.0 / w);
        let (mut total, mut centre) = (0.0, DVec3::ZERO);
        for (m, x) in inertia.clone().zip(&*ring) {
            total += m;
            centre += m * *x;
        }
        centre /= total;
        // Closest rotation to how the points lie now: the polar part of the 3 x 2 matrix [a b].
        let (mut a, mut b) = (DVec3::ZERO, DVec3::ZERO);
        for ((m, x), q) in inertia.zip(&*ring).zip(&self.hoop_shape) {
            a += m * q.x * (*x - centre);
            b += m * q.y * (*x - centre);
        }
        let (aa, ab, bb) = (a.dot(a), a.dot(b), b.dot(b));
        let det_root = (aa * bb - ab * ab).max(0.0).sqrt();
        let (p, r) = (aa + det_root, bb + det_root);
        let scale = (aa + bb + 2.0 * det_root).sqrt() / (p * r - ab * ab);
        let along_x = scale * (r * a - ab * b);
        let along_y = scale * (p * b - ab * a);
        assert!(
            (along_x.length() - 1.0).abs() < 1e-6 && along_x.dot(along_y).abs() < 1e-6,
            "the hoop has collapsed"
        );
        for (x, q) in ring.iter_mut().zip(&self.hoop_shape) {
            *x = centre + along_x * q.x + along_y * q.y;
        }
    }

    /// Returns the upward pull of the line on the box, in newtons.
    fn keep_lengths(&mut self, h: f64) -> f64 {
        let mut box_pull_n = 0.0;
        let hand = self.on_cord().then(|| self.cord_hand());
        let (pos, w) = (&mut self.pos, &self.inv_inertia);
        let per_h2 = 1.0 / (h * h);
        for e in &self.envelope.fold_pairs {
            // Pushes back only when folded to less than 70 % of the flat distance.
            pull(
                pos,
                w,
                e.a,
                e.b,
                0.7 * e.rest_m,
                Resists::Shortening,
                e.compliance * per_h2,
            );
        }
        for e in &self.envelope.edges {
            pull(
                pos,
                w,
                e.a,
                e.b,
                e.rest_m,
                Resists::Stretching,
                e.compliance * per_h2,
            );
        }
        for l in &self.links {
            let resists = if l.rod {
                Resists::Both
            } else {
                Resists::Stretching
            };
            let push = pull(pos, w, l.a as u32, l.b as u32, l.length_m, resists, 0.0);
            if !l.rod && l.b >= BOX_START {
                box_pull_n -= push.z * per_h2;
            }
        }
        if let Some(hand) = hand {
            let cord = self.pos[TETHER_START] - hand;
            self.pos[TETHER_START] = hand + cord.clamp_length_max(self.cord_m);
        }
        box_pull_n
    }

    fn keep_above_grass(&mut self) {
        for i in 0..TOTAL_POINTS {
            if self.inv_inertia[i] == 0.0 || self.pos[i].z >= 0.0 {
                continue;
            }
            let depth = -self.pos[i].z;
            self.pos[i].z = 0.0;
            // Coulomb friction: the sideways correction is at most friction times the push up.
            let mut slip = self.pos[i] - self.prev[i];
            slip.z = 0.0;
            let slipped = slip.length();
            if slipped > 0.0 {
                self.pos[i] -= slip * (self.params.grass_friction * depth / slipped).min(1.0);
            }
        }
    }

    /// Fades relative motion between neighbours. Equal and opposite, so momentum is unchanged.
    fn damp_film(&mut self, dt: f64) {
        let fade = FILM_DAMPING_PER_S * dt;
        for e in &self.envelope.edges {
            let (a, b) = (e.a as usize, e.b as usize);
            let (wa, wb) = (self.inv_inertia[a], self.inv_inertia[b]);
            if wa + wb > 0.0 {
                let change = (self.vel[b] - self.vel[a]) * (fade / (wa + wb));
                self.vel[a] += change * wa;
                self.vel[b] -= change * wb;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Resists {
    Stretching,
    Shortening,
    Both,
}

/// Moves two points along the line between them towards the wanted length. Returns how much each was
/// moved times its inertia: added for `a`, taken away for `b`.
#[inline(always)]
fn pull(
    pos: &mut [DVec3],
    inv_inertia: &[f64],
    a: u32,
    b: u32,
    wanted_m: f64,
    resists: Resists,
    softness: f64,
) -> DVec3 {
    let (a, b) = (a as usize, b as usize);
    let d = pos[b] - pos[a];
    let squared = d.length_squared();
    // Most film is slack or flat at any moment, so decide before taking a square root.
    let idle = match resists {
        Resists::Stretching => squared <= wanted_m * wanted_m,
        Resists::Shortening => squared >= wanted_m * wanted_m,
        Resists::Both => false,
    };
    let (wa, wb) = (inv_inertia[a], inv_inertia[b]);
    if idle || wa + wb == 0.0 || squared < 1e-18 {
        return DVec3::ZERO;
    }
    let length = squared.sqrt();
    let step = d * ((length - wanted_m) / (length * (wa + wb + softness)));
    pos[a] += step * wa;
    pos[b] -= step * wb;
    step
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FRAME_DT_S;

    /// Places in these tests are as seen from the mouth of the balloon.
    fn in_the_middle() -> Params {
        Params {
            at_upwind_end: false,
            ..Params::assumed_launch()
        }
    }

    fn calm() -> Controls {
        Controls {
            wind_speed_m_s: 0.0,
            wind_heading_rad: 0.0,
            sunlight_w_m2: 0.0,
            auto_release: false,
            steer: Steer::Unasked,
        }
    }

    fn run(world: &mut World, controls: &Controls, seconds: f64) {
        for _ in 0..(seconds / FRAME_DT_S) as usize {
            world.step(controls);
        }
    }

    /// Filled, standing and held, with the air inside `extra_k` warmer than outside. Fills much
    /// faster than usual, only to spend less time on it.
    fn ready(params: Params, controls: &Controls, extra_k: f64) -> World {
        let params = Params {
            fan_pressure_pa: 4.0 * params.fan_pressure_pa,
            filling_opening: 1.0,
            ..params
        };
        let mut world = World::new(params, controls);
        while world.phase != Phase::Heating {
            world.step(controls);
            if world.filled && world.phase == Phase::Filling {
                world.enter(Phase::Standing); // however cold it is
            }
            assert!(
                world.time_s < 300.0,
                "still {:?} after five minutes",
                world.phase
            );
        }
        while world.heat.gas_k < world.params.air_temperature_k + extra_k {
            run_at(&mut world, controls, extra_k, FRAME_DT_S);
        }
        world
    }

    /// Comfortably warm enough to fly, for any size of balloon.
    fn warm() -> f64 {
        1.5 * World::warmth_needed(&in_the_middle()).unwrap()
    }

    fn set_temperature(world: &mut World, extra_k: f64) {
        let k = world.params.air_temperature_k + extra_k;
        world.heat = Heat {
            film_k: k,
            gas_k: k,
        };
    }

    /// Runs with the inside temperature held fixed, to test motion on its own. Gets there at
    /// 2 K/s: a jump would expand 200 kg of air in an instant and burst the balloon.
    fn run_at(world: &mut World, controls: &Controls, extra_k: f64, seconds: f64) {
        for _ in 0..(seconds / FRAME_DT_S).round() as usize {
            let now = world.heat.gas_k - world.params.air_temperature_k;
            set_temperature(world, extra_k.min(now + 2.0 * FRAME_DT_S));
            world.step(controls);
        }
    }

    fn film_and_hoop_kg(world: &World) -> f64 {
        world.envelope.film_kg + world.params.hoop_mass_kg()
    }

    #[test]
    fn a_standing_balloon_is_walked_upwind_before_the_launch() {
        let controls = Controls {
            wind_speed_m_s: 1.0,
            ..calm()
        };
        let mut world = ready(in_the_middle(), &controls, 4.0);
        assert!(!world.fan_runs(&controls), "the fan runs on");
        run_at(&mut world, &controls, 4.0, 20.0);
        assert_eq!(world.walked_m, 0.0, "it cannot carry itself yet");
        run_at(&mut world, &controls, 14.0, 100.0);
        assert!((world.walked_m - 10.0).abs() < 0.1, "{} m", world.walked_m);
        assert!(!world.box_carried());
        let box_height_m = world.box_centre().z - 0.5 * world.params.box_size_m;
        assert!(box_height_m.abs() < 0.01, "box at {box_height_m} m");
        let hand = world.cord_hand();
        let past_edge_m = (hand - world.tarp_middle()).dot(world.upwind()) - 4.572;
        assert!(past_edge_m > 5.0, "only {past_edge_m} m past the tarp");
        assert!(world.on_cord());
    }

    #[test]
    fn the_film_does_not_drag_over_the_grass_while_walked_upwind() {
        std::thread::scope(|s| {
            for wind_speed_m_s in [1.0, 1.5] {
                s.spawn(move || {
                    let controls = Controls {
                        wind_speed_m_s,
                        ..calm()
                    };
                    let mut world = ready(in_the_middle(), &controls, 8.0);
                    let mut lowest_m = f64::INFINITY;
                    // Warms up slowly, as in the sun, so that it sets out as early as it ever does.
                    for i in 0..240 {
                        run_at(&mut world, &controls, 8.0 + f64::from(i) / 24.0, 0.5);
                        if world.walked_m > 0.0 {
                            lowest_m = lowest_m.min(world.lowest_film_m());
                        }
                    }
                    println!(
                        "wind {wind_speed_m_s}: walked {} m, film {lowest_m} m up",
                        world.walked_m
                    );
                    assert!(
                        world.walked_m > 1.0,
                        "hardly walked at {wind_speed_m_s} m/s"
                    );
                    assert!(lowest_m > 0.15, "{lowest_m} m at {wind_speed_m_s} m/s");
                });
            }
        });
    }

    #[test]
    fn a_balloon_too_cold_to_stand_empties_without_trouble() {
        // Let go of the hoop while cold, as when the sun goes in after the balloon stands.
        let controls = Controls {
            wind_speed_m_s: 2.5,
            ..calm()
        };
        let mut world = ready(in_the_middle(), &controls, 1.0);
        run_at(&mut world, &controls, 1.0, 120.0);
        let part = world.volume_m3 / world.envelope.full_volume_m3;
        assert!(part > 0.5 * EMPTY_FRACTION, "{part} full");
    }

    #[test]
    fn the_hoop_is_held_up_until_the_balloon_carries_itself() {
        let controls = Controls {
            wind_speed_m_s: 1.5,
            ..calm()
        };
        let params = Params {
            filling_opening: 1.0,
            ..in_the_middle()
        };
        let mut world = World::new(params, &controls);
        run(&mut world, &controls, 120.0);
        assert!(world.filled && world.phase == Phase::Filling);
        let part = world.volume_m3 / world.envelope.full_volume_m3;
        assert!(
            (part - world.params.cold_fill_fraction).abs() < 0.03,
            "{part} full"
        );
        run_at(&mut world, &controls, 12.0, 30.0);
        assert!(world.phase == Phase::Heating);
    }

    #[test]
    fn the_hoop_never_turns_over_when_let_go() {
        std::thread::scope(|s| {
            for wind_speed_m_s in [0.0, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 4.0] {
                s.spawn(move || {
                    let controls = Controls {
                        wind_speed_m_s,
                        ..calm()
                    };
                    let mut world = ready(in_the_middle(), &controls, 9.0);
                    run_at(&mut world, &controls, 9.0, 30.0);
                    assert!(!world.hoop_turned_over(), "at {wind_speed_m_s} m/s");
                    let part = world.warm_m3() / world.envelope.full_volume_m3;
                    assert!(part > 0.55, "only {part} full at {wind_speed_m_s} m/s");
                });
            }
        });
    }

    #[test]
    fn an_empty_balloon_in_the_hands_does_no_harm() {
        // Small ones empty within seconds when the wind turns round as the filling starts.
        let small = Params {
            diameter_m: 1.5,
            ..in_the_middle()
        };
        let no_fan = Params {
            fan_pressure_pa: 0.0,
            ..small.clone()
        };
        std::thread::scope(|s| {
            for (params, wind_speed_m_s) in
                [(&small, 2.1), (&small, 3.0), (&small, 8.0), (&no_fan, 0.0)]
            {
                s.spawn(move || {
                    let mut controls = Controls {
                        wind_speed_m_s,
                        ..calm()
                    };
                    let mut world = World::new(params.clone(), &controls);
                    controls.wind_heading_rad = std::f64::consts::PI;
                    run(&mut world, &controls, 30.0);
                    let part = world.volume_m3 / world.envelope.full_volume_m3;
                    assert!(part > 0.5 * EMPTY_FRACTION, "{part} full");
                });
            }
        });
    }

    #[test]
    fn a_change_of_wind_does_not_end_the_filling() {
        let mut controls = Controls {
            wind_speed_m_s: 5.0,
            ..calm()
        };
        let params = Params {
            filling_opening: 1.0,
            ..in_the_middle()
        };
        let mut world = World::new(params, &controls);
        while world.gas_volume() < 0.42 * world.envelope.full_volume_m3 {
            world.step(&controls);
        }
        controls.wind_heading_rad = std::f64::consts::PI;
        run(&mut world, &controls, 90.0);
        let part = world.gas_volume() / world.envelope.full_volume_m3;
        assert!(world.filled && part > 0.58, "{part} full");
    }

    #[test]
    fn the_line_to_the_box_stays_slack_until_the_launch() {
        std::thread::scope(|s| {
            for (diameter_m, wind_speed_m_s) in [(1.5, 1.0), (5.8, 0.0), (5.8, 3.0), (8.0, 0.0)] {
                s.spawn(move || {
                    let params = Params {
                        diameter_m,
                        ..in_the_middle()
                    };
                    let controls = Controls {
                        wind_speed_m_s,
                        ..calm()
                    };
                    let mut world = ready(params, &controls, 14.0);
                    let mut furthest_m: f64 = 0.0;
                    for _ in 0..80 {
                        run_at(&mut world, &controls, 14.0, 0.5);
                        let top = world.box_centre() + DVec3::Z * 0.5 * world.params.box_size_m;
                        furthest_m = furthest_m.max(world.pos[TETHER_START].distance(top));
                    }
                    let line_m = World::line_m(&world.params);
                    assert!(
                        furthest_m < line_m,
                        "{diameter_m} m at {wind_speed_m_s} m/s: {furthest_m} m with {line_m} m of line"
                    );
                });
            }
        });
    }

    #[test]
    fn the_line_to_the_box_is_long_enough_in_every_direction() {
        for tenths in 15..=80 {
            let params = Params {
                diameter_m: f64::from(tenths) / 10.0,
                ..in_the_middle()
            };
            let (behind_m, aside_m) = World::box_from_hand_m(&params);
            let up_m = CORD_HAND_HEIGHT_M - params.box_size_m;
            let furthest_m = DVec3::new(behind_m, aside_m, up_m).length() + params.launch_cord_m;
            let line_m = World::line_m(&params);
            assert!(
                furthest_m < line_m,
                "{furthest_m} m with {line_m} m of line"
            );
        }
    }

    /// How far the launch cord leans from straight up.
    fn lean(world: &World) -> f64 {
        let cord = world.pos[TETHER_START] - world.cord_hand();
        cord.truncate().length().atan2(cord.z)
    }

    #[test]
    fn walking_with_the_wind_brings_the_balloon_overhead() {
        std::thread::scope(|s| {
            for wind_speed_m_s in [0.0, 1.0, 2.0, 3.0] {
                s.spawn(move || {
                    let controls = Controls {
                        wind_speed_m_s,
                        wind_heading_rad: 2.0,
                        auto_release: true,
                        ..calm()
                    };
                    let params = Params {
                        trees: false,
                        light_poles: false,
                        ..in_the_middle()
                    };
                    let mut world = ready(params, &controls, 9.0);
                    let warm = 1.1 * World::warmth_needed(&world.params).unwrap();
                    while world.phase == Phase::Heating {
                        run_at(&mut world, &controls, warm, 0.1);
                        assert!(world.time_s < 500.0, "no launch at {wind_speed_m_s} m/s");
                    }
                    let (before, from) = (lean(&world), world.cord_hand());
                    let (mut least, mut hand) = (before, from);
                    while world.phase == Phase::Launching {
                        least = least.min(lean(&world));
                        hand = world.cord_hand();
                        run_at(&mut world, &controls, warm, FRAME_DT_S);
                    }
                    assert!(world.phase == Phase::Released);
                    assert!(least < 0.25, "leans {before}, then {least} at best");
                    if wind_speed_m_s >= 2.0 {
                        assert!(before > 0.8, "leans only {before} to begin with");
                    }
                    let along = (hand - from).dot(wind_at(&controls, 2.0).normalize_or_zero());
                    assert!(along >= 3.0 * wind_speed_m_s, "walked only {along} m");
                    // The balloon takes the box from the hand, without dropping it.
                    let mut lowest_m = f64::INFINITY;
                    for _ in 0..100 {
                        run_at(&mut world, &controls, warm, 0.1);
                        lowest_m = lowest_m.min(world.readout().box_height_m);
                    }
                    println!("wind {wind_speed_m_s}: walked {along:.1} m, leant {before:.2} then {least:.2}, box at least {lowest_m:.2} m up");
                    assert!(lowest_m > 0.05, "dropped the box at {wind_speed_m_s} m/s");
                });
            }
        });
    }

    /// Almost warm enough, in full sun, with the wind blowing this way.
    fn about_to_launch(
        wind_speed_m_s: f64,
        wind_heading_rad: f64,
        obstacles: bool,
    ) -> (World, Controls) {
        let controls = Controls {
            wind_speed_m_s,
            wind_heading_rad,
            sunlight_w_m2: 1000.0,
            auto_release: true,
            steer: Steer::Unasked,
        };
        let params = Params {
            trees: obstacles,
            light_poles: obstacles,
            power_line: obstacles,
            ..in_the_middle()
        };
        (ready(params, &controls, 15.5), controls)
    }

    #[test]
    fn the_forecast_agrees_with_the_launch() {
        std::thread::scope(|s| {
            for wind in [1.0, 2.0, 3.0] {
                s.spawn(move || {
                    let (mut world, controls) = about_to_launch(wind, 0.0, false);
                    let early = world.forecast(&controls).expect("warm enough");
                    while world.phase != Phase::Released {
                        world.step(&controls);
                        assert!(world.time_s < 500.0, "no launch at {wind} m/s");
                    }
                    let late = world.forecast(&controls).expect("on its way");
                    let from = world.box_centre().x;
                    for up_m in [9.0, 30.0] {
                        while world.box_centre().z < up_m {
                            world.step(&controls);
                        }
                        let east = world.box_centre().x;
                        // Before the launch it cannot tell how far the person will have to walk. At 2 m/s the
                        // balloon can bounce on the cord as it is let go, and then it takes longer to climb.
                        for (forecast, off_m) in [
                            (&early, 10.0 + 0.25 * east),
                            (&late, 5.0 + 0.2 * (east - from)),
                        ] {
                            let there = forecast.path.iter().find(|p| p.z >= up_m);
                            let wanted = there.expect("the forecast gets that high").x;
                            println!("wind {wind}, {up_m} m up: {wanted:.0} m, really {east:.0} m");
                            assert!((wanted - east).abs() < off_m, "{wanted} m, not {east} m");
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn a_balloon_that_drifts_into_the_trees_is_caught_as_forecast() {
        let (mut world, controls) = about_to_launch(3.0, 0.5 * std::f64::consts::PI, true);
        // Let go too early, before the person stops for the trees.
        while !(world.phase == Phase::Launching && world.phase_time_s > 2.0) {
            world.step(&controls);
            assert!(world.time_s < 500.0, "no launch");
        }
        world.release();
        let expected = world.forecast(&controls).unwrap().hit.expect("too close");
        while world.phase != Phase::Finished {
            world.step(&controls);
        }
        let hit = world.hit().expect("caught");
        assert_eq!((hit.kind, expected.kind), (Kind::Tree, Kind::Tree));
        assert!(
            hit.place.distance(expected.place) < 8.0,
            "{hit:?}, {expected:?}"
        );
        assert!(world.forecast(&controls).is_none());
        let before = world.box_centre();
        world.step(&controls);
        assert_eq!(world.box_centre(), before, "nothing moves any more");
    }

    /// Moves the person there with everything they hold, so that the cord does not shake the warm air out.
    fn move_to(world: &mut World, place: DVec2) {
        let hand = world.cord_hand();
        let shift = place.extend(hand.z) - hand;
        world.pos.iter_mut().for_each(|p| *p += shift);
        world.place = Some(place.extend(0.0));
    }

    #[test]
    fn without_wind_the_held_balloon_does_not_swing_on_into_the_trees() {
        let (mut world, mut controls) = about_to_launch(0.0, 0.0, true);
        move_to(&mut world, DVec2::new(-42.0, 0.0));
        controls.auto_release = false;
        controls.steer = Steer::Way(-DVec2::X);
        while world.stopped_for(&controls).is_none() {
            world.step(&controls);
            assert!(world.on_cord() && world.time_s < 500.0, "never stopped");
        }
        run(&mut world, &controls, 30.0);
        assert!(world.hit().is_none(), "{:?}", world.hit());
    }

    #[test]
    fn the_person_stops_before_the_balloon_they_hold_hits_something() {
        let (mut world, mut controls) = about_to_launch(2.0, 0.5 * std::f64::consts::PI, true);
        // Too near to the trees in the north.
        let near = DVec2::new(5.0, 20.0);
        controls.steer = Steer::To(near);
        move_to(&mut world, near);
        let expected = world.forecast(&controls).expect("warm enough");
        assert_eq!(expected.stops, Some(Kind::Tree));
        while world.stopped_for(&controls).is_none() {
            world.step(&controls);
            assert!(world.on_cord() && world.time_s < 500.0, "never stopped");
        }
        run(&mut world, &controls, 20.0);
        // They hold on to it, and wait for what to do.
        assert!(world.phase == Phase::Heating && world.hit().is_none());
        assert_eq!(world.stopped_for(&controls), Some(Kind::Tree));
        assert!(!world.can_launch(&controls));
        let hand = world.cord_hand();
        run(&mut world, &controls, 3.0);
        assert_eq!(hand, world.cord_hand());
        // Less wind is a reason to try again, and so is another place.
        let mut calmer = world.clone();
        controls.wind_speed_m_s = 1.0;
        calmer.step(&controls);
        assert!(calmer.stopped_for(&controls).is_none());
        controls.wind_speed_m_s = 2.0;
        controls.steer = Steer::To(DVec2::new(5.0, -10.0));
        world.step(&controls);
        assert!(world.stopped_for(&controls).is_none());
    }

    #[test]
    fn after_calling_off_a_run_the_person_stops_in_time() {
        let (mut world, mut controls) = about_to_launch(3.0, 0.5 * std::f64::consts::PI, true);
        world.launch(&controls);
        assert!(world.phase == Phase::Launching);
        while world.launch.velocity.length() < 2.0 {
            world.step(&controls);
            assert!(world.phase == Phase::Launching && world.time_s < 500.0);
        }
        // Towards the trees in the north, as fast as they can.
        controls.steer = Steer::Way(DVec2::Y);
        while world.stopped_for(&controls).is_none() {
            world.step(&controls);
            assert!(world.on_cord() && world.time_s < 500.0, "never stopped");
        }
        // Asked to turn back while still slowing down, by a click or with the other arrow key.
        for back in [Steer::To(DVec2::new(0.0, -20.0)), Steer::Way(DVec2::NEG_Y)] {
            let (mut world, mut controls) = (world.clone(), controls);
            run(&mut world, &controls, 1.0);
            controls.steer = back;
            run(&mut world, &controls, 4.0);
            assert!(world.stopped_for(&controls).is_none(), "ignores {back:?}");
        }
        // With less wind they try again from there, not from the place before.
        let mut calmer = controls;
        calmer.wind_speed_m_s = 1.0;
        assert!(world.stopped_for(&calmer).is_none() && world.can_launch(&calmer));
        assert!(world.steer(&calmer) == Steer::Way(DVec2::ZERO));
        let (from, speed) = (world.cord_hand(), world.velocity.length());
        run(&mut world, &controls, 15.0);
        let went_m = from.distance(world.cord_hand());
        let expected_m = speed * speed / (2.0 * JOG_OFF_M_S2);
        assert!(went_m < expected_m + 0.1, "{went_m} m, not {expected_m} m");
        assert!(world.hit().is_none(), "{:?}", world.hit());
    }

    #[test]
    fn from_the_edge_the_balloon_is_not_let_out_into_the_trees() {
        let (mut world, mut controls) = about_to_launch(1.0, -0.5 * std::f64::consts::PI, true);
        controls.auto_release = false;
        move_to(&mut world, DVec2::new(0.0, 34.5));
        controls.steer = Steer::Way(DVec2::ZERO);
        controls.wind_heading_rad = 0.5 * std::f64::consts::PI;
        world.launch(&controls);
        assert!(world.phase == Phase::Launching);
        let expected = world.forecast(&controls).unwrap();
        assert_eq!((expected.stops, expected.hit), (Some(Kind::Tree), None));
        run(&mut world, &controls, 3.0);
        assert_eq!(world.stopped_for(&controls), Some(Kind::Tree));
    }

    #[test]
    fn a_balloon_held_downwind_is_not_dragged_into_a_light_pole() {
        let east = |wind_heading_rad| Controls {
            wind_heading_rad,
            auto_release: false,
            ..asked(2.0, Steer::To(DVec2::new(45.0, 34.0)))
        };
        // From the east, so that the pole is between the two, but behind the person.
        let controls = east(std::f64::consts::PI);
        let mut world = ready(Params::assumed_launch(), &controls, 20.0);
        move_to(&mut world, DVec2::new(30.0, 34.0));
        let pole = world.balloon_centre().with_y(36.5).with_x(28.0);
        let held = |world: &World, controls: &Controls| Held {
            spot: world.place.unwrap(),
            velocity: DVec3::X * 0.5,
            next: DVec3::ZERO,
            balloon: world.balloon_centre(),
            wind: wind_at(controls, 5.0),
            cord_m: world.cord_m,
        };
        assert!(world.balloon_centre().x < pole.x);
        let found = heads_for(&world.params, &world.obstacles, &held(&world, &controls));
        assert_eq!(found, Some(Kind::LightPole));
        // From the north, the balloon is nowhere near it.
        let controls = east(-0.5 * std::f64::consts::PI);
        let mut world = ready(Params::assumed_launch(), &controls, 20.0);
        move_to(&mut world, DVec2::new(26.0, 33.5));
        let found = heads_for(&world.params, &world.obstacles, &held(&world, &controls));
        assert_eq!(found, None);
    }

    #[test]
    fn going_round_the_tarp_keeps_to_the_field() {
        let mut controls = Controls {
            auto_release: false,
            wind_heading_rad: -0.25 * std::f64::consts::PI,
            ..asked(1.6, Steer::Unasked)
        };
        let open = Params {
            trees: false,
            light_poles: false,
            ..Params::assumed_launch()
        };
        let mut world = ready(open, &controls, 15.5);
        // As if already walked as far as there is room.
        world.cord_m = world.params.launch_cord_m;
        world.walked_m = world.room_for_launch_m(&controls, world.upwind);
        assert!(world.walked_m > 14.0);
        controls.wind_heading_rad = -0.5 * std::f64::consts::PI;
        let most = DVec2::new(50.0, 34.0) + 0.01;
        for _ in 0..1500 {
            let before = world.cord_hand();
            world.step(&controls);
            let hand = world.cord_hand();
            assert!(hand.distance(before) < 2.5 * FRAME_DT_S, "jumps");
            assert!(hand.truncate().abs().cmple(most).all(), "{hand}");
        }
        assert!(world.upwind.y > 0.99, "{}", world.upwind);
        // Seen from the tarp, there is as much room as the new wind allows, not the old one.
        controls.wind_heading_rad = 0.5 * std::f64::consts::PI;
        let start = world.forecast(&controls).expect("warm enough").path[0];
        assert!(start.y.abs() < 34.5, "{start}");
    }

    #[test]
    fn a_light_box_is_walked_as_soon_as_it_could_be_launched() {
        let controls = Controls {
            auto_release: false,
            ..asked(0.0, Steer::To(DVec2::new(10.0, 0.0)))
        };
        let params = Params {
            payload_mass_kg: 0.2,
            ..in_the_middle()
        };
        let mut world = ready(params, &controls, 10.3);
        run_at(&mut world, &controls, 10.3, 40.0);
        let (lift_kg, own_kg) = (world.lift_kg(), film_and_hoop_kg(&world));
        assert!(lift_kg > world.weight_kg() && lift_kg < 1.4 * own_kg);
        assert!(world.box_carried(), "waits in vain");
    }

    #[test]
    fn the_person_stays_on_the_field() {
        let (mut world, controls) = about_to_launch(5.0, 0.0, false);
        let mut furthest = DVec3::ZERO;
        while world.on_cord() {
            world.step(&controls);
            furthest = furthest.max(world.cord_hand().abs());
            assert!(world.time_s < 500.0, "never let go");
        }
        assert!(furthest.x <= field::WALK_HALF_M[0], "{furthest}");
    }

    fn asked(wind_speed_m_s: f64, steer: Steer) -> Controls {
        Controls {
            wind_speed_m_s,
            sunlight_w_m2: 1000.0,
            auto_release: true,
            steer,
            ..calm()
        }
    }

    #[test]
    fn the_person_goes_where_they_are_asked_to_and_then_launches() {
        std::thread::scope(|s| {
            for (wind, to) in [
                (0.0, DVec2::new(5.0, 8.0)),
                (1.0, DVec2::new(-15.0, 5.0)),
                (1.0, DVec2::new(20.0, -3.0)),
                (2.0, DVec2::new(-9.0, -4.0)),
            ] {
                s.spawn(move || {
                    let controls = asked(wind, Steer::To(to));
                    let mut world = ready(in_the_middle(), &controls, 14.0);
                    let early = world.forecast(&controls).expect("warm enough");
                    let mut lowest_m = f64::INFINITY;
                    while world.phase == Phase::Heating {
                        world.step(&controls);
                        if world.box_carried() {
                            lowest_m = lowest_m.min(world.lowest_film_m());
                        }
                        assert!(world.time_s < 800.0, "never there in {wind} m/s");
                    }
                    println!(
                        "wind {wind} to {to}: {:.0} s, film {lowest_m:.2} m up",
                        world.time_s
                    );
                    let hand = world.cord_hand().truncate();
                    assert!(hand.distance(to) < 0.1, "launches from {hand}, not {to}");
                    assert!(lowest_m > 0.3, "film {lowest_m} m up in {wind} m/s");
                    let from = early.path[0].truncate();
                    assert!(from.distance(to) < 1.0, "forecast from {from}, not {to}");
                });
            }
        });
    }

    #[test]
    fn the_person_stops_when_asked_to() {
        let mut world = ready(in_the_middle(), &asked(1.0, Steer::Unasked), 12.0);
        let north = asked(1.0, Steer::Way(DVec2::Y));
        run_at(&mut world, &north, 12.0, 40.0);
        let stop = asked(1.0, Steer::Way(DVec2::ZERO));
        run_at(&mut world, &stop, 12.0, 15.0);
        let hand = world.cord_hand();
        assert!(hand.y > 3.0, "only got to {hand}");
        run_at(&mut world, &stop, 12.0, 5.0);
        assert_eq!(hand, world.cord_hand());
        assert!(!world.box_carried());
    }

    #[test]
    fn in_strong_wind_the_balloon_is_not_dragged_over_the_grass() {
        std::thread::scope(|s| {
            for to in [DVec2::new(-30.0, 0.0), DVec2::new(20.0, 5.0)] {
                s.spawn(move || {
                    let controls = asked(4.0, Steer::To(to));
                    let mut world = ready(in_the_middle(), &controls, 15.5);
                    let from = world.cord_hand();
                    run(&mut world, &controls, 40.0);
                    assert_eq!(from, world.cord_hand());
                    assert!(world.too_low_to_walk() && world.phase == Phase::Heating);
                    // The launch is still possible, from there.
                    let forecast = world.forecast(&controls).expect("warm enough");
                    assert!(forecast.path[0].distance(from) < 2.0);
                    world.launch(&controls);
                    assert!(world.phase == Phase::Launching);
                });
            }
        });
    }

    /// Held in this wind, with just enough lift to carry everything.
    fn barely_lifts(controls: &Controls) -> World {
        let mut extra_k = 13.0;
        let mut world = ready(in_the_middle(), controls, extra_k);
        while world.lift_kg() < world.weight_kg() + 0.05 {
            extra_k += 0.1;
            run_at(&mut world, controls, extra_k, 0.5);
        }
        world
    }

    #[test]
    fn a_place_asked_for_just_before_the_launch_does_not_steer_the_run() {
        let mut controls = Controls {
            auto_release: false,
            ..asked(1.5, Steer::Unasked)
        };
        let mut world = barely_lifts(&controls);
        let from = world.cord_hand().x;
        // Both in the same step, as when they are clicked while the launch is paused.
        controls.steer = Steer::To(DVec2::new(-30.0, 0.0));
        world.launch(&controls);
        while world.phase != Phase::Released {
            world.step(&controls);
            assert!(world.time_s < 500.0, "never let go");
        }
        assert!(world.launch.spot.x > from, "ran against the wind");
    }

    #[test]
    fn the_forecast_follows_a_launch_with_little_lift() {
        let mut world = barely_lifts(&calm());
        assert!(
            world.forecast(&calm()).is_none(),
            "will not launch by itself"
        );
        world.launch(&calm());
        assert!(world.forecast(&calm()).is_some(), "but it does now");
    }

    #[test]
    fn a_balloon_without_enough_lift_is_not_expected_to_get_away() {
        let mut world = ready(in_the_middle(), &calm(), 9.0);
        world.launch(&calm());
        assert!(world.phase == Phase::Released);
        let forecast = world.forecast(&calm()).expect("let go");
        assert!(forecast.hit.is_none() && !forecast.gets_away);
    }

    #[test]
    fn what_stands_behind_the_person_is_not_a_close_call() {
        let (world, mut controls) = about_to_launch(1.5, 0.0, true);
        controls.steer = Steer::To(DVec2::new(-46.0, 0.0));
        let forecast = world.forecast(&controls).expect("warm enough");
        assert!(
            forecast.gets_away && !forecast.is_close(),
            "{:?}",
            forecast.nearest
        );
    }

    #[test]
    fn at_the_launch_the_person_runs_with_the_wind_or_where_they_are_asked_to() {
        let end = |later: Option<Steer>| {
            let here = Steer::To(DVec2::new(-1.0, 0.0));
            let mut controls = asked(1.5, here);
            let mut world = ready(in_the_middle(), &controls, 14.0);
            while world.phase != Phase::Released {
                if world.phase == Phase::Launching && world.box_carried() {
                    controls.steer = later.unwrap_or(here);
                }
                world.step(&controls);
                assert!(world.time_s < 500.0, "never let go");
            }
            world.launch.spot
        };
        // The place they were asked to launch from no longer holds them back.
        let with_wind = end(None);
        assert!(with_wind.x > 3.0 && with_wind.y.abs() < 1.0, "{with_wind}");
        let aside = end(Some(Steer::Way(DVec2::new(1.0, 1.0))));
        assert!(aside.y > 2.0, "{aside}");
    }

    #[test]
    fn without_enough_lift_the_box_is_let_go_at_once() {
        let mut world = ready(in_the_middle(), &calm(), 9.0);
        world.launch(&calm());
        assert!(world.phase == Phase::Released);
        let mut world = ready(in_the_middle(), &calm(), warm());
        run_at(&mut world, &calm(), warm(), 5.0);
        world.launch(&calm());
        assert!(world.phase == Phase::Launching, "{:?}", world.phase);
        world.launch(&calm());
        assert!(world.phase == Phase::Released);
    }

    #[test]
    fn letting_go_early_lets_go_of_the_box_too() {
        let controls = Controls {
            wind_speed_m_s: 1.0,
            ..calm()
        };
        let mut world = ready(in_the_middle(), &controls, 12.0);
        while !world.box_carried() {
            assert!(world.time_s < 300.0, "never picked up the box");
            run_at(&mut world, &controls, 12.0, 0.1);
        }
        world.release();
        assert!(world.phase == Phase::Released && !world.box_carried());
    }

    #[test]
    fn wind_above_2_m_s_needs_no_fan() {
        for (wind_speed_m_s, fan) in [(0.0, true), (2.0, true), (2.1, false), (6.0, false)] {
            let controls = Controls {
                wind_speed_m_s,
                ..calm()
            };
            let world = World::new(in_the_middle(), &controls);
            assert_eq!(world.fan_runs(&controls), fan, "{wind_speed_m_s} m/s");
        }
    }

    #[test]
    fn pressure_on_the_film_adds_up_to_archimedes() {
        let mut world = ready(in_the_middle(), &calm(), 20.0);
        world.vel.fill(DVec3::ZERO);
        world.volume_m3 = volume(&world.pos, world.envelope.closed_surface());
        world.find_boundary();
        world.add_up_forces(&calm());
        let total: DVec3 = world.force[..POINTS].iter().sum();
        let expected = (world.lift_kg() - film_and_hoop_kg(&world)) * GRAVITY_M_S2;
        assert!(
            (total.z - expected).abs() < 1e-9,
            "{total} against {expected}"
        );
        assert!(
            // The edge of the warm air cuts through triangles, so this is not exact.
            total.truncate().length() < 1e-3 * total.z,
            "sideways push without wind: {total}"
        );
    }

    #[test]
    fn the_envelope_weighs_what_the_builder_measured() {
        let p = Params::assumed_launch();
        let envelope_kg = Envelope::new(&p).film_kg + p.hoop_mass_kg();
        assert!((1.8..=2.0).contains(&envelope_kg), "{envelope_kg} kg");
    }

    #[test]
    fn filling_stops_at_the_chosen_amount() {
        // Strong enough not to stall first: without sun, the film is too heavy for the usual fan.
        let params = Params {
            fan_pressure_pa: 4.0,
            ..in_the_middle()
        };
        let mut world = World::new(params, &calm());
        while !world.filled {
            world.step(&calm());
            assert!(world.time_s < 400.0, "still filling after 400 s");
        }
        let fraction = world.volume_m3 / world.envelope.full_volume_m3;
        let wanted = world.params.cold_fill_fraction;
        assert!((fraction - wanted).abs() < 0.02, "filled to {fraction}");
    }

    #[test]
    fn fills_well_in_any_wind_worth_launching_in() {
        std::thread::scope(|s| {
            // Without sun, the film is too heavy for a light wind to fill the balloon without the fan.
            for (wind_speed_m_s, sunlight_w_m2) in [
                (0.5, 0.0),
                (1.0, 0.0),
                (2.0, 0.0),
                (2.1, 1000.0),
                (4.0, 0.0),
            ] {
                s.spawn(move || {
                    let controls = Controls {
                        wind_speed_m_s,
                        sunlight_w_m2,
                        ..calm()
                    };
                    let mut params = in_the_middle();
                    if sunlight_w_m2 == 0.0 {
                        params.filling_opening = 1.0; // fills fast, to save time
                    }
                    let mut world = World::new(params, &controls);
                    while !world.filled {
                        world.step(&controls);
                        assert!(
                            world.time_s < 400.0,
                            "still filling at {wind_speed_m_s} m/s"
                        );
                    }
                    let fraction = world.volume_m3 / world.envelope.full_volume_m3;
                    let wanted = world.params.cold_fill_fraction;
                    assert!(
                        fraction > wanted - 0.02,
                        "only {fraction} full at {wind_speed_m_s} m/s"
                    );
                });
            }
        });
    }

    #[test]
    fn warm_air_stays_in_the_open_balloon_at_no_extra_pressure() {
        let mut world = ready(in_the_middle(), &calm(), 12.0);
        // Until it has drawn in the cool air below, and stopped swaying.
        run_at(&mut world, &calm(), 12.0, 180.0);
        let inside_kg = |w: &World| w.gas_kg + w.cool_m3 * w.outside_density();
        let before = (inside_kg(&world), world.air_in_kg, world.air_out_kg);
        run_at(&mut world, &calm(), 12.0, 10.0);
        let (came, went) = (world.air_in_kg - before.1, world.air_out_kg - before.2);
        assert!(
            (inside_kg(&world) - before.0 - came + went).abs() < 1e-9,
            "air appeared or vanished"
        );
        // Small jitter in the pressure must not pump outside air through the balloon.
        assert!(
            came.max(went) < 0.005 * world.gas_kg,
            "{came} kg came in and {went} kg went out while it hung still"
        );
        assert!(
            world.overpressure_pa.abs() < 0.05,
            "{} Pa at the mouth",
            world.overpressure_pa
        );
        assert!((world.warm_m3() / world.gas_volume() - 1.0).abs() < 2e-3);
    }

    #[test]
    fn a_heated_balloon_pushes_air_out() {
        // So full that there is no cool air left to push out first.
        let params = Params {
            cold_fill_fraction: 0.95,
            fan_pressure_pa: 4.0,
            ..in_the_middle()
        };
        let mut world = ready(params, &calm(), 9.0);
        run_at(&mut world, &calm(), 9.0, 30.0);
        let (volume_m3, gas_kg) = (world.warm_m3(), world.gas_kg);
        run_at(&mut world, &calm(), 19.0, 20.0);
        // At a steady volume, the air left weighs less in proportion to absolute temperature.
        let k = world.params.air_temperature_k;
        let expected = gas_kg * (world.warm_m3() / volume_m3) * (k + 9.0) / (k + 19.0);
        assert!(world.gas_kg < 0.99 * gas_kg);
        assert!(
            (world.gas_kg / expected - 1.0).abs() < 2e-3,
            "{} kg left, expected {expected}",
            world.gas_kg
        );
    }

    #[test]
    fn air_passes_the_mouth_as_through_any_opening() {
        let mut world = ready(in_the_middle(), &calm(), 5.0);
        let (h, area) = (FRAME_DT_S / 20.0, 0.5);
        for squeeze in [0.999, 1.001] {
            world.gas_kg *= squeeze;
            for ram_pa in [0.0, 3.0] {
                world.ram_pa = ram_pa;
                let before = world.gas_volume() + world.cool_m3;
                let pressure = world.keep_volume(h, area, area) - ram_pa;
                let speed = (2.0 * pressure.abs() / world.outside_density()).sqrt();
                let expected = MOUTH_FLOW_COEFFICIENT * area * speed * pressure.signum() * h;
                let out = before - world.gas_volume() - world.cool_m3;
                assert!(
                    (out / expected - 1.0).abs() < 1e-3,
                    "{out} m3 went out at {pressure} Pa, expected {expected}"
                );
            }
        }
    }

    #[test]
    fn rounding_the_hoop_keeps_its_momentum_and_spin() {
        let mut world = ready(in_the_middle(), &calm(), 5.0);
        let momentum =
            |x: &[DVec3], w: &[f64]| x.iter().zip(w).map(|(x, w)| *x / *w).sum::<DVec3>();
        for (k, x) in world.pos[mouth_points()].iter_mut().enumerate() {
            let k = k as f64;
            *x += 0.02 * DVec3::new((3.0 * k).sin(), (5.0 * k).cos(), (7.0 * k).sin());
        }
        let bent = world.pos[mouth_points()].to_vec();
        let w = world.inv_inertia[mouth_points()].to_vec();
        world.keep_hoop_round();
        let round = &world.pos[mouth_points()];
        let (before, after) = (momentum(&bent, &w), momentum(round, &w));
        assert!((before / after - DVec3::ONE).abs().max_element() < 1e-12);
        let centre = after / w.iter().map(|w| 1.0 / w).sum::<f64>();
        // The correction has no net turning effect about the centre.
        let turn: DVec3 = round
            .iter()
            .zip(&bent)
            .zip(&w)
            .map(|((x, b), w)| (*x - centre).cross(*x - *b) / *w)
            .sum();
        assert!(turn.length() < 1e-9, "turned by {turn}");
        let radius = world.params.hoop_radius_m();
        for x in round {
            assert!((x.distance(centre) / radius - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn stays_down_without_sun() {
        let controls = Controls {
            auto_release: true,
            ..calm()
        };
        let mut world = ready(in_the_middle(), &controls, 0.0);
        run(&mut world, &controls, 20.0);
        assert_eq!(world.phase, Phase::Heating);
        assert!(world.lift_kg() < 0.01, "lift {} kg", world.lift_kg());
        assert!(world.readout().box_height_m < 1e-6);
    }

    #[test]
    fn lets_go_by_itself_and_climbs_at_the_speed_drag_allows() {
        let controls = Controls {
            auto_release: true,
            ..calm()
        };
        let mut world = ready(in_the_middle(), &controls, warm());
        run_at(&mut world, &controls, warm(), 45.0);
        assert_eq!(world.phase, Phase::Released);
        let r = world.readout();
        assert!(r.box_height_m > 5.0, "only {} m up", r.box_height_m);
        let area = shadow_area(world.film_points(), &world.envelope.film, DVec3::Z);
        let box_area = world.params.box_size_m.powi(2);
        let drag_area = 0.5 * area + BOX_DRAG_COEFFICIENT * box_area;
        let spare_n = (r.lift_kg - r.weight_kg) * GRAVITY_M_S2;
        let expected = (2.0 * spare_n / (world.outside_density() * drag_area)).sqrt();
        assert!(
            (r.climb_m_s / expected - 1.0).abs() < 0.1,
            "climbs at {} m/s, expected {expected}",
            r.climb_m_s
        );
    }

    #[test]
    fn drifts_with_the_wind_once_released() {
        let controls = Controls {
            wind_speed_m_s: 2.0,
            wind_heading_rad: 2.0,
            ..calm()
        };
        let mut world = ready(in_the_middle(), &controls, 25.0);
        run_at(&mut world, &controls, 25.0, 8.0);
        world.release();
        run_at(&mut world, &controls, 25.0, 30.0);
        let velocity = world.vel[..POINTS].iter().sum::<DVec3>() / POINTS as f64;
        let wind = wind_at(&controls, world.balloon_centre().z);
        assert!(
            (velocity - wind).truncate().length() < 0.15 * wind.length(),
            "{velocity} in wind {wind}"
        );
    }

    #[test]
    fn film_does_not_stretch_or_go_underground() {
        let controls = Controls {
            wind_speed_m_s: 4.0,
            ..calm()
        };
        let mut world = ready(in_the_middle(), &controls, 15.0);
        run_at(&mut world, &controls, 15.0, 10.0);
        let stretched = |i: usize| {
            let e = &world.envelope.edges[i];
            world.pos[e.a as usize].distance(world.pos[e.b as usize]) / e.rest_m
        };
        let worst = (0..world.envelope.edges.len())
            .map(stretched)
            .fold(0.0, f64::max);
        assert!(worst < 1.08, "film stretched {worst} times");
        let centre = world.mouth_centre();
        for x in &world.pos[mouth_points()] {
            let off = x.distance(centre) / world.params.hoop_radius_m() - 1.0;
            assert!(off.abs() < 0.02, "hoop bent by {off} of its radius");
        }
        assert!(world.pos.iter().all(|x| x.z >= -1e-9));
    }

    #[test]
    fn forecasts_agree_with_the_launch() {
        let params = in_the_middle();
        let needed = World::warmth_needed(&params).unwrap();
        let mut world = ready(params, &calm(), needed);
        // Long enough to draw in the last of its air.
        run_at(&mut world, &calm(), needed, 30.0);
        let ratio = world.lift_kg() / (world.weight_kg() + world.params.release_spare_kg);
        assert!(
            (ratio - 1.0).abs() < 0.02,
            "at {needed} K the lift is {ratio} of what is needed"
        );
        let needed_now = world.warmth_needed_now().unwrap();
        run_at(&mut world, &calm(), needed_now, 20.0);
        let ratio = world.lift_kg() / (world.weight_kg() + world.params.release_spare_kg);
        assert!(
            (ratio - 1.0).abs() < 0.02,
            "at {needed_now} K the lift is {ratio} of what is needed"
        );
        assert!(
            (needed_now / needed - 1.0).abs() < 0.05,
            "{needed} K forecast before the launch, {needed_now} K during it"
        );

        let sunny = Controls {
            sunlight_w_m2: 900.0,
            ..calm()
        };
        let coming = world.warmth_coming(&sunny);
        set_temperature(&mut world, coming);
        let f = world.heat.flows(
            &world.params,
            world.envelope.film_area_m2,
            world.surroundings(&sunny),
        );
        let out = f.film_to_outside_air + f.film_to_sky_and_ground;
        assert!((f.light_to_film() / out - 1.0).abs() < 1e-6, "{f:?}");
    }

    #[test]
    fn same_inputs_give_the_same_launch() {
        let controls = Controls {
            wind_speed_m_s: 1.5,
            sunlight_w_m2: 900.0,
            ..calm()
        };
        let launch = || {
            let mut world = World::new(in_the_middle(), &controls);
            run(&mut world, &controls, 15.0);
            world.pos
        };
        assert_eq!(launch(), launch());
    }

    #[test]
    fn more_substeps_do_not_change_the_climb() {
        let climb = |substeps| {
            let params = Params {
                substeps,
                ..in_the_middle()
            };
            let mut world = ready(params, &calm(), warm());
            // Until it hangs still. Otherwise this measures how it happens to be swinging.
            run_at(&mut world, &calm(), warm(), 30.0);
            world.release();
            run_at(&mut world, &calm(), warm(), 15.0);
            let low = world.readout().box_height_m;
            run_at(&mut world, &calm(), warm(), 15.0);
            let high = world.readout().box_height_m;
            (low, (high - low) / 15.0)
        };
        let (usual, fine) = std::thread::scope(|s| {
            let [a, b] = [in_the_middle().substeps, 40].map(|n| s.spawn(move || climb(n)));
            (a.join().unwrap(), b.join().unwrap())
        });
        println!("height and climb speed: usual {usual:?}, fine {fine:?}");
        assert!(
            (usual.0 / fine.0 - 1.0).abs() < 0.10,
            "height {usual:?} {fine:?}"
        );
        assert!(
            (usual.1 / fine.1 - 1.0).abs() < 0.05,
            "climb speed {usual:?} {fine:?}"
        );
    }
}
