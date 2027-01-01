//! Every number that affects the result of a launch, in one place.

use glam::DVec2;

/// The builder's hoop is 48 inches across.
const HOOP_DIAMETER_M: f64 = 1.2192;

/// Fixed for one launch.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// Diameter of the balloon when it is a full sphere.
    pub diameter_m: f64,
    /// Radius of the hoop that holds the mouth open, as a fraction of the balloon's diameter.
    pub hoop_radius_per_diameter: f64,
    /// Mass of the hoop per metre of its length.
    pub hoop_mass_kg_m: f64,
    /// Mass of the film with its charcoal, without the tape.
    pub film_mass_kg_m2: f64,
    /// Mass of the tape on each seam per metre of its length.
    pub tape_mass_kg_m: f64,
    /// Young's modulus times thickness.
    pub film_stiffness_n_m: f64,
    pub film_heat_capacity_j_kg_k: f64,
    /// Fraction of light that passes through one layer of film. What does not pass or bounce off
    /// turns into heat.
    pub film_light_passed: f64,
    /// Fraction of light that bounces off one layer of film.
    pub film_light_reflected: f64,
    pub film_ir_emissivity: f64,
    /// Box, instruments and camera together.
    pub payload_mass_kg: f64,
    /// Edge length of the (cubic) box.
    pub box_size_m: f64,
    pub tether_length_m: f64,
    pub tether_mass_kg: f64,
    /// Length of the cord by which the person holds the balloon, from the hands to where the hoop's
    /// lines meet.
    pub launch_cord_m: f64,
    /// How full the balloon is, by volume, when the fan is switched off.
    pub cold_fill_fraction: f64,
    /// Pressure of the fan's stream, spread over the whole hoop.
    pub fan_pressure_pa: f64,
    /// Part of the hoop that air gets in through while filling. The rest is blocked by slack film,
    /// and a fan is smaller than the hoop.
    pub filling_opening: f64,
    /// Time to set the hoop down on the grass once the balloon is full.
    pub standing_time_s: f64,
    pub air_temperature_k: f64,
    pub air_pressure_pa: f64,
    pub sun_elevation_rad: f64,
    /// Direction towards the sun, counter-clockwise from +X (east).
    pub sun_azimuth_rad: f64,
    /// The payload is let go once the balloon could lift this much more.
    pub release_spare_kg: f64,
    /// Fraction of the sunlight falling on the grass that it reflects.
    pub grass_reflectivity: f64,
    /// Sustained friction between the grass and film or box.
    pub grass_friction: f64,
    /// What stands around the field. See `field`.
    pub trees: bool,
    pub light_poles: bool,
    pub power_line: bool,
    /// Whether the balloon is filled at the upwind end of the field, or in the middle.
    pub at_upwind_end: bool,
    /// Numerical: motion steps per 1/60 s. More is more accurate and slower.
    pub substeps: usize,
}

/// Where the person goes with the balloon.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Steer {
    /// Wherever they think best.
    #[default]
    Unasked,
    /// To this place on the field, east and north of the middle.
    To(DVec2),
    /// This way, or nowhere if it is zero.
    Way(DVec2),
}

/// Can be changed at any moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    /// Steady wind speed 2 m above the grass.
    pub wind_speed_m_s: f64,
    /// Direction the wind blows *towards*, counter-clockwise from +X (east).
    pub wind_heading_rad: f64,
    /// Direct sunlight on a surface that faces the sun. Light from the sky and the grass follows from
    /// it.
    pub sunlight_w_m2: f64,
    /// Let go automatically when there is enough lift. Otherwise wait for `World::release`.
    pub auto_release: bool,
    pub steer: Steer,
}

impl Params {
    pub fn hoop_radius_m(&self) -> f64 {
        self.hoop_radius_per_diameter * self.diameter_m
    }

    pub fn hoop_mass_kg(&self) -> f64 {
        self.hoop_mass_kg_m * std::f64::consts::TAU * self.hoop_radius_m()
    }

    /// Fraction of the light hitting the balloon that turns into heat. Light that passes the near
    /// side has a second chance at the far side. What bounces around after that is left out.
    pub fn balloon_light_absorbed(&self) -> f64 {
        (1.0 - self.film_light_passed - self.film_light_reflected) * (1.0 + self.film_light_passed)
    }

