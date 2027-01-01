//! The launch as something to look at: the physics, the person, and the camera.

use crate::renderer::View;
use crate::shapes::Shapes;
use glam::{DVec2, DVec3, Vec3};
use sunrise_sim::envelope::{RINGS, SEGMENTS, point};
use sunrise_sim::{
    Controls, FRAME_DT_S, Params, Phase, World, field, forecast::Forecast, world::wind_at,
};

/// Longest loop the person can let out, compared with the distance from the hoop to the box. From the
/// builder, and long enough for the box to hang in the air before they drop one end.
const CORD_LOOP_PART: f64 = 1.5;
/// Metres per second at which the person walks between jobs.
const WALK_M_S: f64 = 1.3;
/// And gets out of the balloon's way.
const HURRY_M_S: f64 = 2.5;
/// And keeps up with the balloon as it leaves, jogging if need be.
const ESCORT_M_S: f64 = 3.0;
/// How far upwind of the balloon, clear of the box below it.
const ESCORT_BEHIND_M: f64 = 1.3;
/// Film higher up than this passes over the person's head.
const OVERHEAD_M: f64 = 2.0;
/// The tarp is 30 feet square.
const TARP_SIDE_M: f64 = 9.144;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Direction from the balloon to the camera, counter-clockwise from +X.
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub distance_m: f64,
    /// Stay on the grass and look up at the balloon, instead of flying along with it.
    pub from_ground: bool,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw_rad: (-105f64).to_radians(),
            pitch_rad: 0.17,
            distance_m: 18.0,
            from_ground: false,
        }
    }
}

#[derive(Clone)]
pub struct Stage {
    pub world: World,
    pub camera: Camera,
    focus: DVec3,
    feet: DVec3,
    facing: DVec3,
    /// 0 with the fan at the hoop, 1 with it out of the way.
    fan_aside: f64,
    /// Angle of its blades.
    fan_turned: f64,
    cord: Cord,
}

/// The launch cord, which the person lets go of in two steps, and never gets back.
#[derive(Clone, Copy, PartialEq)]
enum Cord {
    BothEndsHeld,
    OneEndHeld,
    Dropped,
}

impl Stage {
    pub fn new(params: Params, controls: &Controls, camera: Camera) -> Self {
        let world = World::new(params, controls);
        let mut stage = Self {
            focus: DVec3::ZERO,
            feet: DVec3::ZERO,
            facing: DVec3::X,
            fan_aside: f64::from(!world.fan_runs(controls)),
            fan_turned: 0.0,
            cord: Cord::BothEndsHeld,
            world,
            camera,
        };
        stage.focus = stage.wanted_focus();
        (stage.feet, stage.facing) = stage.workplace();
        stage
    }

    /// Advances everything by one simulation step.
    pub fn step(&mut self, controls: &Controls) {
        self.world.step(controls);
        let fan_runs = self.world.fan_runs(controls);
        let moved = FRAME_DT_S / 2.5;
        self.fan_aside = (self.fan_aside + if fan_runs { -moved } else { moved }).clamp(0.0, 1.0);
        if fan_runs {
            self.fan_turned = (self.fan_turned + 47.0 * FRAME_DT_S) % std::f64::consts::TAU;
        }
        self.let_cord_run();
        let (spot, facing) = self.workplace();
        let out = self.clear_of_film(self.feet, 0.35);
        let backing = out != self.feet;
        let (spot, speed) = if backing {
            (out, HURRY_M_S)
        } else if self.escorting() || self.world.readout().phase == Phase::Launching {
            (spot, ESCORT_M_S)
        } else {
            (self.clear_of_film(spot, 0.45), WALK_M_S)
        };
        let to_go = spot - self.feet;
        let stride = speed * FRAME_DT_S;
        if to_go.length() > stride {
            self.feet += to_go.normalize() * stride;
            // Backs away from the balloon facing it.
            let walking = to_go.length() > 0.4 && !backing;
            self.turn_to(if walking { to_go } else { facing });
        } else {
            self.feet = spot;
            self.turn_to(facing);
        }
        let blend = 1.0 - (-3.0 * FRAME_DT_S).exp();
        self.focus = self.focus.lerp(self.wanted_focus(), blend);
    }

    fn turn_to(&mut self, direction: DVec3) {
        self.facing = self
            .facing
            .lerp(direction.normalize_or(DVec3::X), 0.08)
            .normalize_or(DVec3::X);
    }

    /// Whether the person still has hold of the launch cord. At first they let it out, and the balloon
    /// picks up the box. Then they drop one end, and it runs out from under the hoop.
    fn holds_cord(&self) -> bool {
        self.cord != Cord::Dropped
    }

