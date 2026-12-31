//! Heat flow between the sun, the film, the air inside, and the surroundings.
//!
//! Two temperatures: one for the film, one for the well-mixed air inside. The formulas follow
//! EarthSHAB, a published solar balloon model (<https://github.com/tkschuler/EarthSHAB>,
//! `sphere_balloon.py`), except where a comment says otherwise.
//!
//! Left out: sunlight scattered by the sky or reflected by the grass (so heating is slightly
//! underestimated), sunlight passing through the film, and humidity.

use crate::params::Params;

pub const GRAVITY_M_S2: f64 = 9.80665;
pub const R_AIR_J_KG_K: f64 = 287.05;
pub const CP_AIR_J_KG_K: f64 = 1005.0;
pub const STEFAN_BOLTZMANN_W_M2_K4: f64 = 5.670_374e-8;

/// Ideal gas law.
pub fn air_density(temperature_k: f64, pressure_pa: f64) -> f64 {
    pressure_pa / (R_AIR_J_KG_K * temperature_k)
}

/// Dynamic viscosity in Pa s (Sutherland's law).
pub fn air_viscosity(t_k: f64) -> f64 {
    1.458e-6 * t_k.powf(1.5) / (t_k + 110.4)
}

/// Thermal conductivity in W/(m K).
pub fn air_conductivity(t_k: f64) -> f64 {
    0.0241 * (t_k / 273.15).powf(0.9)
}

pub fn prandtl(t_k: f64) -> f64 {
    air_viscosity(t_k) * CP_AIR_J_KG_K / air_conductivity(t_k)
}

/// Effective temperature of a clear sky (Swinbank 1963), in kelvin.
pub fn sky_temperature(air_k: f64) -> f64 {
    0.0552 * air_k.powf(1.5)
}

/// Heat transfer coefficient outside the balloon, W/(m2 K).
///
/// The larger of still-air and wind-driven convection. The wind part is Whitaker's sphere formula.
/// It is published for Re < 7.6e4, while a 2.5 m balloon in a 2 m/s wind is near Re = 3e5, so
/// treat the effect of wind on temperature as approximate.
pub fn outer_coefficient(
    film_k: f64,
    air_k: f64,
    pressure_pa: f64,
    speed_m_s: f64,
    diameter_m: f64,
) -> f64 {
    let mean_k = 0.5 * (film_k + air_k);
    let kinematic = air_viscosity(mean_k) / air_density(mean_k, pressure_pa);
    let pr = prandtl(mean_k);
    let ra = pr * GRAVITY_M_S2 * (film_k - air_k).abs() * diameter_m.powi(3)
        / (mean_k * kinematic * kinematic);
    let nu_still = if ra < 1.5e8 {
        2.0 + 0.6 * ra.powf(0.25)
    } else {
        0.1 * ra.powf(0.34)
    };
    let re = speed_m_s * diameter_m / kinematic;
    let nu_wind = 2.0 + (0.4 * re.sqrt() + 0.06 * re.powf(2.0 / 3.0)) * pr.powf(0.4);
    nu_still.max(nu_wind) * air_conductivity(mean_k) / diameter_m
}

/// Heat transfer coefficient between the film and the air inside, W/(m2 K).
pub fn inner_coefficient(film_k: f64, gas_k: f64, pressure_pa: f64) -> f64 {
    let mean_k = 0.5 * (film_k + gas_k);
    let rho_over_mu = air_density(mean_k, pressure_pa) / air_viscosity(mean_k);
    let group = rho_over_mu * rho_over_mu * GRAVITY_M_S2 * (film_k - gas_k).abs() * prandtl(mean_k)
        / mean_k;
    0.13 * air_conductivity(mean_k) * group.cbrt()
}

#[derive(Clone, Copy, Debug)]
pub struct Surroundings {
    pub sunlight_w_m2: f64,
    /// Area of the balloon's shadow on a plane facing the sun.
    pub sunlit_area_m2: f64,
    /// Speed of the air relative to the balloon.
    pub air_speed_m_s: f64,
}

/// Heat flows in watts. Positive means in the direction the name says.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flows {
    pub sun_to_film: f64,
    pub film_to_outside_air: f64,
    pub film_to_sky_and_ground: f64,
    pub film_to_gas: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Heat {
    pub film_k: f64,
    pub gas_k: f64,
}

