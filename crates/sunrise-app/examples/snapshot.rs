//! Draws moments of a launch to PPM files, without a window:
//! `cargo run --release -p sunrise-app --example snapshot -- <folder> <wind m/s> <seconds>...`
//! Set `CAMERA=yaw,pitch,distance`, in degrees and metres, to look from elsewhere.

use eframe::wgpu;
use std::future::Future;
use std::io::Write;
use std::task::{Context, Poll, Waker};
use sunrise_app::{
    renderer::Renderer,
    shapes::Shapes,
    stage::{Camera, Stage},
};
use sunrise_sim::{Controls, Params, Phase, Steer};

const SIZE: [u32; 2] = [2560, 1440]; // a multiple of 256 bytes per row

fn wait<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(v) = future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            return v;
        }
        std::thread::yield_now();
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = std::path::PathBuf::from(args.next().expect("needs a folder"));
    let wind_speed_m_s: f64 = args
        .next()
        .expect("needs a wind speed")
        .parse()
        .expect("wind must be a number");
    let mut times: Vec<f64> = args
        .map(|a| a.parse().expect("times must be numbers"))
        .collect();
    times.sort_by(f64::total_cmp);

    let instance = wgpu::Instance::default();
    let adapter = wait(instance.request_adapter(&Default::default())).expect("no graphics adapter");
    println!("drawing with {}", adapter.get_info().name);
    let (device, queue) =
        wait(adapter.request_device(&Default::default())).expect("no graphics device");
    let mut renderer = Renderer::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm);
    let mut shapes = Shapes::default();

    let controls = Controls {
        wind_speed_m_s,
        wind_heading_rad: 0.0,
        sunlight_w_m2: 1000.0,
        auto_release: true,
        steer: match std::env::var("WALK") {
            Ok(text) => {
                let (east, north) = text.split_once(',').expect("WALK needs two numbers");
                let number = |a: &str| a.parse().expect("WALK needs two numbers");
                Steer::To(glam::DVec2::new(number(east), number(north)))
            }
            Err(_) => Steer::Unasked,
        },
    };
    let mut camera = Camera::default();
    if let Ok(text) = std::env::var("CAMERA") {
        let n: Vec<f64> = text
            .split(',')
            .map(|a| a.parse().expect("CAMERA needs three numbers"))
            .collect();
        camera.yaw_rad = n[0].to_radians();
        camera.pitch_rad = n[1].to_radians();
        camera.distance_m = n[2];
    }
    let mut stage = Stage::new(Params::assumed_launch(), &controls, camera);
    for time in times {
        // The clock stops at the end of the launch.
        while stage.world.readout().time_s < time && stage.world.readout().phase != Phase::Finished
        {
            stage.step(&controls);
        }
        let view = stage.draw(
            &controls,
            stage.world.forecast(&controls).as_ref(),
            &mut shapes,
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        renderer.draw(&device, &queue, &mut encoder, SIZE, &view, &shapes);
        let row = SIZE[0] * 4;
        let out = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * SIZE[1]) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let picture = renderer.picture().expect("just drawn");
        encoder.copy_texture_to_buffer(
            picture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &out,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            picture.size(),
        );
        queue.submit([encoder.finish()]);
        out.slice(..).map_async(wgpu::MapMode::Read, |r| {
            r.expect("reading the picture back failed")
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("drawing failed");
        let data = out.slice(..).get_mapped_range().expect("picture is mapped");
        let rgb: Vec<u8> = data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect();
        let path = folder.join(format!("t{time:04.0}.ppm"));
        let mut file = std::fs::File::create(&path).expect("cannot create the picture file");
        write!(file, "P6\n{} {}\n255\n", SIZE[0], SIZE[1]).unwrap();
        file.write_all(&rgb).unwrap();
        let r = stage.world.readout();
        println!(
            "{} {:?} box {:.2} m, {:.1} K warmer",
            path.display(),
            r.phase,
            r.box_height_m,
            r.air_inside_k - stage.world.params().air_temperature_k
        );
    }
}
