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

use crate::envelope::{
    Envelope, POINTS, RINGS, SEGMENTS, area_vector, mouth_points, point, volume,
};
use crate::params::{Controls, Params};
use crate::shade::shadow_area;
use crate::thermal::{Flows, GRAVITY_M_S2, Heat, Surroundings, air_density};
use glam::{DVec2, DVec3};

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
/// Air gets through between the blades even when the hoop lies on the grass.
const GRASS_GAP_M: f64 = 0.01;
/// Points on the hoop where the three cords to the tether are tied.
pub const CORD_SEGMENTS: [usize; 3] = [0, 13, 27];
/// Volume of a warm open balloon that is about to lift its load, as a fraction of a full sphere.
/// Measured in this model, see `forecasts_agree_with_the_launch`.
const NATURAL_FILL: f64 = 0.955;
/// Height at which the launch is over. The model has no weather or altitude effects.
pub const FINISH_HEIGHT_M: f64 = 80.0;
/// How long there must be enough lift before the box is let go.
const RELEASE_DELAY_S: f64 = 2.0;
const HANDS_HEIGHT_M: f64 = 0.95;
/// Height of the hoop's middle once it has been set down.
const SET_DOWN_HEIGHT_M: f64 = 0.03;
/// Time for the hands to pick the hoop up off the grass.
const PICK_UP_S: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Scooping air in through the open mouth.
    Filling,
    /// Setting the hoop down on the grass, so the balloon stands over it.
    Standing,
    /// Warming in the sun with the box held down.
    Heating,
    /// Box let go.
    Released,
    /// Past the finish height. Nothing moves any more.
    Finished,
}

/// What a person watching with instruments would write down.
#[derive(Clone, Copy, Debug)]
pub struct Readout {
    pub phase: Phase,
    pub time_s: f64,
    pub air_inside_k: f64,
    pub film_k: f64,
    pub volume_m3: f64,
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
    /// All the air that has come in and gone out through the mouth since the hoop was set down.
    pub air_in_kg: f64,
    pub air_out_kg: f64,
    pub sunlit_area_m2: f64,
    pub flows: Flows,
}

struct Link {
    a: usize,
    b: usize,
    length_m: f64,
    /// A rod keeps its length. A cord only stops the ends moving further apart.
    rod: bool,
}

pub struct World {
    params: Params,
    envelope: Envelope,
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
    upwind_at_start: DVec3,
    phase: Phase,
    phase_time_s: f64,
    time_s: f64,
    ready_time_s: f64,
    scoops_s: f64,
    gas_kg: f64,
    heat: Heat,
    flows: Flows,
    sunlit_area_m2: f64,
    frames: u64,
    volume_m3: f64,
    overpressure_pa: f64,
    /// Pressure of the wind blowing into the mouth.
    ram_pa: f64,
    air_in_kg: f64,
    air_out_kg: f64,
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
        let box_centre = -downwind * (0.8 * params.tether_length_m + params.box_size_m);
        for i in 0..TETHER_POINTS {
            let t = i as f64 / (TETHER_POINTS - 1) as f64;
            let from = DVec3::Z * 0.05 - downwind * 0.1;
            let to = box_centre + DVec3::Z * (params.box_size_m + 0.05);
            pos.push(from.lerp(to, t));
        }
        for i in 0..8 {
            let sign = |bit: usize| if i & bit != 0 { half } else { -half };
            pos.push(
                box_centre + downwind * sign(1) + side * sign(2) + DVec3::Z * (half + sign(4)),
            );
        }

        let mut links = Vec::new();
        // Three cords from the hoop meet at the top of the tether.
        let radius = params.hoop_radius_m();
        let drop = (2.0 * radius).min(0.5 * params.tether_length_m);
        for s in CORD_SEGMENTS {
            links.push(Link {
                a: point(RINGS - 1, s) as usize,
                b: TETHER_START,
                length_m: radius.hypot(drop),
                rod: false,
            });
        }
        let piece = (params.tether_length_m - drop) / (TETHER_POINTS - 1) as f64;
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
            upwind_at_start: -downwind,
            phase: Phase::Filling,
            phase_time_s: 0.0,
            time_s: 0.0,
            ready_time_s: 0.0,
            scoops_s: 0.0,
            gas_kg,
            heat,
            flows: Flows::default(),
            sunlit_area_m2: 0.0,
            frames: 0,
            volume_m3,
            overpressure_pa: 0.0,
            ram_pa: 0.0,
            air_in_kg: 0.0,
            air_out_kg: 0.0,
            envelope,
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