    fn let_cord_run(&mut self) {
        if self.world.on_cord() {
            return;
        }
        let out_m = (self.world.tether_points()[0] - self.cord_hand()).length();
        if out_m >= 2.0 * self.cord_loop_m() || self.world.readout().phase == Phase::Finished {
            self.cord = Cord::Dropped;
        } else if out_m >= self.cord_loop_m() && self.cord == Cord::BothEndsHeld {
            self.cord = Cord::OneEndHeld;
        }
    }

    fn cord_loop_m(&self) -> f64 {
        CORD_LOOP_PART * self.world.params().tether_length_m
    }

    /// Whether the person is walking along under the rising balloon, cord in hand.
    fn escorting(&self) -> bool {
        !self.world.on_cord() && self.holds_cord()
    }

    /// The place itself, or if the film is there or too close, the nearest place outside it in the
    /// direction away from the balloon's middle.
    fn clear_of_film(&self, place: DVec3, gap_m: f64) -> DVec3 {
        let flat = |p: DVec3| DVec3::new(p.x, p.y, 0.0);
        let middle = flat(self.world.balloon_centre());
        let away = (flat(place) - middle).normalize_or(self.world.upwind());
        let across = DVec3::Z.cross(away);
        let reach = self
            .world
            .film_points()
            .iter()
            .filter(|p| p.z < OVERHEAD_M && (**p - middle).dot(across).abs() < 0.45)
            .map(|p| (*p - middle).dot(away))
            .fold(f64::NEG_INFINITY, f64::max);
        if (flat(place) - middle).length() < reach + gap_m {
            middle + away * (reach + gap_m)
        } else {
            place
        }
    }

    /// Where the person holds the cord. They never let go of it while the balloon is being filled.
    fn cord_hand(&self) -> DVec3 {
        if !self.world.on_cord() {
            return self.feet + self.facing * 0.4 + DVec3::Z * 1.5;
        }
        let there = self.world.cord_hand();
        let beside = self.feet + self.facing * 0.3 + self.world.upwind() * 0.25 + DVec3::Z * 1.1;
        // Blends from one to the other while walking over.
        let t = (((there - self.feet).truncate().length() - 0.45) / 0.5).clamp(0.0, 1.0);
        there.lerp(beside, t * t * (3.0 - 2.0 * t))
    }

    /// Where the person should stand, and which way to look.
    fn workplace(&self) -> (DVec3, DVec3) {
        let upwind = self.world.upwind();
        let side = self.person_side();
        match self.world.readout().phase {
            // Just in front of the open mouth, holding the hoop up to the fan by its edge.
            Phase::Filling | Phase::Standing => {
                let edge = self.world.params().hoop_radius_m();
                (
                    self.world.mouth_place() + upwind * 0.45 + side * edge,
                    -side * 0.4 - upwind,
                )
            }
            _ if self.escorting() => {
                let knot = self.world.tether_points()[0];
                let under = DVec3::new(knot.x, knot.y, 0.0);
                let spot = under + upwind * ESCORT_BEHIND_M;
                // Stops at the edge of the field, and lets the cord run out.
                (field::walkable(spot), -upwind)
            }
            // Stays where the cord ran out, and watches the balloon go.
            Phase::Released | Phase::Finished => {
                let look = self.world.balloon_centre() - self.feet;
                (self.feet, DVec3::new(look.x, look.y, 0.0))
            }
            _ => {
                // Leaning back against the pull of the launch cord.
                let hand = self.world.cord_hand();
                (DVec3::new(hand.x, hand.y, 0.0) + upwind * 0.4, -upwind)
            }
        }
    }

    /// The side of the balloon the person works on: across the wind, behind it for the camera's
    /// starting position when the wind is from the west.
    fn person_side(&self) -> DVec3 {
        self.world.upwind().cross(DVec3::Z)
    }

    fn wanted_focus(&self) -> DVec3 {
        let balloon = self.world.balloon_centre();
        let payload = self.world.box_centre();
        let on_ground = balloon.lerp(payload, 0.25);
        // Low enough to keep the person in view while they walk along.
        let highest = if self.escorting() && self.world.readout().box_height_m < 1.35 {
            7.5
        } else {
            f64::INFINITY
        };
        DVec3::new(on_ground.x, on_ground.y, on_ground.z.clamp(0.9, highest))
    }

