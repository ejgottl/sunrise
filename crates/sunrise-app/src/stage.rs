//! The launch as something to look at: the physics, the person, and the camera.

use crate::renderer::View;
use crate::shapes::Shapes;
use glam::{DVec3, Vec3};
use sunrise_sim::envelope::{RINGS, SEGMENTS, point};
use sunrise_sim::{Controls, FRAME_DT_S, Params, Phase, World, world::wind_at};

/// Metres per second at which the person walks between jobs.
const WALK_M_S: f64 = 1.3;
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

pub struct Stage {
    pub world: World,
    pub camera: Camera,
    focus: DVec3,
    feet: DVec3,
    facing: DVec3,
}

impl Stage {
    pub fn new(params: Params, controls: &Controls, camera: Camera) -> Self {
        let world = World::new(params, controls);
        let mut stage = Self {
            focus: DVec3::ZERO,
            feet: DVec3::ZERO,
            facing: DVec3::X,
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
        let (spot, facing) = self.workplace();
        let to_go = spot - self.feet;
        let stride = WALK_M_S * FRAME_DT_S;
        if to_go.length() > stride {
            self.feet += to_go.normalize() * stride;
            self.turn_to(if to_go.length() > 0.4 { to_go } else { facing });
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

    /// Where the person should stand, and which way to look.
    fn workplace(&self) -> (DVec3, DVec3) {
        let upwind = self.world.upwind_at_start();
        let side = self.person_side();
        match self.world.readout().phase {
            // Beside the open mouth, holding the hoop up to the fan.
            Phase::Filling | Phase::Standing => {
                let reach = 0.22 + self.world.params().hoop_radius_m();
                (upwind * 0.15 + side * reach, -side - upwind * 0.25)
            }
            _ => {
                let height = self.world.readout().box_height_m;
                let start = -self.box_on_grass(upwind);
                let spot = upwind * start + side * 0.62;
                let look = self.world.balloon_centre() - spot;
                (
                    spot,
                    if height > 0.3 {
                        DVec3::new(look.x, look.y, 0.0)
                    } else {
                        -side - upwind * 0.4
                    },
                )
            }
        }
    }

    /// The side of the balloon the person works on: across the wind, behind it for the camera's
    /// starting position when the wind is from the west.
    fn person_side(&self) -> DVec3 {
        self.world.upwind_at_start().cross(DVec3::Z)
    }

    /// Distance downwind of the start at which the box was put down.
    fn box_on_grass(&self, upwind: DVec3) -> f64 {
        let p = self.world.params();
        debug_assert!((upwind.length() - 1.0).abs() < 1e-9);
        -(0.8 * p.tether_length_m + p.box_size_m)
    }

    fn wanted_focus(&self) -> DVec3 {
        let balloon = self.world.balloon_centre();
        let payload = self.world.box_centre();
        let on_ground = balloon.lerp(payload, 0.25);
        DVec3::new(on_ground.x, on_ground.y, on_ground.z.max(0.9))
    }

    fn hands(&self) -> [Option<DVec3>; 2] {
        let film = self.world.film_points();
        let rim =
            |fraction: f64| film[point(RINGS - 1, (fraction * SEGMENTS as f64) as usize) as usize];
        match self.world.readout().phase {
            Phase::Filling | Phase::Standing => {
                if self.world.mouth_centre().z < 0.5 {
                    return [None, None]; // too low to reach
                }
                // The two edges of the opening nearest the person, one high and one low.
                let side = self.person_side();
                let near = if (rim(0.0) - rim(0.5)).dot(side) > 0.0 {
                    [0.94, 0.12]
                } else {
                    [0.56, 0.38]
                };
                near.map(|f| Some(rim(f)))
            }
            Phase::Heating => {
                // Holding the tether where it is easy to reach.
                let reachable = |p: &&DVec3| {
                    (0.5..1.5).contains(&p.z) && (**p - self.feet).truncate().length() < 0.75
                };
                [
                    self.world.tether_points().iter().rfind(reachable).copied(),
                    None,
                ]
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
                [None, (0.5..25.0).contains(&up).then_some(wave)]
            }
        }
    }

    /// Fills `shapes` and returns how to look at them.
    pub fn draw(&self, controls: &Controls, shapes: &mut Shapes) -> View {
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
            level * c.distance_m + DVec3::Z * 1.6
        } else {
            let e = origin + away * c.distance_m;
            DVec3::new(e.x, e.y, e.z.max(0.25))
        };
        shapes.clear(origin);
        shapes.balloon(&self.world);
        shapes.hoop(&self.world);
        shapes.tether(&self.world);
        shapes.payload(&self.world);
        let upwind = self.world.upwind_at_start();
        // The empty balloon lies on the tarp, and the fan stands at its edge.
        let tarp_centre = upwind * (1.6 - 0.5 * TARP_SIDE_M);
        let tarp_half = upwind * (0.5 * TARP_SIDE_M);
        shapes.tarp(tarp_centre, tarp_half);
        // Off to one side, clear of the line to the box.
        let fan = upwind * 1.15 - self.person_side() * 0.45;
        let running = matches!(self.world.readout().phase, Phase::Filling);
        let turned = if running {
            47.0 * self.world.readout().time_s
        } else {
            0.0
        };
        shapes.fan(fan, -fan, (turned % std::f64::consts::TAU) as f32);
        shapes.person(self.feet, self.facing, self.hands());
        let sock = upwind * 3.2 + self.person_side() * 3.0;
        let time_s = self.world.readout().time_s;
        shapes.windsock(sock, controls, time_s);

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
        }
    }
}
