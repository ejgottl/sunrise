//! Prints a whole launch as a table:
//! `cargo run --release -p sunrise-sim --example launch_log -- [wind m/s] [sunlight W/m2] [diameter m] [payload kg] [stop after s] [light passed by the film] [spare lift kg]`

use sunrise_sim::{Controls, Params, Phase, Steer, World};

fn main() {
    let args: Vec<f64> = std::env::args()
        .skip(1)
        .map(|a| a.parse().expect("arguments must be numbers"))
        .collect();
    let mut params = Params::assumed_launch();
    let mut controls = Controls {
        wind_speed_m_s: 1.0,
        wind_heading_rad: 0.0,
        sunlight_w_m2: 900.0,
        auto_release: true,
        steer: Steer::Unasked,
    };
    let mut stop_after_s = 900.0;
    for (i, &v) in args.iter().enumerate() {
        match i {
            0 => controls.wind_speed_m_s = v,
            1 => controls.sunlight_w_m2 = v,
            2 => params.diameter_m = v,
            3 => params.payload_mass_kg = v,
            4 => stop_after_s = v,
            5 => params.film_light_passed = v,
            6 => params.release_spare_kg = v,
            7 => params.cold_fill_fraction = v,
            _ => panic!("too many arguments"),
        }
    }
    println!("{params:?}\n{controls:?}");
    let mut world = World::new(params, &controls);
    println!(
        "   time phase     air+K film+K  vol%  lift_g weight_g box_m climb dP_Pa shadow_m2 centre_z  hoop_z in_kg out_kg stretch"
    );
    let started = std::time::Instant::now();
    let mut next_line_s = 0.0;
    let mut stretch = 0.0f64;
    let mut phase = Phase::Filling;
    while world.readout().phase != Phase::Finished && world.readout().time_s < stop_after_s {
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
