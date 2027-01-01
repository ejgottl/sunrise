//! The command line of the window.

use clap::Parser;
use std::ops::RangeInclusive;
use sunrise_app::app::{Setup, limits};
use sunrise_sim::Params;

/// Simulates the launch of a solar balloon, in a window.
///
/// The options say how everything is set at the start. All of it can also be changed in the window.
#[derive(Parser)]
#[command(name = "sunrise", version)]
pub struct Args {
    /// Wind speed, in m/s
    #[arg(short, long, default_value_t = 1.0, value_parser = within(limits::WIND_M_S))]
    wind: f64,
    /// Where the wind comes from, in degrees: 0 is north, 90 is east
    #[arg(long, default_value_t = 270.0, value_parser = within(limits::WIND_FROM_DEG))]
    wind_from: f64,
    /// Direct sunlight, in W/m²
    #[arg(short, long, default_value_t = 1000.0, value_parser = within(limits::SUNLIGHT_W_M2))]
    sunlight: f64,
    /// Diameter of the full balloon, in m
    #[arg(short, long, default_value_t = 5.8, value_parser = within(limits::DIAMETER_M))]
    diameter: f64,
    /// Weight of the box with its instruments, in kg
    #[arg(short, long, default_value_t = 2.0, value_parser = within(kilos(limits::PAYLOAD_G)))]
    payload: f64,
    /// Weight of the film with its charcoal, in g/m²
    #[arg(long, default_value_t = 16.8, value_parser = within(limits::FILM_G_M2))]
    film: f64,
    /// Light that passes through each layer of film, in %
    #[arg(long, default_value_t = 30.0, value_parser = within(limits::LIGHT_PASSED_PERCENT))]
    light_passed: f64,
    /// Air temperature outside, in °C
    #[arg(
        long,
        default_value_t = 15.0,
        value_parser = within(limits::AIR_C),
        allow_negative_numbers = true
    )]
    air: f64,
    /// How fast the time runs: 1, 2, 4 or 8 times as fast as it really does
    #[arg(long, default_value_t = 1.0, value_parser = speed)]
    speed: f64,
    /// Do not launch until told to
    #[arg(long)]
    wait: bool,
    /// Fill the balloon in the middle of the field, not at its upwind end
    #[arg(long)]
    from_middle: bool,
    /// Leave out the trees
    #[arg(long)]
    no_trees: bool,
    /// Leave out the light poles
    #[arg(long)]
    no_light_poles: bool,
    /// Leave out the power line
    #[arg(long)]
    no_power_line: bool,
}

impl Args {
    pub fn setup(self) -> Setup {
        Setup {
            wind_m_s: self.wind,
            wind_from_deg: self.wind_from,
            sunlight_w_m2: self.sunlight,
            auto_launch: !self.wait,
            speed: self.speed,
            params: Params {
                diameter_m: self.diameter,
                payload_mass_kg: self.payload,
                film_mass_kg_m2: self.film / 1e3,
                film_light_passed: self.light_passed / 100.0,
                air_temperature_k: self.air + 273.15,
                trees: !self.no_trees,
                light_poles: !self.no_light_poles,
                power_line: !self.no_power_line,
                at_upwind_end: !self.from_middle,
                ..Params::assumed_launch()
            },
        }
    }
}

fn kilos(grams: RangeInclusive<f64>) -> RangeInclusive<f64> {
    grams.start() / 1e3..=grams.end() / 1e3
}

/// Reads a number that the controls in the window could be set to as well.
fn within(range: RangeInclusive<f64>) -> impl Fn(&str) -> Result<f64, String> + Clone {
    move |text| {
        let number: f64 = text.parse().map_err(|_| "not a number".to_owned())?;
        if range.contains(&number) {
            Ok(number)
        } else {
            Err(format!(
                "has to be from {} to {}",
                range.start(),
                range.end()
            ))
        }
    }
}

fn speed(text: &str) -> Result<f64, String> {
    let wanted = text.parse().ok();
    let found = limits::SPEEDS.into_iter().find(|s| Some(*s) == wanted);
    found.ok_or_else(|| "has to be 1, 2, 4 or 8".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn read(options: &[&str]) -> Result<Setup, clap::Error> {
        Args::try_parse_from([&["sunrise"], options].concat()).map(Args::setup)
    }

    #[test]
    fn without_options_it_starts_like_the_web_page() {
        Args::command().debug_assert();
        let (setup, usual) = (read(&[]).unwrap(), Setup::default());
        // Numbers that are converted can be off by a rounding.
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(close(
            setup.params.film_mass_kg_m2,
            usual.params.film_mass_kg_m2
        ));
        assert!(close(
            setup.params.air_temperature_k,
            usual.params.air_temperature_k
        ));
        let params = Params {
            film_mass_kg_m2: usual.params.film_mass_kg_m2,
            air_temperature_k: usual.params.air_temperature_k,
            ..setup.params.clone()
        };
        assert_eq!(Setup { params, ..setup }, usual);
    }

    #[test]
    fn options_are_read_and_checked() {
        let setup = read(&[
            "--wind",
            "3",
            "-p",
            "4",
            "--air",
            "-5",
            "--no-trees",
            "--speed",
            "8",
        ]);
        let setup = setup.unwrap();
        assert_eq!((setup.wind_m_s, setup.speed), (3.0, 8.0));
        assert_eq!(setup.params.payload_mass_kg, 4.0);
        assert!((setup.params.air_temperature_k - 268.15).abs() < 1e-9);
        assert!(!setup.params.trees && setup.params.light_poles);
        for wrong in [
            ["--wind", "50"],
            ["--wind", "NaN"],
            ["--speed", "3"],
            ["--film", "x"],
        ] {
            assert!(read(&wrong).is_err(), "{wrong:?}");
        }
    }
}