    /// A school launch. The size, the weights, the hoop and the way it is filled and let go are the
    /// real balloon's, as told by its builder. The rest are ASSUMPTIONS. See "Assumed values" in NOTES.md.
    pub fn assumed_launch() -> Self {
        Self {
            // From the builder: five gores, each cut from film 30 ft long and 12 ft wide.
            diameter_m: 5.8,
            hoop_radius_per_diameter: HOOP_DIAMETER_M / 2.0 / 5.8,
            hoop_mass_kg_m: 0.05 / (std::f64::consts::PI * HOOP_DIAMETER_M), // 50 g of carbon fibre
            // Makes the whole envelope 1.9 kg. The builder weighed theirs: 1.8 to 2 kg with charcoal, tape
            // and hoop. The bare film is 7.2 to 7.6 g/m2 of this.
            film_mass_kg_m2: 0.0168,
            tape_mass_kg_m: 0.0024, // guess: 2 inch package tape at about 47 g/m2
            film_stiffness_n_m: 2000.0, // about 200 MPa x 10 um
            film_heat_capacity_j_kg_k: 2000.0, // EarthSHAB
            // Chosen so that a launch in full sun and no wind takes roughly as long as the builder's,
            // and so that the balloon does not stand up under heavy cloud. See NOTES.md.
            film_light_passed: 0.3,
            film_light_reflected: 0.1,
            film_ir_emissivity: 0.92, // EarthSHAB
            payload_mass_kg: 2.0,     // from the builder
            box_size_m: 0.3,
            tether_length_m: 6.0, // estimated from the 360-degree launch video, see NOTES.md
            tether_mass_kg: 0.03,
            launch_cord_m: 3.0, // guess, short enough that the box stays on the ground
            cold_fill_fraction: 0.75, // from the builder
            fan_pressure_pa: 1.0, // guess: a box fan's 2 m/s, slowed by the slack film
            // Chosen so that filling takes the builder's 5 minutes with a fan and no wind.
            filling_opening: 0.24,
            standing_time_s: 6.0,
            air_temperature_k: 288.15,
            air_pressure_pa: 83_500.0, // standard at 1600 m, about as high as the builder's fields
            sun_elevation_rad: 45f64.to_radians(),
            sun_azimuth_rad: (-60f64).to_radians(), // south-southeast, a mid-morning launch
            // The builder: lets go when it "pulls the payload +300g".
            release_spare_kg: 0.3,
            grass_reflectivity: 0.2, // EarthSHAB
            grass_friction: 0.6,
            trees: true,
            light_poles: true,
            power_line: true,
            at_upwind_end: true,
            substeps: 20, // with 10, film stretches by 19 % in a 4 m/s wind
        }
    }

    /// Panics if a value is outside the range where the model means anything.
    pub fn validate(&self) {
        let check = |name: &str, v: f64, lo: f64, hi: f64| {
            assert!(v >= lo && v <= hi, "{name} = {v} is outside {lo}..={hi}");
        };
        check("diameter_m", self.diameter_m, 1.0, 8.0);
        assert!(
            self.sun_azimuth_rad.is_finite(),
            "sun_azimuth_rad is not a number"
        );
        check(
            "hoop_radius_per_diameter",
            self.hoop_radius_per_diameter,
            0.03,
            0.11, // wider would touch the grass on the largest balloon
        );
        check("hoop_mass_kg_m", self.hoop_mass_kg_m, 0.01, 1.0);
        check("film_mass_kg_m2", self.film_mass_kg_m2, 0.001, 0.2);
        check("tape_mass_kg_m", self.tape_mass_kg_m, 0.0, 0.05);
        check("film_stiffness_n_m", self.film_stiffness_n_m, 10.0, 1e5);
        check(
            "film_heat_capacity_j_kg_k",
            self.film_heat_capacity_j_kg_k,
            500.0,
            5000.0,
        );
        check("film_light_passed", self.film_light_passed, 0.0, 0.9);
        check("film_light_reflected", self.film_light_reflected, 0.0, 0.1);
        check("film_ir_emissivity", self.film_ir_emissivity, 0.0, 1.0);
        check("payload_mass_kg", self.payload_mass_kg, 0.02, 20.0);
        check("box_size_m", self.box_size_m, 0.05, 1.0);
        check("tether_length_m", self.tether_length_m, 0.3, 20.0);
        check("tether_mass_kg", self.tether_mass_kg, 0.001, 1.0);
        check("launch_cord_m", self.launch_cord_m, 0.2, 10.0);
        check("cold_fill_fraction", self.cold_fill_fraction, 0.1, 1.0);
        check("fan_pressure_pa", self.fan_pressure_pa, 0.0, 20.0);
        check("filling_opening", self.filling_opening, 0.05, 1.0);
        check("standing_time_s", self.standing_time_s, 0.5, 60.0);
        check("air_temperature_k", self.air_temperature_k, 230.0, 325.0);
        check("air_pressure_pa", self.air_pressure_pa, 5e4, 1.1e5);
        check(
            "sun_elevation_rad",
            self.sun_elevation_rad,
            0.05,
            std::f64::consts::FRAC_PI_2,
        );
        check("release_spare_kg", self.release_spare_kg, 0.0, 5.0);
        check("substeps", self.substeps as f64, 5.0, 200.0);
        check("grass_reflectivity", self.grass_reflectivity, 0.0, 1.0);
        check("grass_friction", self.grass_friction, 0.0, 2.0);
    }
}

impl Controls {
    /// Panics if a value is outside the range where the model means anything.
    pub fn validate(&self) {
        assert!(
            (0.0..=15.0).contains(&self.wind_speed_m_s),
            "wind {} m/s",
            self.wind_speed_m_s
        );
        assert!(self.wind_heading_rad.is_finite());
        assert!(
            (0.0..=1400.0).contains(&self.sunlight_w_m2),
            "sunlight {} W/m2",
            self.sunlight_w_m2
        );
    }
}