    /// Unit vector from the balloon towards the wind when the launch was set up.
    pub fn upwind_at_start(&self) -> DVec3 {
        self.upwind_at_start
    }

    pub fn towards_sun(&self) -> DVec3 {
        let (e, a) = (self.params.sun_elevation_rad, self.params.sun_azimuth_rad);
        DVec3::new(e.cos() * a.cos(), e.cos() * a.sin(), e.sin())
    }

    /// Lets go of the box, whether or not the balloon can lift it. Only possible while heating.
    pub fn release(&mut self) {
        if self.phase == Phase::Heating {
            self.enter(Phase::Released);
        }
    }

    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.phase_time_s = 0.0;
        self.update_inertia();
    }

    fn outside_density(&self) -> f64 {
        air_density(self.params.air_temperature_k, self.params.air_pressure_pa)
    }

    fn inside_density(&self) -> f64 {
        air_density(self.heat.gas_k, self.params.air_pressure_pa)
    }

    fn weight_kg(&self) -> f64 {
        let p = &self.params;
        p.film_mass_kg_m2 * self.envelope.film_area_m2
            + p.hoop_mass_kg()
            + p.tether_mass_kg
            + p.payload_mass_kg
    }

    fn lift_kg(&self) -> f64 {
        (self.outside_density() - self.inside_density()) * self.volume_m3
    }

    /// How much warmer than outside the air inside must get before the box is let go, in kelvin.
    /// `None` if no temperature is enough.
    pub fn warmth_needed(params: &Params) -> Option<f64> {
        let envelope = Envelope::new(params);
        let film_kg = params.film_mass_kg_m2 * envelope.film_area_m2;
        let total_kg = (1.0 + params.release_margin)
            * (film_kg + params.hoop_mass_kg() + params.tether_mass_kg + params.payload_mass_kg);
        let outside = air_density(params.air_temperature_k, params.air_pressure_pa);
        // Whatever was put in cold, the open balloon draws in air until it has its natural shape.
        let lift = |extra_k: f64| {
            let inside = air_density(params.air_temperature_k + extra_k, params.air_pressure_pa);
            (outside - inside) * NATURAL_FILL * envelope.full_volume_m3
        };
        let (mut lo, mut hi) = (0.0, 100.0);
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

    /// How much warmer than outside the air inside would end up, in kelvin, if the sun and wind
    /// stayed as they are now.
    pub fn warmth_coming(&self, controls: &Controls) -> f64 {
        let surroundings = self.surroundings(controls);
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

    pub fn readout(&self) -> Readout {
        let climb = self.vel[BOX_START..].iter().map(|v| v.z).sum::<f64>() / 8.0;
        Readout {
            phase: self.phase,
            time_s: self.time_s,
            air_inside_k: self.heat.gas_k,
            film_k: self.heat.film_k,
            volume_m3: self.volume_m3,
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
            + ADDED_MASS_SPHERE * self.outside_density() * self.volume_m3)
            / self.envelope.film_area_m2;
        let per_m2 = p.film_mass_kg_m2 + carried_air.max(CLINGING_AIR_M * self.outside_density());
        for (w, area) in self
            .inv_inertia
            .iter_mut()
            .zip(&self.envelope.film_area_per_point_m2)
        {
            *w = 1.0 / (per_m2 * area);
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

    /// Position within a scoop: 0 to 1 while sweeping towards the wind, then back to 0.
    fn stroke(&self, scoops_s: f64) -> f64 {
        let t = (scoops_s / self.params.scoop_period_s).fract();
        smooth(if t < 0.5 { 2.0 * t } else { 2.0 - 2.0 * t })
    }

    /// Where the hands hold point `k` of the mouth.
    fn hand_target(&self, k: usize) -> DVec3 {
        let p = &self.params;
        let angle = std::f64::consts::TAU * k as f64 / SEGMENTS as f64;
        let side = self.upwind_at_start.cross(DVec3::Z);
        let stroke = self.stroke(self.scoops_s);
        let sweeping_back = (self.scoops_s / p.scoop_period_s).fract() >= 0.5;
        // Upright at 0. At a quarter turn the hoop faces the grass.
        let (tip, stroke, height) = match self.phase {
            // The hoop tips over while swinging back. That folds the film below it, so the air
            // stays in.
            Phase::Filling => {
                let tip = if sweeping_back {
                    1.4 * (std::f64::consts::PI * stroke).sin()
                } else {
                    0.0
                };
                (tip, stroke, HANDS_HEIGHT_M)
            }
            _ => {
                let t = smooth(self.phase_time_s / p.standing_time_s);
                (
                    std::f64::consts::FRAC_PI_2 * t,
                    0.0,
                    HANDS_HEIGHT_M + (SET_DOWN_HEIGHT_M - HANDS_HEIGHT_M) * t,
                )
            }
        };
        let centre = self.upwind_at_start * (p.scoop_stroke_m * (stroke - 0.5)) + DVec3::Z * height;
        let up = DVec3::Z * tip.cos() + self.upwind_at_start * tip.sin();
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
        self.scoop_air(dt);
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
    }

    fn advance_phase(&mut self, controls: &Controls, dt: f64) {
        match self.phase {
            Phase::Filling => {
                // Finish the scoop first, so the hands do not jump.
                let start_of_scoop = (self.scoops_s / self.params.scoop_period_s).fract()
                    * self.params.scoop_period_s
                    < dt;
                if self.gas_volume()
                    >= self.params.cold_fill_fraction * self.envelope.full_volume_m3
                    && start_of_scoop
                {
                    self.enter(Phase::Standing);
                }
            }
            Phase::Standing => {
                if self.phase_time_s >= self.params.standing_time_s {
                    self.enter(Phase::Heating);
                }
            }
            Phase::Heating => {
                let enough = self.lift_kg() > (1.0 + self.params.release_margin) * self.weight_kg();
                self.ready_time_s = if enough { self.ready_time_s + dt } else { 0.0 };
                if controls.auto_release && self.ready_time_s >= RELEASE_DELAY_S {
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

    /// Volume the air inside takes up at outside pressure.
    fn gas_volume(&self) -> f64 {
        self.gas_kg / self.inside_density()
    }

    /// Each forward sweep collects the air the open mouth passes through.
    fn scoop_air(&mut self, dt: f64) {
        let p = &self.params;
        if self.phase != Phase::Filling || self.phase_time_s < PICK_UP_S {
            return;
        }
        let before = self.stroke(self.scoops_s);
        self.scoops_s += dt;
        let swept_m = (self.stroke(self.scoops_s) - before).max(0.0) * p.scoop_stroke_m;
        let room = p.cold_fill_fraction * self.envelope.full_volume_m3 - self.gas_volume();
        if room > 0.0 {
            let added =
                std::f64::consts::PI * p.hoop_radius_m().powi(2) * swept_m * self.outside_density();
            self.heat.mix_in(self.gas_kg, added, p.air_temperature_k);
            self.gas_kg += added;
        }
    }

    /// Area through which air can pass between the inside and the outside.
    fn open_area(&self) -> f64 {
        if self.phase == Phase::Filling {
            return 0.0; // the folded film keeps it shut between scoops
        }
        let radius = self.params.hoop_radius_m();
        // Close to the grass, air can only pass through the gap below the hoop.
        let gap = std::f64::consts::TAU * radius * (self.mouth_centre().z.max(0.0) + GRASS_GAP_M);
        let filled = self.volume_m3 / (COLLAPSED_FRACTION * self.envelope.full_volume_m3);
        (std::f64::consts::PI * radius * radius).min(gap) * filled.min(1.0)
    }

    /// Lets a volume of air out through the mouth, or in if it is negative.
    fn pass_mouth(&mut self, out_m3: f64) {
        if out_m3 > 0.0 {
            let kg = out_m3 * self.inside_density();
            self.gas_kg -= kg;
            self.air_out_kg += kg;
        } else {
            let kg = -out_m3 * self.outside_density();
            self.heat
                .mix_in(self.gas_kg, kg, self.params.air_temperature_k);
            self.gas_kg += kg;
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
            air_speed_m_s: (wind_at(controls, centre.z) - velocity).length(),
        }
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
        let open_area_m2 = self.open_area();
        let mut pressure_sum = 0.0;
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
            pressure_sum += self.keep_volume(h, open_area_m2);
            self.keep_lengths(h);
            self.keep_hoop_round();
            self.keep_above_grass();
            for i in 0..TOTAL_POINTS {
                self.vel[i] = (self.pos[i] - self.prev[i]) / h;
            }
        }
        self.damp_film(dt);
        // Averaged over about half a second.
        self.overpressure_pa += 0.03 * (pressure_sum / substeps as f64 - self.overpressure_pa);
    }

    /// Weight, lift and wind.
    fn add_up_forces(&mut self, controls: &Controls) {
        let p = &self.params;
        let outside = self.outside_density();
        // Pressure difference between inside and outside grows by this much per metre of height.
        let lift_gradient = (outside - self.inside_density()) * GRAVITY_M_S2;
        for (f, area) in self
            .force
            .iter_mut()
            .zip(&self.envelope.film_area_per_point_m2)
        {
            *f = DVec3::Z * (-GRAVITY_M_S2 * p.film_mass_kg_m2 * area);
        }
        self.force[TETHER_START..BOX_START]
            .fill(DVec3::Z * (-GRAVITY_M_S2 * p.tether_mass_kg / TETHER_POINTS as f64));

        for f in &mut self.force[mouth_points()] {
            f.z -= GRAVITY_M_S2 * p.hoop_mass_kg() / SEGMENTS as f64;
        }

        // At the mouth, the pressure is the same on both sides.
        let mouth_z = self.mouth_centre().z;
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
            let mut push = outward * (lift_gradient * (height - mouth_z));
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
    fn keep_volume(&mut self, h: f64, open_area_m2: f64) -> f64 {
        self.gradient.fill(DVec3::ZERO);
        // Same sum as `volume`, sharing the area vectors with the gradient.
        let o = self.pos[0];
        let mut enclosed = 0.0;
        for t in self.envelope.film.iter().chain(&self.envelope.lid) {
            let share = area_vector(&self.pos, t) / 3.0;
            enclosed += (self.pos[t[0] as usize] - o).dot(share);
            t.iter().for_each(|&i| self.gradient[i as usize] += share);
        }
        let wanted = self.gas_volume();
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
        let flow =
            MOUTH_FLOW_COEFFICIENT * open_area_m2 * h * (2.0 / self.outside_density()).sqrt();
        let drive = wanted - enclosed - give * self.ram_pa;
        let root = 2.0 * drive.abs() / (flow + (flow * flow + 4.0 * give * drive.abs()).sqrt());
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

    fn keep_lengths(&mut self, h: f64) {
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
            pull(pos, w, l.a as u32, l.b as u32, l.length_m, resists, 0.0);
        }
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

/// Moves two points along the line between them towards the wanted length.
#[inline(always)]
fn pull(
    pos: &mut [DVec3],
    inv_inertia: &[f64],
    a: u32,
    b: u32,
    wanted_m: f64,
    resists: Resists,
    softness: f64,
) {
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
        return;
    }
    let length = squared.sqrt();
    let step = d * ((length - wanted_m) / (length * (wa + wb + softness)));
    pos[a] += step * wa;
    pos[b] -= step * wb;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FRAME_DT_S;

    fn calm() -> Controls {
        Controls {
            wind_speed_m_s: 0.0,
            wind_heading_rad: 0.0,
            sunlight_w_m2: 0.0,
            auto_release: false,
        }
    }

    fn run(world: &mut World, controls: &Controls, seconds: f64) {
        for _ in 0..(seconds / FRAME_DT_S) as usize {
            world.step(controls);
        }
    }

    /// Filled, standing and held, with the air inside `extra_k` warmer than outside. Fills four
    /// times as fast as usual, only to spend less time on it.
    fn ready(params: Params, controls: &Controls, extra_k: f64) -> World {
        let params = Params {
            scoop_period_s: 0.5 * params.scoop_period_s,
            scoop_stroke_m: 2.0 * params.scoop_stroke_m,
            ..params
        };
        let mut world = World::new(params, controls);
        while world.phase != Phase::Heating {
            world.step(controls);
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
        1.5 * World::warmth_needed(&Params::assumed_launch()).unwrap()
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
        world.params.film_mass_kg_m2 * world.envelope.film_area_m2 + world.params.hoop_mass_kg()
    }

    #[test]
    fn pressure_on_the_film_adds_up_to_archimedes() {
        let mut world = ready(Params::assumed_launch(), &calm(), 20.0);
        world.vel.fill(DVec3::ZERO);
        world.volume_m3 = volume(&world.pos, world.envelope.closed_surface());
        world.add_up_forces(&calm());
        let total: DVec3 = world.force[..POINTS].iter().sum();
        let expected = (world.lift_kg() - film_and_hoop_kg(&world)) * GRAVITY_M_S2;
        assert!(
            (total.z - expected).abs() < 1e-9,
            "{total} against {expected}"
        );
        assert!(
            total.truncate().length() < 1e-9,
            "sideways push without wind: {total}"
        );
    }

    #[test]
    fn filling_stops_at_the_chosen_amount() {
        let mut world = World::new(Params::assumed_launch(), &calm());
        while world.phase == Phase::Filling {
            world.step(&calm());
            assert!(world.time_s < 300.0, "still filling after five minutes");
        }
        let fraction = world.volume_m3 / world.envelope.full_volume_m3;
        assert!((fraction - 0.9).abs() < 0.02, "filled to {fraction}");
    }

    #[test]
    fn warm_air_stays_in_the_open_balloon_at_no_extra_pressure() {
        let mut world = ready(Params::assumed_launch(), &calm(), 9.0);
        run_at(&mut world, &calm(), 9.0, 30.0);
        let before = (world.gas_kg, world.air_in_kg, world.air_out_kg);
        run_at(&mut world, &calm(), 9.0, 10.0);
        let (came, went) = (world.air_in_kg - before.1, world.air_out_kg - before.2);
        assert!(
            (world.gas_kg - before.0 - came + went).abs() < 1e-9,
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
        assert!((world.volume_m3 / world.gas_volume() - 1.0).abs() < 2e-3);
    }

    #[test]
    fn a_heated_balloon_pushes_air_out() {
        let mut world = ready(Params::assumed_launch(), &calm(), 9.0);
        run_at(&mut world, &calm(), 9.0, 30.0);
        let (volume_m3, gas_kg) = (world.volume_m3, world.gas_kg);
        run_at(&mut world, &calm(), 19.0, 20.0);
        // At a steady volume, the air left weighs less in proportion to absolute temperature.
        let k = world.params.air_temperature_k;
        let expected = gas_kg * (world.volume_m3 / volume_m3) * (k + 9.0) / (k + 19.0);
        assert!(world.gas_kg < 0.99 * gas_kg);
        assert!(
            (world.gas_kg / expected - 1.0).abs() < 2e-3,
            "{} kg left, expected {expected}",
            world.gas_kg
        );
    }

    #[test]
    fn air_passes_the_mouth_as_through_any_opening() {
        let mut world = ready(Params::assumed_launch(), &calm(), 5.0);
        let (h, area) = (FRAME_DT_S / 20.0, 0.5);
        for squeeze in [0.999, 1.001] {
            world.gas_kg *= squeeze;
            for ram_pa in [0.0, 3.0] {
                world.ram_pa = ram_pa;
                let before = world.gas_volume();
                let pressure = world.keep_volume(h, area) - ram_pa;
                let speed = (2.0 * pressure.abs() / world.outside_density()).sqrt();
                let expected = MOUTH_FLOW_COEFFICIENT * area * speed * pressure.signum() * h;
                let out = before - world.gas_volume();
                assert!(
                    (out / expected - 1.0).abs() < 1e-3,
                    "{out} m3 went out at {pressure} Pa, expected {expected}"
                );
            }
        }
    }

    #[test]
    fn rounding_the_hoop_keeps_its_momentum_and_spin() {
        let mut world = ready(Params::assumed_launch(), &calm(), 5.0);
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
        let mut world = ready(Params::assumed_launch(), &controls, 0.0);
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
        let mut world = ready(Params::assumed_launch(), &controls, warm());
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
        let mut world = ready(Params::assumed_launch(), &controls, 25.0);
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
        let mut world = ready(Params::assumed_launch(), &controls, 15.0);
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
        let params = Params::assumed_launch();
        let needed = World::warmth_needed(&params).unwrap();
        let mut world = ready(params, &calm(), needed);
        // Long enough to draw in the last of its air.
        run_at(&mut world, &calm(), needed, 30.0);
        let ratio = world.lift_kg() / (1.05 * world.weight_kg());
        assert!(
            (ratio - 1.0).abs() < 0.02,
            "at {needed} K the lift is {ratio} of what is needed"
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
            let mut world = World::new(Params::assumed_launch(), &controls);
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
                ..Params::assumed_launch()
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
            let [a, b] = [Params::assumed_launch().substeps, 40].map(|n| s.spawn(move || climb(n)));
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
