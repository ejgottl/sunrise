//! Every number that affects the result of a launch, in one place.

/// Fixed for one launch.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// Diameter of the balloon when it is a full sphere.
    pub diameter_m: f64,
    /// Radius of the hoop that holds the mouth open, as a fraction of the balloon's diameter.
    pub hoop_radius_per_diameter: f64,
    /// Mass of the hoop per metre of its length.
    pub hoop_mass_kg_m: f64,
    pub film_mass_kg_m2: f64,
    /// Young's modulus times thickness.
    pub film_stiffness_n_m: f64,
    pub film_heat_capacity_j_kg_k: f64,
    /// Fraction of the sunlight hitting the balloon that turns into heat in the film.
    pub film_solar_absorptivity: f64,
    pub film_ir_emissivity: f64,
    /// Box, instruments and camera together.
    pub payload_mass_kg: f64,
    /// Edge length of the (cubic) box.
    pub box_size_m: f64,
    pub tether_length_m: f64,
    pub tether_mass_kg: f64,
    /// How full the balloon is, by volume, when scooping stops.
    pub cold_fill_fraction: f64,
    /// Time for one scoop, there and back.
    pub scoop_period_s: f64,
    /// Distance the hoop is swept through the air in one scoop.
    pub scoop_stroke_m: f64,
    /// Time to set the hoop down on the grass once the balloon is full.
    pub standing_time_s: f64,
    pub air_temperature_k: f64,
    pub air_pressure_pa: f64,
    pub sun_elevation_rad: f64,
    /// Direction towards the sun, counter-clockwise from +X (east).
    pub sun_azimuth_rad: f64,
    /// The payload is let go once spare lift exceeds this fraction of the total weight.
    pub release_margin: f64,
    /// Fraction of the sunlight falling on the grass that it reflects.
    pub grass_reflectivity: f64,
    /// Sustained friction between the grass and film or box.
    pub grass_friction: f64,
    /// Numerical: motion steps per 1/60 s. More is more accurate and slower.
    pub substeps: usize,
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
}

impl Params {
    pub fn hoop_radius_m(&self) -> f64 {
        self.hoop_radius_per_diameter * self.diameter_m
    }

    pub fn hoop_mass_kg(&self) -> f64 {
        self.hoop_mass_kg_m * std::f64::consts::TAU * self.hoop_radius_m()
    }

    /// A school launch. The size and the two weights are the real balloon's, as told by its builder.
    /// The rest are ASSUMPTIONS. See "Assumed values" in NOTES.md.
    pub fn assumed_launch() -> Self {
        Self {
            // From the builder: five gores, each cut from film 30 ft long and 12 ft wide.
            diameter_m: 5.8,
            hoop_radius_per_diameter: 0.5 / 5.8, // guess: a common 1 m hula hoop
            hoop_mass_kg_m: 0.4 / std::f64::consts::PI, // guess: 0.4 kg for that hoop
            // The builder's envelope weighs about 2 kg with the hoop. The other 1.6 kg is spread evenly
            // over the film here. The bare 8 um film is only about 0.8 kg of that, and the rest is
            // tape and charcoal.
            film_mass_kg_m2: 0.0151,
            film_stiffness_n_m: 2000.0,        // about 200 MPa x 10 um
            film_heat_capacity_j_kg_k: 2000.0, // EarthSHAB
            film_solar_absorptivity: 0.93,     // EarthSHAB
            film_ir_emissivity: 0.92,          // EarthSHAB
            payload_mass_kg: 2.0,              // from the builder
            box_size_m: 0.3,
            tether_length_m: 6.0, // estimated from the 360-degree launch video, see NOTES.md
            tether_mass_kg: 0.03,
            cold_fill_fraction: 0.9,
            scoop_period_s: 1.6,
            scoop_stroke_m: 0.8,
            standing_time_s: 6.0,
            air_temperature_k: 288.15,
            air_pressure_pa: 101_325.0,
            sun_elevation_rad: 45f64.to_radians(),
            sun_azimuth_rad: (-60f64).to_radians(), // south-southeast, a mid-morning launch
            release_margin: 0.05,
            grass_reflectivity: 0.2, // EarthSHAB
            grass_friction: 0.6,
            substeps: 20, // with 10, film stretches by 19 % in a 4 m/s wind
        }
    }

    /// Panics if a value is outside the range where the model means anything.
    pub fn validate(&self) {
        let check = |name: &str, v: f64, lo: f64, hi: f64| {
            assert!(v >= lo && v <= hi, "{name} = {v} is outside {lo}..={hi}");
        };
        check("diameter_m", self.diameter_m, 1.0, 8.0);
        check(
            "hoop_radius_per_diameter",
            self.hoop_radius_per_diameter,
            0.03,
            0.11, // wider would touch the grass on the largest balloon
        );
        check("hoop_mass_kg_m", self.hoop_mass_kg_m, 0.01, 1.0);
        check("film_mass_kg_m2", self.film_mass_kg_m2, 0.001, 0.2);
        check("film_stiffness_n_m", self.film_stiffness_n_m, 10.0, 1e5);
        check(
            "film_heat_capacity_j_kg_k",
            self.film_heat_capacity_j_kg_k,
            500.0,
            5000.0,
        );
        check(
            "film_solar_absorptivity",
            self.film_solar_absorptivity,
            0.0,
            1.0,
        );
        check("film_ir_emissivity", self.film_ir_emissivity, 0.0, 1.0);
        check("payload_mass_kg", self.payload_mass_kg, 0.02, 20.0);
        check("box_size_m", self.box_size_m, 0.05, 1.0);
        check("tether_length_m", self.tether_length_m, 0.3, 20.0);
        check("tether_mass_kg", self.tether_mass_kg, 0.001, 1.0);
        check("cold_fill_fraction", self.cold_fill_fraction, 0.1, 1.0);
        check("scoop_period_s", self.scoop_period_s, 0.2, 10.0);
        check("scoop_stroke_m", self.scoop_stroke_m, 0.1, 2.0);
        check("standing_time_s", self.standing_time_s, 0.5, 60.0);
        check("air_temperature_k", self.air_temperature_k, 230.0, 325.0);
        check("air_pressure_pa", self.air_pressure_pa, 5e4, 1.1e5);
        check(
            "sun_elevation_rad",
            self.sun_elevation_rad,
            0.05,
            std::f64::consts::FRAC_PI_2,
        );
        check("release_margin", self.release_margin, 0.0, 1.0);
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
