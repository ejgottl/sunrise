//! The window: controls on the left, the field on the right.

use crate::dial;
use crate::renderer::{Renderer, View};
use crate::shapes::Shapes;
use crate::stage::{Camera, Stage};
use crate::timeline::{Inputs, Timeline};
use eframe::egui::{self, Color32, RichText};
use eframe::{egui_wgpu, wgpu};
use glam::DVec2;
use std::sync::{Arc, Mutex};
use sunrise_sim::{
    Controls, FRAME_DT_S, Params, Phase, Readout, Steer, World, field::Kind, forecast::Forecast,
    world::FINISH_HEIGHT_M,
};

/// Longest time to spend on physics per picture. Beyond this the launch runs slower than asked.
const PHYSICS_BUDGET_S: f64 = 0.014;
const MPH_PER_M_S: f64 = 2.236_936;
const STORY_HEIGHT: f32 = 78.0;
const TWO_LINES: f32 = 36.0;
/// Below this width, the picture is shown without words or a timeline over it.
const STORY_MIN_WIDTH: f32 = 240.0;
/// Widest and highest picture to draw, in pixels. Larger screens get it enlarged.
const MOST_PIXELS: f32 = 4096.0;
const MAX_WIND_M_S: f64 = 8.0;
/// Narrower than this, the controls start out hidden.
const NARROW: f32 = 700.0;

/// What the controls can be set to.
pub mod limits {
    use std::ops::RangeInclusive;

    pub const WIND_M_S: RangeInclusive<f64> = 0.0..=super::MAX_WIND_M_S;
    pub const WIND_FROM_DEG: RangeInclusive<f64> = 0.0..=359.0;
    pub const SUNLIGHT_W_M2: RangeInclusive<f64> = 0.0..=1100.0;
    pub const DIAMETER_M: RangeInclusive<f64> = 1.5..=8.0;
    pub const PAYLOAD_G: RangeInclusive<f64> = 50.0..=5000.0;
    pub const FILM_G_M2: RangeInclusive<f64> = 5.0..=30.0;
    pub const LIGHT_PASSED_PERCENT: RangeInclusive<f64> = 5.0..=80.0;
    pub const AIR_C: RangeInclusive<f64> = -10.0..=35.0;
    pub const SPEEDS: [f64; 4] = [1.0, 2.0, 4.0, 8.0];

    /// Reads a number within limits from the command line.
    pub fn within(range: RangeInclusive<f64>) -> impl Fn(&str) -> Result<f64, String> + Clone {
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
}

/// How everything is set when the program starts.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub wind_m_s: f64,
    /// Compass direction the wind comes from.
    pub wind_from_deg: f64,
    pub sunlight_w_m2: f64,
    /// Launch as soon as there is enough lift.
    pub auto_launch: bool,
    pub speed: f64,
    pub params: Params,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            wind_m_s: 1.0,
            wind_from_deg: 270.0,
            sunlight_w_m2: 1000.0,
            auto_launch: true,
            speed: 1.0,
            params: Params::assumed_launch(),
        }
    }
}

pub struct App {
    stage: Stage,
    inputs: Inputs,
    timeline: Timeline,
    /// Settings for the next launch.
    next: Params,
    /// Warmth needed to fly by this launch, and by the next one.
    needed_now_k: Option<f64>,
    needed_next_k: Option<f64>,
    speed: f64,
    playing: bool,
    /// The timeline is being dragged.
    scrubbing: bool,
    /// Ray is being walked with the keys.
    keys_held: bool,
    pace: Pace,
    show_controls: Option<bool>,
    show_path: bool,
    path: Option<Forecast>,
    /// When and for what the path was worked out.
    path_for: Option<(u64, Inputs, bool)>,
    scene: Arc<Mutex<Scene>>,
}

/// Shared with the drawing callback.
struct Scene {
    renderer: Renderer,
    shapes: Shapes,
}

struct Draw {
    scene: Arc<Mutex<Scene>>,
    view: View,
    size: [u32; 2],
}