    fn hands(&self) -> [Option<DVec3>; 2] {
        let film = self.world.film_points();
        let rim =
            |fraction: f64| film[point(RINGS - 1, (fraction * SEGMENTS as f64) as usize) as usize];
        match self.world.readout().phase {
            Phase::Filling | Phase::Standing => {
                let cord = Some(self.cord_hand());
                if self.world.mouth_centre().z < 0.5 {
                    return [None, cord]; // the hoop is too low to reach
                }
                // The upper edge of the opening, on the person's side.
                let side = self.person_side();
                let near = if (rim(0.0) - rim(0.5)).dot(side) > 0.0 {
                    0.12
                } else {
                    0.38
                };
                [Some(rim(near)), cord]
            }
            _ if self.holds_cord() => {
                // Both hands on the launch cord, once there.
                let hand = self.cord_hand();
                if self.world.box_carried() {
                    let handle =
                        self.world.box_centre() + DVec3::Z * (0.5 * self.world.params().box_size_m);
                    return [Some(handle), Some(hand)];
                }
                let there = self.escorting() || hand.distance(self.world.cord_hand()) < 0.05;
                [there.then_some(hand - DVec3::Z * 0.25), Some(hand)]
            }
            // Waving goodbye.
            _ => {
                let up = self.world.readout().box_height_m;
                let t = self.world.readout().time_s;
                let left = DVec3::Z.cross(self.facing);
                let wave = self.feet
                    + left * (0.42 + 0.14 * (6.0 * t).sin())
                    + DVec3::Z * 1.9
                    + self.facing * 0.1;
                let leaves = (0.5..25.0).contains(&up) && self.world.hit().is_none();
                [None, leaves.then_some(wave)]
            }
        }
    }

    /// The place on the grass that is seen at a place in the picture, if it is not the sky. See
    /// [`View::towards`].
    pub fn grass_at(&self, view: &View, right: f32, up: f32, aspect: f32) -> Option<DVec2> {
        let ahead = view.towards(right, up, aspect).as_dvec3();
        let eye = self.focus + view.eye.as_dvec3();
        (ahead.z < -1e-3).then(|| (eye - ahead * (eye.z / ahead.z)).truncate())
    }

    /// A direction over the grass, as seen by the camera: rightwards and away from it.
    pub fn over_grass(&self, right: f64, away: f64) -> DVec2 {
        let ahead = -DVec2::from_angle(self.camera.yaw_rad);
        (ahead * away - ahead.perp() * right).normalize_or_zero()
    }

