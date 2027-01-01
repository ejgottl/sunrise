//! Draws moments of a launch to PPM files, without a window. To see what can be set:
//! `cargo run --release -p sunrise-app --example snapshot -- --help`

use clap::Parser;
use eframe::wgpu;
use std::future::Future;
use std::io::Write;
use std::task::{Context, Poll, Waker};
use sunrise_app::{
    app::limits::{self, within},
    renderer::Renderer,
    shapes::Shapes,
    stage::{Camera, Stage},
};
use sunrise_sim::{Controls, Params, Phase, Steer};

/// Simulates a solar balloon launch and saves pictures of it, as PPM files.
///
/// The wind blows from west to east.
#[derive(Parser)]
#[command(name = "snapshot", version, allow_negative_numbers = true)]
struct Args {
    /// When to take the pictures, in seconds from the start
    #[arg(short, long, required = true, num_args = 1.., value_name = "SECONDS", value_parser = within(0.0..=36_000.0))]
    times: Vec<f64>,
    /// Folder for the pictures. It has to exist
    #[arg(short, long, default_value = ".")]
    folder: std::path::PathBuf,
    /// Wind speed, in m/s
    #[arg(short, long, default_value_t = 1.0, value_parser = within(limits::WIND_M_S))]
    wind: f64,
    /// Direct sunlight, in W/m²
    #[arg(short, long, default_value_t = 1000.0, value_parser = within(limits::SUNLIGHT_W_M2))]
    sunlight: f64,
    /// Where to send Ray before the launch, in metres from the middle of the field
    #[arg(long, num_args = 2, value_names = ["EAST", "NORTH"], value_parser = within(-1e3..=1e3))]
    walk: Option<Vec<f64>>,
    /// Where to look from: two angles in degrees, and a distance in metres
    #[arg(long, num_args = 3, value_names = ["YAW", "PITCH", "DISTANCE"], value_parser = within(-1e3..=1e3))]
    camera: Option<Vec<f64>>,
}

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
    let args = Args::parse();
    let mut times = args.times;
    times.sort_by(f64::total_cmp);

    let instance = wgpu::Instance::default();
    let adapter = wait(instance.request_adapter(&Default::default())).expect("no graphics adapter");
    println!("drawing with {}", adapter.get_info().name);
    let (device, queue) =
        wait(adapter.request_device(&Default::default())).expect("no graphics device");
    let mut renderer = Renderer::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm);
    let mut shapes = Shapes::default();

    let controls = Controls {
        wind_speed_m_s: args.wind,
        wind_heading_rad: 0.0,
        sunlight_w_m2: args.sunlight,
        auto_release: true,
        steer: match args.walk.as_deref() {
            Some(&[east, north]) => Steer::To(glam::DVec2::new(east, north)),
            _ => Steer::Unasked,
        },
    };
    let mut camera = Camera::default();
    if let Some(&[yaw, pitch, distance_m]) = args.camera.as_deref() {
        camera.yaw_rad = yaw.to_radians();
        camera.pitch_rad = pitch.to_radians();
        camera.distance_m = distance_m.max(1.0);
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
        let path = args.folder.join(format!("t{time:04.0}.ppm"));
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
