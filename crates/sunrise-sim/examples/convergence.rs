//! Compares a launch with different numbers of motion steps per frame.
use sunrise_sim::{Controls, Params, Phase, Steer, World};

fn main() {
    // Strong sun and a light payload, so it lifts off soon.
    let controls = Controls {
        wind_speed_m_s: 0.0,
        wind_heading_rad: 0.0,
        sunlight_w_m2: 1400.0,
        auto_release: true,
        steer: Steer::Unasked,
    };
    let counts = [10usize, 20, 40, 80];
    let logs: Vec<Vec<String>> = std::thread::scope(|s| {
        let runs = counts.map(|substeps| {
            s.spawn(move || {
                let params = Params {
                    substeps,
                    payload_mass_kg: 0.05,
                    ..Params::assumed_launch()
                };
                let mut world = World::new(params, &controls);
                let mut log = Vec::new();
                while world.readout().time_s < 130.0 && world.readout().phase != Phase::Finished {
                    world.step(&controls);
                    let r = world.readout();
                    if (r.time_s * 60.0).round() as u64 % 480 == 0 {
                        log.push(format!(
                            "{:3.0}s {:8} z{:5.2} box{:5.2} v{:5.2} L{:4.0} V{:5.2} p{:5.2}",
                            r.time_s,
                            format!("{:?}", r.phase),
                            world.balloon_centre().z,
                            r.box_height_m,
                            r.climb_m_s,
                            r.lift_kg * 1e3,
                            r.volume_m3,
                            r.overpressure_pa
                        ));
                    }
                }
                log
            })
        });
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    for (n, log) in counts.iter().zip(logs) {
        println!("--- {n} steps per frame");
        log.iter().for_each(|l| println!("{l}"));
    }
}
