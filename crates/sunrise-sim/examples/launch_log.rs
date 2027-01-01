//! Prints a whole launch as a table. To see what can be set:
//! `cargo run --release -p sunrise-sim --example launch_log -- --help`

use clap::Parser;
use sunrise_sim::{Controls, Params, Phase, Steer, World};

/// Simulates a solar balloon launch and prints it as a table.
///
/// Anything you leave out is as in the simulator. The wind blows from west to east.
#[derive(Parser)]
#[command(name = "launch_log", version)]
struct Args {
    /// Wind speed, in m/s
    #[arg(short, long, default_value_t = 1.0)]
    wind: f64,
    /// Direct sunlight, in W/m²
    #[arg(short, long, default_value_t = 1000.0)]
    sunlight: f64,
    /// Diameter of the full balloon, in m
    #[arg(short, long, default_value_t = Params::assumed_launch().diameter_m)]
    diameter: f64,
    /// Weight of the box with its instruments, in kg
    #[arg(short, long, default_value_t = Params::assumed_launch().payload_mass_kg)]
    payload: f64,
    /// How full the fan makes the balloon, in %
    #[arg(long, default_value_t = 100.0 * Params::assumed_launch().cold_fill_fraction)]
    fill: f64,
    /// Light that passes through each layer of film, in %
    #[arg(long, default_value_t = 100.0 * Params::assumed_launch().film_light_passed)]
    light_passed: f64,
    /// Lift beyond all the weight at which the launch starts, in kg
    #[arg(long, default_value_t = Params::assumed_launch().release_spare_kg)]
    spare_lift: f64,
    /// When to stop if the balloon is not away by then, in seconds
    #[arg(short, long, default_value_t = 900.0)]
    until: f64,
}

fn main() {
    let args = Args::parse();
    let params = Params {
        diameter_m: args.diameter,
        payload_mass_kg: args.payload,
        cold_fill_fraction: args.fill / 100.0,
        film_light_passed: args.light_passed / 100.0,
        release_spare_kg: args.spare_lift,
        ..Params::assumed_launch()
    };
    let controls = Controls {
        wind_speed_m_s: args.wind,
        wind_heading_rad: 0.0,
        sunlight_w_m2: args.sunlight,
        auto_release: true,
        steer: Steer::Unasked,
    };
    println!("{params:?}\n{controls:?}");
    let mut world = World::new(params, &controls);
    println!(
        "   time phase     air+K film+K  vol%  lift_g weight_g box_m climb dP_Pa shadow_m2 centre_z  hoop_z in_kg out_kg stretch"
    );
    let started = std::time::Instant::now();
    let mut next_line_s = 0.0;
    let mut stretch = 0.0f64;
    let mut phase = Phase::Filling;
    while world.readout().phase != Phase::Finished && world.readout().time_s < args.until {
        world.step(&controls);
        // Largest stretch of the film since the last line, as length over unstretched length.
        let film = world.film_points();
        for e in &world.envelope().edges {
            let length = film[e.a as usize].distance(film[e.b as usize]);
            stretch = stretch.max(length / e.rest_m);
        }
        let r = world.readout();
        let new_phase = r.phase != phase;
        phase = r.phase;
        if r.time_s >= next_line_s || new_phase {
            if !new_phase {
                next_line_s += 15.0;
            }
            println!(
                "{:7.1} {:9} {:5.1} {:5.1} {:6.1} {:7.0} {:7.0} {:6.2} {:5.2} {:5.2} {:6.2} {:6.2} {:6.2} {:6.1} {:6.1} {:6.3}",
                r.time_s,
                format!("{:?}", r.phase),
                r.air_inside_k - world.params().air_temperature_k,
                r.film_k - world.params().air_temperature_k,
                100.0 * r.warm_m3 / r.full_volume_m3,
                1e3 * r.lift_kg,
                1e3 * r.weight_kg,
                r.box_height_m,
                r.climb_m_s,
                r.overpressure_pa,
                r.sunlit_area_m2,
                world.balloon_centre().z,
                world.mouth_centre().z,
                r.air_in_kg,
                r.air_out_kg,
                std::mem::take(&mut stretch),
            );
        }
    }
    let took = started.elapsed().as_secs_f64();
    let time_s = world.readout().time_s;
    println!(
        "simulated {time_s:.0} s in {took:.1} s: {:.0}x real time",
        time_s / took
    );
}