    /// Fills `shapes` and returns how to look at them.
    pub fn draw(&self, controls: &Controls, path: Option<&Forecast>, shapes: &mut Shapes) -> View {
        let c = &self.camera;
        let away = DVec3::new(
            c.pitch_rad.cos() * c.yaw_rad.cos(),
            c.pitch_rad.cos() * c.yaw_rad.sin(),
            c.pitch_rad.sin(),
        );
        let origin = self.focus;
        let eye = if c.from_ground {
            // Where the camera was before the balloon left.
            let level = DVec3::new(c.yaw_rad.cos(), c.yaw_rad.sin(), 0.0);
            self.world.site() + level * c.distance_m + DVec3::Z * 1.6
        } else {
            let e = origin + away * c.distance_m;
            DVec3::new(e.x, e.y, e.z.max(0.25))
        };
        shapes.clear(origin);
        shapes.balloon(&self.world);
        shapes.hoop(&self.world);
        shapes.tether(&self.world);
        let held = self
            .holds_cord()
            .then_some((self.cord_loop_m(), self.cord == Cord::BothEndsHeld));
        shapes.launch_cord(&self.world, self.feet, self.cord_hand(), held);
        shapes.payload(&self.world);
        let upwind = self.world.upwind_at_start();
        let (tarp_centre, tarp_half) = (self.world.tarp_middle(), upwind * (0.5 * TARP_SIDE_M));
        shapes.tarp(tarp_centre, tarp_half);
        // Right at the hoop while it blows, and otherwise out of the way of the cord.
        let t = self.fan_aside;
        let aside = t * t * (3.0 - 2.0 * t);
        let (ahead, beside) = (self.world.upwind(), self.person_side());
        let fan = self.world.mouth_place() + ahead * (0.5 + 0.7 * aside) - beside * (1.5 * aside);
        shapes.fan(fan, -ahead, self.fan_turned as f32);
        shapes.person(self.feet, self.facing, self.hands());
        let sock = self.world.site() + upwind * 3.2 + upwind.cross(DVec3::Z) * 3.0;
        let time_s = self.world.readout().time_s;
        shapes.windsock(sock, controls, time_s);
        if let Some(path) = path {
            shapes.path(path, eye);
        }
        if let Some(place) = self.world.going_to(controls) {
            shapes.goal(place, eye);
        }

        // Cover everything near the balloon and, while it is low, the ground its shadow falls on.
        let height = self.world.balloon_centre().z;
        let radius = 4.0 + 1.6 * self.world.params().diameter_m + height.min(12.0) * 0.8;
        let sun = self.world.towards_sun();
        let shadow_on_grass = -sun * (height / sun.z);
        let centre = self.world.balloon_centre()
            + if height < 12.0 {
                shadow_on_grass * 0.5
            } else {
                DVec3::ZERO
            };
        let p = self.world.params();
        View {
            eye: (eye - origin).as_vec3(),
            look_at: Vec3::ZERO,
            towards_sun: sun.as_vec3(),
            brightness: (controls.sunlight_w_m2 / 1000.0).clamp(0.0, 1.0) as f32,
            wind: wind_at(controls, 2.0).as_vec3(),
            time_s: (time_s % 3600.0) as f32,
            shadow_centre: (centre - origin).as_vec3(),
            shadow_radius: radius as f32,
            film_passes: self.world.params().film_light_passed as f32,
            tarp_centre: (tarp_centre - origin).as_vec3(),
            tarp_half: tarp_half.as_vec3(),
            scenery: [p.trees, p.light_poles, p.power_line],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sunrise_sim::Steer;

    #[test]
    fn a_click_finds_the_grass_that_is_seen_there() {
        let controls = Controls {
            wind_speed_m_s: 1.0,
            wind_heading_rad: 0.0,
            sunlight_w_m2: 1000.0,
            auto_release: true,
            steer: Steer::Unasked,
        };
        for from_ground in [false, true] {
            let camera = Camera {
                pitch_rad: 0.5,
                from_ground,
                ..Camera::default()
            };
            let stage = Stage::new(Params::assumed_launch(), &controls, camera);
            let view = stage.draw(&controls, None, &mut Shapes::default());
            let at = |right, up| stage.grass_at(&view, right, up, 1.5);
            // The camera looks straight at the focus, and the grass behind that is further away.
            let eye = stage.focus + view.eye.as_dvec3();
            let ahead = stage.focus - eye;
            let wanted = (eye - ahead * (eye.z / ahead.z)).truncate();
            let middle = at(0.0, 0.0).expect("looks down");
            assert!(middle.distance(wanted) < 0.01, "{middle}, not {wanted}");
            let right = at(0.3, 0.0).unwrap() - middle;
            assert!(right.normalize().dot(stage.over_grass(1.0, 0.0)) > 0.99);
            let nearer = at(0.0, -0.3).unwrap() - middle;
            assert!(nearer.normalize().dot(stage.over_grass(0.0, -1.0)) > 0.99);
            assert!(at(0.0, 5.0).is_none(), "that is the sky");
        }
    }

    /// Part of the time that film is where the person is, and how far film on the ground reaches
    /// over the edge of the tarp. The wind turns round after 220 s, and the second part stops there.
    fn touched(wind_speed_m_s: f64) -> (f64, f64) {
        let mut controls = Controls {
            wind_speed_m_s,
            wind_heading_rad: 0.0,
            sunlight_w_m2: 1000.0,
            auto_release: true,
            steer: Steer::Unasked,
        };
        // Fills fast, to get past it sooner.
        let params = Params {
            filling_opening: 1.0,
            ..Params::assumed_launch()
        };
        let mut stage = Stage::new(params, &controls, Camera::default());
        let (mut touching, steps) = (0, 290 * 60);
        let mut over_edge_m = f64::NEG_INFINITY;
        for step in 0..steps {
            if step == 220 * 60 {
                controls.wind_heading_rad = std::f64::consts::PI;
            }
            stage.step(&controls);
            if step < 220 * 60 {
                let middle = stage.world.tarp_middle();
                let low = stage.world.film_points().iter().filter(|p| p.z < 0.15);
                over_edge_m = low
                    .map(|p| (*p - middle).truncate().abs().max_element() - 0.5 * TARP_SIDE_M)
                    .fold(over_edge_m, f64::max);
            }
            touching += usize::from(stage.clear_of_film(stage.feet, 0.2) != stage.feet);
        }
        (touching as f64 / steps as f64, over_edge_m)
    }

    #[test]
    fn the_person_keeps_out_of_the_balloon_and_the_balloon_on_the_tarp() {
        std::thread::scope(|s| {
            for wind in [0.0, 1.0, 4.0] {
                s.spawn(move || {
                    let (part, over_edge_m) = touched(wind);
                    println!("wind {wind}: {over_edge_m:.2} m over the edge");
                    assert!(over_edge_m < 0.35, "{over_edge_m} m off at {wind} m/s");
                    println!("wind {wind}: {:.1} % of the time", 100.0 * part);
                    assert!(part < 0.02, "{part} of the time at {wind} m/s");
                });
            }
        });
    }
}