impl egui_wgpu::CallbackTrait for Draw {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        _: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Scene { renderer, shapes } = &mut *self.scene.lock().expect("drawing failed earlier");
        renderer.draw(device, queue, encoder, self.size, &self.view, shapes);
        Vec::new()
    }

    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _: &egui_wgpu::CallbackResources,
    ) {
        self.scene
            .lock()
            .expect("drawing failed earlier")
            .renderer
            .copy_to(pass);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn now_s() -> f64 {
    static START: std::sync::LazyLock<std::time::Instant> =
        std::sync::LazyLock::new(std::time::Instant::now);
    START.elapsed().as_secs_f64()
}

#[cfg(target_arch = "wasm32")]
fn now_s() -> f64 {
    let window = eframe::web_sys::window().expect("runs in a browser window");
    window.performance().expect("browser has a clock").now() / 1000.0
}

/// Size of the picture to draw for an area of the screen, both in pixels. Keeps its shape.
fn picture_size(area: egui::Vec2) -> [u32; 2] {
    let shrink = (MOST_PIXELS / area.max_elem().max(1.0)).min(1.0);
    [area.x, area.y].map(|v| (v * shrink).round().max(1.0) as u32)
}

/// Compass direction the wind comes from, as a heading it blows towards. North is +Y.
fn heading_rad(from_deg: f64) -> f64 {
    (270.0 - from_deg).to_radians()
}

fn compass(deg: f64) -> &'static str {
    const NAMES: [&str; 8] = [
        "north",
        "northeast",
        "east",
        "southeast",
        "south",
        "southwest",
        "west",
        "northwest",
    ];
    NAMES[(deg.rem_euclid(360.0) / 45.0).round() as usize % 8]
}

fn describe_sun(w_m2: f64) -> &'static str {
    match w_m2 {
        ..100.0 => "heavy cloud",
        ..350.0 => "cloudy",
        ..650.0 => "hazy sun",
        ..900.0 => "sunny",
        _ => "bright, clear sky",
    }
}

/// How many physics steps to take for each picture. Pictures do not arrive at perfectly even times,
/// and a step does not always take equally long. Following every wobble makes the launch jerk, so
/// this follows averages instead.
#[derive(Default)]
struct Pace {
    /// Average time between pictures, and to work out one step. Zero until measured.
    picture_s: f64,
    step_s: f64,
    /// Part of a step still owed, or already given.
    owed: f64,
    /// From 0 to 1: how often the computer could not keep up lately.
    short: f64,
}

impl Pace {
    fn steps(&mut self, elapsed_s: f64, speed: f64) -> usize {
        // Ignore long pauses, such as a hidden browser tab.
        blend(&mut self.picture_s, elapsed_s.min(0.1), 0.1);
        let wanted = self.owed + self.picture_s * speed / FRAME_DT_S;
        let able = if self.step_s > 0.0 {
            (PHYSICS_BUDGET_S / self.step_s).max(1.0)
        } else {
            1.0
        };
        let steps = wanted.min(able).round().max(0.0);
        self.owed = (wanted - steps).clamp(-0.5, 0.5);
        let missed = if wanted > able + 0.5 { 1.0 } else { 0.0 };
        self.short += 0.03 * (missed - self.short);
        steps as usize
    }

    fn took(&mut self, steps: usize, seconds: f64) {
        if steps > 0 {
            blend(&mut self.step_s, seconds / steps as f64, 0.05);
        }
    }

    fn too_slow(&self) -> bool {
        self.short > 0.5
    }
}

/// Moves a running average towards a new value. The first value is taken as it is.
fn blend(average: &mut f64, value: f64, share: f64) {
    if *average == 0.0 {
        *average = value;
    } else {
        *average += share * (value - *average);
    }
}

fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Tree => "a tree",
        Kind::LightPole => "a light pole",
        Kind::PowerLine => "the power line",
    }
}