impl Heat {
    pub fn flows(&self, p: &Params, film_area_m2: f64, s: Surroundings) -> Flows {
        let h_out = outer_coefficient(
            self.film_k,
            p.air_temperature_k,
            p.air_pressure_pa,
            s.air_speed_m_s,
            p.diameter_m,
        );
        let h_in = inner_coefficient(self.film_k, self.gas_k, p.air_pressure_pa);
        // Half of the surroundings is sky and half is grass, taken to be at air temperature.
        let surroundings_t4 =
            0.5 * sky_temperature(p.air_temperature_k).powi(4) + 0.5 * p.air_temperature_k.powi(4);
        Flows {
            sun_to_film: p.film_solar_absorptivity * s.sunlight_w_m2 * s.sunlit_area_m2,
            film_to_outside_air: h_out * film_area_m2 * (self.film_k - p.air_temperature_k),
            film_to_sky_and_ground: p.film_ir_emissivity
                * STEFAN_BOLTZMANN_W_M2_K4
                * film_area_m2
                * (self.film_k.powi(4) - surroundings_t4),
            film_to_gas: h_in * film_area_m2 * (self.film_k - self.gas_k),
        }
    }

    /// Advances both temperatures. The air expands freely against the atmosphere, so its heat
    /// capacity is the constant-pressure one.
    pub fn step(
        &mut self,
        p: &Params,
        film_area_m2: f64,
        gas_mass_kg: f64,
        s: Surroundings,
        dt_s: f64,
    ) -> Flows {
        let f = self.flows(p, film_area_m2, s);
        let film_j_k = p.film_mass_kg_m2 * film_area_m2 * p.film_heat_capacity_j_kg_k;
        self.film_k += dt_s
            * (f.sun_to_film - f.film_to_outside_air - f.film_to_sky_and_ground - f.film_to_gas)
            / film_j_k;
        self.gas_k += dt_s * f.film_to_gas / (gas_mass_kg * CP_AIR_J_KG_K);
        assert!(
            (200.0..450.0).contains(&self.film_k) && (200.0..450.0).contains(&self.gas_k),
            "temperatures out of range: film {} K, air inside {} K",
            self.film_k,
            self.gas_k
        );
        f
    }

    /// Mixes outside air into the air inside.
    pub fn mix_in(&mut self, gas_mass_kg: f64, added_kg: f64, added_k: f64) {
        self.gas_k = (self.gas_k * gas_mass_kg + added_k * added_kg) / (gas_mass_kg + added_kg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle(sunlight_w_m2: f64, air_speed_m_s: f64) -> (Heat, Flows) {
        let p = Params::assumed_launch();
        let area_m2 = std::f64::consts::PI * p.diameter_m.powi(2);
        let gas_kg = p.cold_fill_fraction * area_m2 * p.diameter_m / 6.0
            * air_density(p.air_temperature_k, p.air_pressure_pa);
        let mut heat = Heat {
            film_k: p.air_temperature_k,
            gas_k: p.air_temperature_k,
        };
        let s = Surroundings {
            sunlight_w_m2,
            sunlit_area_m2: area_m2 / 4.0,
            air_speed_m_s,
        };
        let mut flows = Flows::default();
        for _ in 0..3600 * 30 {
            flows = heat.step(&p, area_m2, gas_kg, s, 1.0 / 30.0);
        }
        (heat, flows)
    }

    #[test]
    fn air_properties_match_tables() {
        // Dry air at 300 K and 1 atm (Incropera, table A.4).
        assert!((air_density(300.0, 101_325.0) - 1.1614).abs() < 0.02);
        assert!((air_viscosity(300.0) / 1.846e-5 - 1.0).abs() < 0.01);
        assert!((air_conductivity(300.0) / 0.0263 - 1.0).abs() < 0.02);
        assert!((prandtl(300.0) - 0.707).abs() < 0.02);
    }

    #[test]
    fn energy_balances_when_settled() {
        let (heat, f) = settle(900.0, 0.5);
        let out = f.film_to_outside_air + f.film_to_sky_and_ground;
        assert!((f.sun_to_film / out - 1.0).abs() < 1e-3, "{f:?}");
        assert!((heat.film_k - heat.gas_k).abs() < 0.5, "{heat:?}");
    }

    #[test]
    fn more_sun_warms_and_more_wind_cools() {
        let warmth = |sun, wind| settle(sun, wind).0.gas_k;
        assert!(warmth(1000.0, 1.0) > warmth(500.0, 1.0) + 3.0);
        assert!(warmth(1000.0, 1.0) > warmth(1000.0, 5.0) + 2.0);
        // Under a clear sky without sun, the film ends up slightly colder than the air.
        let night = warmth(0.0, 0.0) - Params::assumed_launch().air_temperature_k;
        assert!((-10.0..0.0).contains(&night), "{night} K");
    }
}
