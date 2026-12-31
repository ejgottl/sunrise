//! The window: controls on the left, the field on the right.

use crate::renderer::{Renderer, View};
use crate::shapes::Shapes;
use crate::stage::{Camera, Stage};
use eframe::egui::{self, Color32, RichText};
use eframe::{egui_wgpu, wgpu};
use std::sync::{Arc, Mutex};
use sunrise_sim::{Controls, FRAME_DT_S, Params, Phase, Readout, World, world::FINISH_HEIGHT_M};

/// Longest time to spend on physics per picture. Beyond this the launch runs slower than asked.
const PHYSICS_BUDGET_S: f64 = 0.014;
const MPH_PER_M_S: f64 = 2.236_936;
/// Narrower than this, the controls start out hidden.
const NARROW: f32 = 700.0;

pub struct App {
    stage: Stage,
    controls: Controls,
    /// Settings for the next launch.
    next: Params,
    /// Warmth needed to fly by this launch, and by the next one.
    needed_now_k: Option<f64>,
    needed_next_k: Option<f64>,
    wind_from_deg: f64,
    speed: f64,
    playing: bool,
    /// Simulated time still to be caught up on.
    behind_s: f64,
    too_slow: bool,
    show_controls: Option<bool>,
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
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let gpu = cc
            .wgpu_render_state
            .as_ref()
            .expect("needs the wgpu renderer");
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|s| {
            s.spacing.slider_width = 150.0;
            s.spacing.item_spacing.y = 5.0;
        });
        let wind_from_deg = 270.0;
        let controls = Controls {
            wind_speed_m_s: 1.0,
            wind_heading_rad: heading_rad(wind_from_deg),
            sunlight_w_m2: 1000.0,
            auto_release: true,
        };
        let next = Params::assumed_launch();
        Self {
            stage: Stage::new(next.clone(), &controls, Camera::default()),
            needed_now_k: World::warmth_needed(&next),
            needed_next_k: World::warmth_needed(&next),
            next,
            controls,
            wind_from_deg,
            speed: 1.0,
            playing: true,
            behind_s: 0.0,
            too_slow: false,
            show_controls: None,
            scene: Arc::new(Mutex::new(Scene {
                renderer: Renderer::new(&gpu.device, gpu.target_format),
                shapes: Shapes::default(),
            })),
        }
    }

    fn restart(&mut self) {
        let camera = self.stage.camera;
        self.stage = Stage::new(self.next.clone(), &self.controls, camera);
        self.needed_now_k = self.needed_next_k;
        self.behind_s = 0.0;
        self.playing = true;
    }

    fn advance(&mut self, ctx: &egui::Context) {
        if !self.playing {
            return;
        }
        // Ignore long pauses, such as a hidden browser tab.
        let elapsed = f64::from(ctx.input(|i| i.unstable_dt)).min(0.1);
        self.behind_s += elapsed * self.speed;
        let started = now_s();
        self.too_slow = false;
        while self.behind_s >= FRAME_DT_S {
            if now_s() - started > PHYSICS_BUDGET_S {
                self.behind_s = 0.0;
                self.too_slow = true;
                break;
            }
            self.stage.step(&self.controls);
            self.behind_s -= FRAME_DT_S;
        }
        ctx.request_repaint();
    }

    fn panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.heading("Solar balloon launch");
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
            for speed in [1.0, 2.0, 4.0, 8.0] {
                ui.selectable_value(&mut self.speed, speed, format!("{speed:.0}×"));
            }
        });
        if self.too_slow {
            ui.small("This computer can't keep up with that speed.");
        }

        ui.separator();
        ui.strong("Weather");
        let sun = &mut self.controls.sunlight_w_m2;
        ui.label(format!("Sunlight: {}", describe_sun(*sun)));
        ui.add(
            egui::Slider::new(sun, 0.0..=1100.0)
                .step_by(10.0)
                .suffix(" W/m²"),
        );
        let wind = &mut self.controls.wind_speed_m_s;
        ui.label(format!(
            "Wind: {}, {:.0} mph",
            describe_wind(*wind),
            *wind * MPH_PER_M_S
        ));
        ui.add(
            egui::Slider::new(wind, 0.0..=8.0)
                .step_by(0.1)
                .fixed_decimals(1)
                .suffix(" m/s"),
        );
        ui.label(format!("Wind from the {}", compass(self.wind_from_deg)));
        ui.add(
            egui::Slider::new(&mut self.wind_from_deg, 0.0..=359.0)
                .step_by(1.0)
                .suffix("°"),
        );
        self.controls.wind_heading_rad = heading_rad(self.wind_from_deg);

        ui.separator();
        self.release(ui);

        ui.separator();
        ui.strong("Measurements");
        self.measurements(ui);

        ui.separator();
        egui::CollapsingHeader::new("Balloon and payload")
            .default_open(false)
            .show(ui, |ui| self.settings(ui));
        egui::CollapsingHeader::new("View")
            .default_open(false)
            .show(ui, |ui| {
                ui.checkbox(&mut self.stage.camera.from_ground, "Watch from the ground");
                ui.small("Drag to look around. Scroll or pinch to zoom.");
            });
        ui.add_space(8.0);
    }

    fn release(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(
            &mut self.controls.auto_release,
            "Let go when there is enough lift",
        );
        let holding = self.stage.world.readout().phase == Phase::Heating;
        if ui
            .add_enabled(holding, egui::Button::new("Let go now"))
            .clicked()
        {
            self.stage.world.release();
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
                    format!("{:.0} %", 100.0 * r.volume_m3 / r.full_volume_m3),
                );
                row("Volume", format!("{:.1} m³", r.volume_m3));
                row("Box height", format!("{:.1} m", r.box_height_m));
                row("Climbing", format!("{:.1} m/s", r.climb_m_s));
            });
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.small("The starting size and weights are a real school balloon's.");
        let before = self.next.clone();
        ui.label("Balloon diameter");
        ui.add(
            egui::Slider::new(&mut self.next.diameter_m, 1.5..=8.0)
                .step_by(0.1)
                .fixed_decimals(1)
                .suffix(" m"),
        );
        ui.label("Box with instruments");
        let mut grams = self.next.payload_mass_kg * 1e3;
        ui.add(
            egui::Slider::new(&mut grams, 50.0..=5000.0)
                .logarithmic(true)
                .step_by(10.0)
                .suffix(" g"),
        );
        self.next.payload_mass_kg = grams / 1e3;
        ui.label("Balloon film");
        let mut film = self.next.film_mass_kg_m2 * 1e3;
        ui.add(
            egui::Slider::new(&mut film, 5.0..=30.0)
                .step_by(0.1)
                .fixed_decimals(1)
                .suffix(" g/m²"),
        );
        self.next.film_mass_kg_m2 = film / 1e3;
        ui.label("Air temperature outside");
        let mut celsius = self.next.air_temperature_k - 273.15;
        ui.add(
            egui::Slider::new(&mut celsius, -10.0..=35.0)
                .step_by(1.0)
                .suffix(" °C"),
        );
        self.next.air_temperature_k = celsius + 273.15;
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
            Phase::Filling => (
                "1. Filling",
                "Air is scooped in by hand through the hoop at the open end.".to_owned(),
            ),
            Phase::Standing => (
                "2. Standing it up",
                "The hoop is set down. The bottom stays open, but warm air rises, so it stays in."
                    .to_owned(),
            ),
            Phase::Heating => {
                let now = r.air_inside_k - self.stage.world.params().air_temperature_k;
                let coming = self.stage.world.warmth_coming(&self.controls);
                let text = match self.needed_now_k {
                    _ if r.lift_kg > r.weight_kg => {
                        "There is enough lift to carry the box.".to_owned()
                    }
                    Some(needed) if coming < needed => format!(
                        "The air inside is {now:.0} °C warmer than outside. It needs {needed:.0} °C to fly, but this sun and wind will only give about {:.0} °C.",
                        coming.max(0.0)
                    ),
                    Some(needed) => format!(
                        "Sunlight on the dark film warms the air inside. It expands, and some leaves through the open bottom. It is {now:.0} °C warmer than outside, and needs {needed:.0} °C to fly."
                    ),
                    None => "This balloon is too heavy to fly.".to_owned(),
                };
                ("3. Warming in the sun", text)
            }
            Phase::Released if r.box_height_m < 0.2 && r.lift_kg < r.weight_kg => (
                "4. Let go",
                "There is not enough lift, so the box stays on the grass.".to_owned(),
            ),
            Phase::Released => (
                "4. Launch!",
                "Warm air is lighter than cold air, so the balloon floats up.".to_owned(),
            ),
            Phase::Finished => (
                "Launch complete",
                format!(
                    "The box is {FINISH_HEIGHT_M:.0} m up. Press Start again for another launch."
                ),
            ),
        }
    }

    fn field(&mut self, ui: &mut egui::Ui) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::drag());
        let camera = &mut self.stage.camera;
        let drag = response.drag_delta();
        camera.yaw_rad -= f64::from(drag.x) * 0.006;
        camera.pitch_rad = (camera.pitch_rad + f64::from(drag.y) * 0.005).clamp(-0.6, 1.45);
        if response.hovered() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let zoom = f64::from((-scroll * 0.0015).exp() / pinch);
            camera.distance_m = (camera.distance_m * zoom).clamp(2.0, 60.0);
        }

        let pixels = ui.ctx().pixels_per_point();
        let limit = 4096.0;
        let size =
            [rect.width(), rect.height()].map(|v| (v * pixels).round().clamp(1.0, limit) as u32);
        let view = self.stage.draw(
            &self.controls,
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