fn describe_wind(m_s: f64) -> &'static str {
    match m_s {
        ..0.3 => "calm",
        ..1.6 => "light air",
        ..3.4 => "light breeze",
        ..5.5 => "gentle breeze",
        _ => "too windy to launch safely",
    }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, setup: Setup) -> Self {
        let gpu = cc
            .wgpu_render_state
            .as_ref()
            .expect("needs the wgpu renderer");
        #[cfg(target_arch = "wasm32")]
        crate::web::tell_when_graphics_stop(&gpu.device);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|s| {
            s.spacing.slider_width = 150.0;
            s.spacing.item_spacing.y = 5.0;
        });
        let inputs = Inputs {
            controls: Controls {
                wind_speed_m_s: setup.wind_m_s,
                wind_heading_rad: heading_rad(setup.wind_from_deg),
                sunlight_w_m2: setup.sunlight_w_m2,
                auto_release: setup.auto_launch,
                steer: Steer::Unasked,
            },
            wind_from_deg: setup.wind_from_deg,
        };
        let next = setup.params;
        let stage = Stage::new(next.clone(), &inputs.controls, Camera::default());
        Self {
            timeline: Timeline::new(&stage, inputs),
            stage,
            needed_now_k: World::warmth_needed(&next),
            needed_next_k: World::warmth_needed(&next),
            next,
            inputs,
            speed: setup.speed,
            playing: true,
            scrubbing: false,
            keys_held: false,
            pace: Pace::default(),
            show_controls: None,
            show_path: true,
            path: None,
            path_for: None,
            scene: Arc::new(Mutex::new(Scene {
                renderer: Renderer::new(&gpu.device, &gpu.queue, gpu.target_format),
                shapes: Shapes::default(),
            })),
        }
    }

    fn restart(&mut self) {
        self.inputs.controls.steer = Steer::Unasked;
        self.path_for = None;
        let camera = self.stage.camera;
        self.stage = Stage::new(self.next.clone(), &self.inputs.controls, camera);
        self.timeline = Timeline::new(&self.stage, self.inputs);
        self.needed_now_k = self.needed_next_k;
        self.playing = true;
    }

    fn advance(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        if crate::web::stopped() {
            return;
        }
        let over = self.stage.world.readout().phase == Phase::Finished;
        if !self.playing || self.scrubbing || over {
            return; // nothing moves, so there is no need to draw it again and again
        }
        let elapsed_s = f64::from(ctx.input(|i| i.unstable_dt));
        let steps = self.pace.steps(elapsed_s, self.speed);
        let started = now_s();
        for _ in 0..steps {
            self.timeline.step(&mut self.stage, &mut self.inputs);
        }
        self.pace.took(steps, now_s() - started);
        ctx.request_repaint();
    }

    /// Runs the controls, and notes what was changed.
    fn panel(&mut self, ui: &mut egui::Ui) {
        let before = self.inputs;
        let started_at = self.timeline.now();
        self.show_panel(ui);
        if self.inputs != before && self.timeline.now() == started_at {
            self.timeline.change(self.inputs, false);
        }
    }

    /// A play button and a slider over the whole launch so far, along the bottom of the picture.
    fn timeline(&mut self, ui: &mut egui::Ui) {
        const CLOCK_WIDTH: f32 = 96.0;
        let seconds = |steps: u64| steps as f64 * FRAME_DT_S;
        ui.horizontal(|ui| {
            let button = egui::Button::new(if self.playing { "⏸" } else { "▶" });
            if ui
                .add_sized([26.0, 22.0], button)
                .on_hover_text("Pause or play")
                .clicked()
            {
                self.playing = !self.playing;
            }
            let (now, end) = (self.timeline.now(), self.timeline.end());
            ui.spacing_mut().slider_width =
                (ui.available_width() - CLOCK_WIDTH - ui.spacing().item_spacing.x).max(60.0);
            let mut wanted = now as f64;
            let slider = ui.add(
                egui::Slider::new(&mut wanted, 0.0..=(end.max(1)) as f64)
                    .show_value(false)
                    .trailing_fill(true),
            );
            self.scrubbing = slider.is_pointer_button_down_on() || slider.dragged();
            if slider.changed() {
                self.timeline
                    .go_to(wanted.round() as u64, &mut self.stage, &mut self.inputs);
            }
            let clock = |s: f64| format!("{}:{:02}", s as u64 / 60, s as u64 % 60);
            let text = format!("{} / {}", clock(seconds(now)), clock(seconds(end)));
            ui.label(RichText::new(text).monospace().color(Color32::WHITE));
        });
    }

    fn show_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.heading("Solar balloon launch");
            // On a narrow screen there is no room for the one on the picture.
            let right = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(right, |ui| {
                if ui.button("☰").on_hover_text("Hide the controls").clicked() {
                    self.show_controls = Some(false);
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .button(if self.playing {
                    "⏸ Pause"
                } else {
                    "▶ Play"
                })
                .clicked()
            {
                self.playing = !self.playing;
            }
            if ui.button("⟲ Start again").clicked() {
                self.restart();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Speed");
            for speed in limits::SPEEDS {
                ui.selectable_value(&mut self.speed, speed, format!("{speed:.0}×"));
            }
        });
        // Always takes up its line, so that the controls below stay where they are.
        ui.small(if self.pace.too_slow() {
            "This computer can't keep up with that speed."
        } else {
            " "
        });

        ui.separator();
        ui.strong("Weather");
        let sun = &mut self.inputs.controls.sunlight_w_m2;
        ui.label(format!("Sunlight: {}", describe_sun(*sun)));
        ui.add(
            egui::Slider::new(sun, limits::SUNLIGHT_W_M2)
                .step_by(10.0)
                .suffix(" W/m²"),
        );
        let wind = &mut self.inputs.controls.wind_speed_m_s;
        ui.label(format!(
            "Wind: {}, {:.0} mph",
            describe_wind(*wind),
            *wind * MPH_PER_M_S
        ));
        ui.label(format!("from the {}", compass(self.inputs.wind_from_deg)));
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                dial::gauge(ui, wind, MAX_WIND_M_S, "m/s");
                ui.add(
                    egui::DragValue::new(wind)
                        .range(limits::WIND_M_S)
                        .speed(0.05)
                        .fixed_decimals(1)
                        .suffix(" m/s"),
                );
            });
            ui.add_space(8.0);
            ui.vertical(|ui| {
                dial::compass(ui, &mut self.inputs.wind_from_deg);
                ui.add(
                    egui::DragValue::new(&mut self.inputs.wind_from_deg)
                        .range(limits::WIND_FROM_DEG)
                        .speed(1.0)
                        .fixed_decimals(0)
                        .suffix("°"),
                );
            });
        });
        self.inputs.controls.wind_heading_rad = heading_rad(self.inputs.wind_from_deg);

        ui.separator();
        self.release(ui);

        ui.separator();
        ui.strong("Measurements");
        self.measurements(ui);

        ui.separator();
        egui::CollapsingHeader::new("Balloon, payload and field")
            .default_open(false)
            .show(ui, |ui| self.settings(ui));
        egui::CollapsingHeader::new("View")
            .default_open(false)
            .show(ui, |ui| {
                ui.checkbox(&mut self.stage.camera.from_ground, "Watch from the ground");
                ui.small("Drag to look around. Scroll or pinch to zoom.");
            });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.weak(RichText::new(concat!("sunrise ", env!("CARGO_PKG_VERSION"))).small());
            // The full address, so that it also works in the window and in a downloaded copy.
            let about = RichText::new("About this simulator").small();
            ui.hyperlink_to(about, env!("CARGO_PKG_HOMEPAGE"));
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.weak(RichText::new("Made by ").small());
            ui.hyperlink_to(
                RichText::new("Eric Gottlieb").small(),
                "https://github.com/ejgottl",
            );
            ui.weak(RichText::new(" with AI models").small());
        });
        ui.add_space(8.0);
    }

    fn release(&mut self, ui: &mut egui::Ui) {
        self.predict();
        ui.checkbox(
            &mut self.inputs.controls.auto_release,
            "Launch when there is enough lift",
        );
        let r = self.stage.world.readout();
        let holding = matches!(r.phase, Phase::Heating | Phase::Launching);
        let text = if self.stage.world.can_launch(&self.inputs.controls) {
            "Launch now"
        } else {
            "Let go now"
        };
        if ui.add_enabled(holding, egui::Button::new(text)).clicked() {
            self.timeline.change(self.inputs, true);
            self.playing = true;
        }
        let filling = matches!(r.phase, Phase::Filling | Phase::Standing);
        let asked = self.stage.world.going_to(&self.inputs.controls).is_some();
        ui.label(if filling && asked {
            "Ray will walk to the ring once the balloon stands by itself."
        } else {
            "Click the grass to send Ray there with the balloon, or hold the arrow keys."
        });
        ui.checkbox(&mut self.show_path, "Show the predicted path");
        let text = self.prediction();
        // Always room for two lines, so that what is below stays where it is.
        ui.allocate_ui(egui::vec2(ui.available_width(), TWO_LINES), |ui| {
            ui.set_min_height(TWO_LINES);
            let color = match &self.path {
                Some(path) if path.hit.is_some() => Color32::from_rgb(255, 120, 95),
                Some(path) if path.is_close() || !path.gets_away => Color32::from_rgb(240, 175, 80),
                Some(_) => Color32::from_rgb(110, 205, 130),
                None => Color32::from_gray(160),
            };
            ui.label(RichText::new(text).color(color));
        });
    }

    /// Works out the predicted path again a few times a second, and whenever something was changed.
    fn predict(&mut self) {
        const EVERY: u64 = 12;
        let over = self.stage.world.readout().phase == Phase::Finished;
        let for_now = (self.timeline.now() / EVERY, self.inputs, over);
        if self.path_for != Some(for_now) {
            self.path_for = Some(for_now);
            self.path = self.stage.world.forecast(&self.inputs.controls);
        }
    }

    /// What the predicted path comes to, in two lines at most.
    fn prediction(&self) -> String {
        let Some(path) = &self.path else {
            return match self.stage.world.readout().phase {
                Phase::Finished => "The launch is over.".to_owned(),
                _ => "No launch is expected in this sunlight.".to_owned(),
            };
        };
        let from = self.stage.world.box_centre();
        match (path.hit, path.nearest) {
            (Some(hit), _) => format!(
                "Expected to hit {}, {:.0} m from here.",
                name(hit.kind),
                (hit.place - from).truncate().length()
            ),
            _ if let Some(kind) = path.stops => {
                format!("Ray has to stop before {}.", name(kind))
            }
            _ if !path.gets_away => "Not expected to climb away: too little lift.".to_owned(),
            (None, Some((kind, gap_m))) if path.is_close() => format!(
                "Might just clear everything: {:.0} m from {}.",
                gap_m,
                name(kind)
            ),
            (None, Some((kind, gap_m))) => format!(
                "Expected to clear everything. Closest: {:.0} m from {}.",
                gap_m,
                name(kind)
            ),
            (None, None) => "An open field, with nothing to hit.".to_owned(),
        }
    }

    fn measurements(&self, ui: &mut egui::Ui) {
        let r = self.stage.world.readout();
        let outside = self.stage.world.params().air_temperature_k;
        let fraction = (r.lift_kg / r.weight_kg).clamp(0.0, 1.5) as f32 / 1.5;
        let enough = r.lift_kg > r.weight_kg;
        ui.label(format!(
            "Lift {:.0} g of {:.0} g needed",
            (r.lift_kg * 1e3).max(0.0),
            r.weight_kg * 1e3
        ));
        let fill = if enough {
            Color32::from_rgb(70, 160, 90)
        } else {
            Color32::from_rgb(200, 130, 40)
        };
        let bar = ui.add(
            egui::ProgressBar::new(fraction)
                .fill(fill)
                .desired_width(240.0)
                .desired_height(12.0)
                .corner_radius(3),
        );
        // Mark where lift equals weight.
        let x = egui::lerp(bar.rect.x_range(), 1.0 / 1.5);
        ui.painter().vline(
            x,
            bar.rect.y_range(),
            egui::Stroke::new(2.0, Color32::WHITE),
        );
        egui::Grid::new("measurements")
            .num_columns(2)
            .spacing([14.0, 3.0])
            .show(ui, |ui| {
                let mut row = |name: &str, value: String| {
                    ui.label(name);
                    ui.label(RichText::new(value).monospace());
                    ui.end_row();
                };
                let clock = r.time_s as u64;
                row("Time", format!("{}:{:02}", clock / 60, clock % 60));
                row("Air outside", format!("{:.1} °C", outside - 273.15));
                row("Air inside", format!("{:.1} °C", r.air_inside_k - 273.15));
                row("Balloon film", format!("{:.1} °C", r.film_k - 273.15));
                row(
                    "Fullness",
                    format!("{:.0} %", 100.0 * r.warm_m3 / r.full_volume_m3),
                );
                row("Warm air", format!("{:.1} m³", r.warm_m3));
                row("Box height", format!("{:.1} m", r.box_height_m));
                row("Climbing", format!("{:.1} m/s", r.climb_m_s));
            });
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.small("The starting size and weights are a real school balloon's.");
        let before = self.next.clone();
        ui.checkbox(&mut self.next.trees, "Trees");
        ui.checkbox(&mut self.next.light_poles, "Light poles");
        ui.checkbox(&mut self.next.power_line, "Power line");
        ui.checkbox(
            &mut self.next.at_upwind_end,
            "Fill at the upwind end of the field",
        );
        ui.label("Balloon diameter");
        ui.add(
            egui::Slider::new(&mut self.next.diameter_m, limits::DIAMETER_M)
                .step_by(0.1)
                .fixed_decimals(1)
                .suffix(" m"),
        );
        ui.label("Box with instruments");
        let mut grams = self.next.payload_mass_kg * 1e3;
        let moved = ui.add(
            egui::Slider::new(&mut grams, limits::PAYLOAD_G)
                .logarithmic(true)
                .step_by(10.0)
                .suffix(" g"),
        );
        if moved.changed() {
            self.next.payload_mass_kg = grams / 1e3;
        }
        ui.label("Balloon film with its charcoal");
        let mut film = self.next.film_mass_kg_m2 * 1e3;
        let moved = ui.add(
            egui::Slider::new(&mut film, limits::FILM_G_M2)
                .step_by(0.1)
                .fixed_decimals(1)
                .suffix(" g/m²"),
        );
        if moved.changed() {
            self.next.film_mass_kg_m2 = film / 1e3;
        }
        ui.label("Light that passes through each layer of film");
        let mut passed = self.next.film_light_passed * 100.0;
        let moved = ui.add(
            egui::Slider::new(&mut passed, limits::LIGHT_PASSED_PERCENT)
                .step_by(1.0)
                .suffix(" %"),
        );
        if moved.changed() {
            self.next.film_light_passed = passed / 100.0;
        }
        ui.label("Air temperature outside");
        let mut celsius = self.next.air_temperature_k - 273.15;
        let moved = ui.add(
            egui::Slider::new(&mut celsius, limits::AIR_C)
                .step_by(1.0)
                .suffix(" °C"),
        );
        if moved.changed() {
            self.next.air_temperature_k = celsius + 273.15;
        }
        if self.next != before {
            self.needed_next_k = World::warmth_needed(&self.next);
        }
        ui.label(match self.needed_next_k {
            Some(k) => {
                format!("To fly, the air inside must get about {k:.0} °C warmer than outside.")
            }
            None => "This balloon is too heavy to fly.".to_owned(),
        });
        if self.next != *self.stage.world.params() && ui.button("Start again with these").clicked()
        {
            self.restart();
        }
    }

    /// Title and explanation of what is happening now.
    fn story(&self, r: &Readout) -> (&'static str, String) {
        match r.phase {
            Phase::Filling if self.stage.world.filled() => (
                "1. Filling",
                "There is enough air inside. Ray holds the open end up until that air is warm enough to carry the film. In weak sunlight, it may never be.".to_owned(),
            ),
            Phase::Filling if !self.stage.world.fan_runs(&self.inputs.controls) => (
                "1. Filling",
                "Ray holds the open end into the wind. It blows hard enough to fill the balloon without a fan.".to_owned(),
            ),
            Phase::Filling => (
                "1. Filling",
                "Ray holds the open end up to a fan, which blows air in through the hoop. Any wind helps.".to_owned(),
            ),
            Phase::Standing => (
                "2. Standing it up",
                "The bottom stays open, but warm air rises, so it stays in. Ray holds the balloon by a loop of cord."
                    .to_owned(),
            ),
            Phase::Heating => {
                let now = r.air_inside_k - self.stage.world.params().air_temperature_k;
                let coming = self.stage.world.warmth_coming(&self.inputs.controls);
                let needed = self.stage.world.warmth_needed_now();
                let too_low = self.stage.world.too_low_to_walk();
                let windy = self.inputs.controls.wind_speed_m_s > 2.2; // measured, in full sun
                let text = match needed {
                    _ if let Some(kind) = self.stage.world.stopped_for(&self.inputs.controls) => format!(
                        "Ray stopped, because the balloon was heading for {}. Click open grass away from it to walk the balloon back there, or try again with less wind.",
                        name(kind)
                    ),
                    Some(needed) if too_low && coming >= needed && windy => {
                        "Ray waits for the balloon to rise, or its film would drag over the grass. In this much wind it may never rise enough. Press “Launch now” once there is enough lift, to go from here.".to_owned()
                    }
                    Some(needed) if too_low && coming >= needed => {
                        "Ray waits for the balloon to rise before walking it there, or its film would drag over the grass. It rises as it warms.".to_owned()
                    }
                    _ if self.stage.world.box_carried() && self.inputs.controls.steer != Steer::Unasked => {
                        "Ray walks the balloon where you asked, slowly, so that the wind doesn't push it down to the grass.".to_owned()
                    }
                    _ if self.stage.world.box_carried() => {
                        "The balloon stands by itself. Ray walks it upwind, to have room to go along with it at the launch.".to_owned()
                    }
                    _ if r.lift_kg > r.weight_kg && !self.inputs.controls.auto_release => {
                        "The balloon pulls on the cord hard enough to carry the box. Ray holds on until you press “Launch now”.".to_owned()
                    }
                    _ if r.lift_kg > r.weight_kg => {
                        "The balloon pulls on the cord hard enough to carry the box. Ray waits until it can lift a little more.".to_owned()
                    }
                    Some(needed) if coming < needed => format!(
                        "The air inside is {now:.0} °C warmer than outside. It needs {needed:.0} °C to fly, but this sun and wind will only give about {:.0} °C.",
                        coming.max(0.0)
                    ),
                    Some(needed) => format!(
                        "Sunlight on the dark film warms the air inside. It expands, and some leaves through the open bottom. It is {now:.0} °C warmer than outside, and needs {needed:.0} °C to fly."
                    ),
                    None if self.needed_now_k.is_some() => {
                        "Too much air has left the balloon for it to fly. Press “Start again” for another try.".to_owned()
                    }
                    None => "This balloon is too heavy to fly.".to_owned(),
                };
                ("3. Warming in the sun", text)
            }
            Phase::Launching if r.lift_kg < r.weight_kg => (
                "4. Launch",
                "The balloon has lost some of its lift. Ray waits for it to warm up again.".to_owned(),
            ),
            Phase::Launching if self.inputs.controls.wind_speed_m_s < 0.2 => (
                "4. Launch",
                "Ray lets the cord out, to see that the balloon pulls on the box, and then lets go.".to_owned(),
            ),
            Phase::Launching => (
                "4. Launch",
                "Ray moves with the wind, so the balloon feels less of it and rises overhead. Then Ray lets the cord out, to see that it pulls on the box. You can still steer.".to_owned(),
            ),
            Phase::Released if r.box_height_m < 0.2 && r.lift_kg < r.weight_kg => (
                "4. Let go",
                "There is not enough lift, so the box stays on the ground.".to_owned(),
            ),
            Phase::Released => (
                "4. Launch!",
                "The balloon picks up the box. Ray walks along, then drops one end of the cord, and it runs out.".to_owned(),
            ),
            Phase::Finished if let Some(hit) = self.stage.world.hit() => {
                let what = match hit.kind {
                    Kind::PowerLine => "The balloon is caught in the power line. Keep well away, and call the power company. Press “Start again” for another try.",
                    Kind::Tree => "The balloon is caught in a tree. More lift, less wind or a start further upwind would have helped. Press “Start again” for another try.",
                    Kind::LightPole => "The balloon is caught on a light pole. More lift, less wind or a start further upwind would have helped. Press “Start again” for another try.",
                };
                ("Caught!", what.to_owned())
            }
            Phase::Finished => (
                "Launch complete",
                format!(
                    "The box is {FINISH_HEIGHT_M:.0} m up. Press Start again for another launch."
                ),
            ),
        }
    }

    /// Notes where Ray was asked to go.
    fn steer(&mut self, steer: Steer) {
        if self.inputs.controls.steer != steer {
            self.inputs.controls.steer = steer;
            self.timeline.change(self.inputs, false);
        }
    }

    /// Walks Ray while arrow keys are held, and stops when they are let go, or go to something else, such as
    /// a number that is typed. Only then, so that playing the launch again is left alone.
    fn steer_with_keys(&mut self, ui: &egui::Ui) {
        use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
        let phase = self.stage.world.readout().phase;
        if self.scrubbing {
            return;
        }
        let walks = matches!(phase, Phase::Heating | Phase::Launching);
        let can = walks && ui.memory(|m| m.focused().is_none());
        let way = ui.input(|i| {
            let held = |key| f64::from(u8::from(can && i.key_down(key)));
            self.stage.over_grass(
                held(ArrowRight) - held(ArrowLeft),
                held(ArrowUp) - held(ArrowDown),
            )
        });
        let held = way != DVec2::ZERO;
        let replaying = self.timeline.now() < self.timeline.end();
        if held || self.keys_held && walks && !replaying {
            self.steer(Steer::Way(way));
        }
        self.keys_held = held;
    }

    fn field(&mut self, ui: &mut egui::Ui) {
        let sense = egui::Sense::click_and_drag();
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), sense);
        // Along the bottom, like a video player's.
        let bar = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 12.0, rect.bottom() - 50.0),
            egui::pos2(rect.right() - 12.0, rect.bottom() - 12.0),
        );
        let camera = &mut self.stage.camera;
        let from = ui.input(|i| i.pointer.press_origin());
        let drag = if from.is_some_and(|p| bar.contains(p)) {
            egui::Vec2::ZERO // that is for the timeline
        } else {
            response.drag_delta()
        };
        camera.yaw_rad -= f64::from(drag.x) * 0.006;
        camera.pitch_rad = (camera.pitch_rad + f64::from(drag.y) * 0.005).clamp(-0.6, 1.45);
        if response.hovered() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let zoom = f64::from((-scroll * 0.0015).exp() / pinch);
            camera.distance_m = (camera.distance_m * zoom).clamp(2.0, 60.0);
        }

        self.steer_with_keys(ui);
        self.predict();
        let size = picture_size(rect.size() * ui.ctx().pixels_per_point());
        let view = self.stage.draw(
            &self.inputs.controls,
            self.path.as_ref().filter(|_| self.show_path),
            &mut self.scene.lock().expect("drawing failed earlier").shapes,
        );
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            rect,
            Draw {
                scene: self.scene.clone(),
                view,
                size,
            },
        ));
        let clicked = response
            .interact_pointer_pos()
            .filter(|p| response.clicked() && self.stage.world.on_cord() && !bar.contains(*p));
        if let Some(p) = clicked {
            let (right, up) = (
                2.0 * (p.x - rect.left()) / rect.width() - 1.0,
                1.0 - 2.0 * (p.y - rect.top()) / rect.height(),
            );
            let grass = self.stage.grass_at(&view, right, up, rect.aspect_ratio());
            if let Some(place) = grass {
                self.steer(Steer::To(place));
            }
        }

        let controls_shown = self.show_controls.unwrap_or(true);
        if rect.width() < STORY_MIN_WIDTH && (controls_shown || rect.width() < 100.0) {
            self.scrubbing = false;
            return; // the controls take up almost the whole screen
        }
        let r = self.stage.world.readout();
        let (title, text) = self.story(&r);
        let width = (rect.width() - 40.0).min(460.0);
        let area =
            egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 12.0), egui::vec2(width, 0.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(150))
                .corner_radius(6)
                .inner_margin(10)
                .show(ui, |ui| {
                    // Room for three lines, so the box does not change size with every number.
                    ui.set_min_size(egui::vec2(width - 20.0, STORY_HEIGHT));
                    ui.horizontal(|ui| {
                        let shown = self.show_controls.unwrap_or(true);
                        if ui
                            .button("☰")
                            .on_hover_text("Show or hide the controls")
                            .clicked()
                        {
                            self.show_controls = Some(!shown);
                        }
                        ui.label(RichText::new(title).heading().color(Color32::WHITE));
                    });
                    ui.label(RichText::new(text).color(Color32::from_gray(230)));
                });
        });

        ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(150))
                .corner_radius(6)
                .inner_margin(8)
                .show(ui, |ui| self.timeline(ui));
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let width = ui.available_width();
        let shown = *self.show_controls.get_or_insert(width >= NARROW);
        self.advance(ui.ctx());
        if shown {
            egui::Panel::left("controls")
                .resizable(false)
                .exact_size(280.0)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.panel(ui));
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.field(ui));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steps per picture after a second to settle, with pictures 1/60 s apart, give or take 20 %.
    fn steps(speed: f64, step_s: f64) -> (Vec<usize>, Pace) {
        let mut pace = Pace::default();
        let mut taken = Vec::new();
        for i in 0..600 {
            let wobble = 1.0 + 0.2 * (f64::from(i) * 2.4).sin();
            let n = pace.steps(wobble / 60.0, speed);
            pace.took(n, n as f64 * step_s * wobble);
            taken.push(n);
        }
        (taken.split_off(60), pace)
    }

    #[test]
    fn uneven_pictures_do_not_make_the_launch_jerk() {
        for speed in [1.0, 2.0, 4.0, 8.0] {
            let (taken, pace) = steps(speed, 0.0005);
            assert!(!pace.too_slow());
            let spread = taken.iter().max().unwrap() - taken.iter().min().unwrap();
            assert!(spread <= 1, "at {speed}x: {taken:?}");
            let average = taken.iter().sum::<usize>() as f64 / taken.len() as f64;
            assert!(
                (average / speed - 1.0).abs() < 0.01,
                "at {speed}x: {average}"
            );
        }
    }

    #[test]
    fn a_very_large_screen_keeps_the_picture_in_shape() {
        assert_eq!(picture_size(egui::vec2(1280.0, 720.0)), [1280, 720]);
        assert_eq!(picture_size(egui::vec2(5120.0, 2880.0)), [4096, 2304]);
        assert_eq!(picture_size(egui::vec2(0.0, 500.0)), [1, 500]);
    }

    #[test]
    fn a_slow_computer_runs_slower_but_evenly() {
        // 14 ms are enough for 5 steps of 2.8 ms, not 8.
        let (taken, pace) = steps(8.0, 0.0028);
        assert!(pace.too_slow());
        let spread = taken.iter().max().unwrap() - taken.iter().min().unwrap();
        assert!(spread <= 1 && taken[0] >= 4, "{taken:?}");
    }
}
