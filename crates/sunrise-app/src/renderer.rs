//! Draws the scene into its own picture, which is then copied into the window.
//!
//! Drawing to a separate picture gives smooth edges and shadows that work the same in the native
//! window, in WebGPU and in WebGL.

use crate::scenery;
use crate::shapes::{FLOATS_PER_VERTEX, Shapes};
use eframe::wgpu;
use glam::{
    Mat4, Vec3,
    camera::rh::{proj::directx as projection, view as camera_view},
};

const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
const SHADOW_SIZE: u32 = 2048;
/// Half the width of the square that the fixed things cast shadows in.
const FIELD_SHADOW_HALF_M: f32 = 82.0;
const GLOBAL_FLOATS: usize = 4 * 16 + 6 * 4;
const BLADES: u32 = if cfg!(target_arch = "wasm32") {
    90_000
} else {
    160_000
};
/// The simulated ground is where things rest: on top of the grass. The soil is drawn below it.
const GRASS_DEPTH_M: f64 = 0.05;

/// Everything about one picture except the triangles.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Camera position relative to the scene origin.
    pub eye: Vec3,
    pub look_at: Vec3,
    pub towards_sun: Vec3,
    /// From 0 to 1.
    pub brightness: f32,
    pub wind: Vec3,
    pub time_s: f32,
    /// Centre and radius of what casts shadows, relative to the scene origin.
    pub shadow_centre: Vec3,
    pub shadow_radius: f32,
    /// Fraction of light that passes through one layer of film.
    pub film_passes: f32,
    /// Where no grass shows: the middle of the tarp relative to the scene origin, and the vector
    /// from there to the middle of one side.
    pub tarp_centre: Vec3,
    pub tarp_half: Vec3,
    /// Whether to draw the trees, the light poles and the power line.
    pub scenery: [bool; 3],
}

impl View {
    /// Which way is up in the picture. Looking straight up or down, that cannot be the sky.
    fn up(&self) -> Vec3 {
        let ahead = (self.look_at - self.eye).normalize_or(Vec3::X);
        if ahead.z.abs() > 0.9999 {
            Vec3::Y
        } else {
            Vec3::Z
        }
    }

    fn view_proj(&self, aspect: f32) -> Mat4 {
        // Keep at least this much in view sideways too, for tall phone screens.
        let fov_y = if aspect < 1.0 {
            2.0 * ((22.5f32.to_radians()).tan() / aspect).atan()
        } else {
            45f32.to_radians()
        };
        projection::perspective(fov_y, aspect, 0.05, 6000.0)
            * camera_view::look_at_mat4(self.eye, self.look_at, self.up())
    }

    /// What is seen at a place in the picture, from -1 to 1 rightwards and upwards: a direction from the
    /// eye.
    pub fn towards(&self, right: f32, up: f32, aspect: f32) -> Vec3 {
        let there = self.view_proj(aspect).inverse();
        let there = there.project_point3(Vec3::new(right, up, 0.5));
        (there - self.eye).normalize_or(Vec3::X)
    }
}

pub struct Renderer {
    globals: wgpu::Buffer,
    globals_group: wgpu::BindGroup,
    shadow_group: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    sky: wgpu::RenderPipeline,
    ground: wgpu::RenderPipeline,
    blades: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    /// The far and the near side of the see-through film.
    film: [wgpu::RenderPipeline; 2],
    scenery: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    field_shadow: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    copy_layout: wgpu::BindGroupLayout,
    copy_sampler: wgpu::Sampler,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    path_start: u32,
    /// What stands still, in world coordinates.
    field_vertices: wgpu::Buffer,
    field_indices: wgpu::Buffer,
    /// Where the indices of each kind end, in the order of [`View::scenery`].
    field_ends: [u32; 3],
    field_shadow_view: wgpu::TextureView,
    /// What its shadows were drawn for: where the sun was, and what was there.
    field_shadow_for: Option<(Vec3, [bool; 3])>,
    /// Which of the indices are film.
    film_indices: std::ops::Range<u32>,
    picture: Option<Picture>,
}

struct Picture {
    size: [u32; 2],
    smooth: wgpu::TextureView,
    depth: wgpu::TextureView,
    result: wgpu::Texture,
    result_view: wgpu::TextureView,
    copy_group: wgpu::BindGroup,
}

impl Drop for Picture {
    /// Browsers free textures only now and then. Resizing the window makes many large ones.
    fn drop(&mut self) {
        self.smooth.texture().destroy();
        self.depth.texture().destroy();
        self.result.destroy();
    }
}

fn to_bytes<const N: usize>(values: impl Iterator<Item = [u8; N]>) -> Vec<u8> {
    values.flatten().collect()
}

fn texture(
    device: &wgpu::Device,
    label: &str,
    [width, height]: [u32; 2],
    samples: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: usize,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Renderer {
    /// `window_format` is the format of whatever [`Self::copy_to`] draws into.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        window_format: wgpu::TextureFormat,
    ) -> Self {
        let (field, field_ends) = scenery::build();
        let vertices = to_bytes(field.vertices.iter().map(|v| v.to_ne_bytes()));
        let indices = to_bytes(field.indices.iter().map(|v| v.to_ne_bytes()));
        let [field_vertices, field_indices] = [
            (&vertices, wgpu::BufferUsages::VERTEX),
            (&indices, wgpu::BufferUsages::INDEX),
        ]
        .map(|(bytes, usage)| {
            let gpu = buffer(device, "field", bytes.len(), usage);
            queue.write_buffer(&gpu, 0, bytes);
            gpu
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene"),
            source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
        });
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let picture_type = |sample_type| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let globals_layout = layout(
            "globals",
            &[entry(
                0,
                both,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            )],
        );
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let shadow_layout = layout(
            "shadow",
            &[
                entry(0, fragment, picture_type(wgpu::TextureSampleType::Depth)),
                entry(
                    1,
                    fragment,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                ),
                entry(2, fragment, picture_type(wgpu::TextureSampleType::Depth)),
            ],
        );
        let copy_layout = layout(
            "copy",
            &[
                entry(
                    0,
                    fragment,
                    picture_type(wgpu::TextureSampleType::Float { filterable: true }),
                ),
                entry(
                    1,
                    fragment,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        );

        let globals = buffer(
            device,
            "globals",
            GLOBAL_FLOATS * 4,
            wgpu::BufferUsages::UNIFORM,
        );
        let globals_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let [shadow_view, field_shadow_view] = ["shadow map", "field shadow map"].map(|label| {
            let usage =
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
            texture(device, label, [SHADOW_SIZE; 2], 1, DEPTH_FORMAT, usage)
                .create_view(&Default::default())
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let shadow_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow"),
            layout: &shadow_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&field_shadow_view),
                },
            ],
        });

        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
        let solid_vertices = [Some(wgpu::VertexBufferLayout {
            array_stride: FLOATS_PER_VERTEX as u64 * 4,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        })];
        struct Kind<'a> {
            label: &'a str,
            groups: &'a [Option<&'a wgpu::BindGroupLayout>],
            vertex: &'a str,
            fragment: Option<(&'a str, wgpu::TextureFormat)>,
            solid: bool,
            topology: wgpu::PrimitiveTopology,
            /// Whether to write depth and how to compare it, or `None` without a depth buffer.
            depth: Option<(bool, wgpu::CompareFunction)>,
            samples: u32,
            /// Draw only the side facing away from this, and let what is behind shine through.
            see_through: Option<wgpu::Face>,
        }
        let pipeline = |k: Kind<'_>| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(k.label),
                bind_group_layouts: k.groups,
                immediate_size: 0,
            });
            let targets = k.fragment.map(|(_, format)| {
                [Some(wgpu::ColorTargetState {
                    format,
                    blend: k.see_through.map(|_| wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })]
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(k.label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(k.vertex),
                    buffers: if k.solid { &solid_vertices } else { &[] },
                    compilation_options: Default::default(),
                },
                fragment: k
                    .fragment
                    .zip(targets.as_ref())
                    .map(|((entry, _), targets)| wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(entry),
                        targets,
                        compilation_options: Default::default(),
                    }),
                primitive: wgpu::PrimitiveState {
                    topology: k.topology,
                    cull_mode: k.see_through,
                    ..Default::default()
                },
                depth_stencil: k.depth.map(|(write, compare)| wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: k.samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
        use wgpu::{CompareFunction as Compare, PrimitiveTopology as Topology};
        let scene = |label, vertex, fragment, solid, topology, depth| {
            pipeline(Kind {
                label,
                groups: &[Some(&globals_layout), Some(&shadow_layout)],
                vertex,
                fragment: Some((fragment, PICTURE_FORMAT)),
                solid,
                topology,
                depth: Some(depth),
                samples: SAMPLES,
                see_through: None,
            })
        };
        // Film does not hide film, so it writes no depth.
        let film = |hidden| {
            pipeline(Kind {
                label: "film",
                groups: &[Some(&globals_layout), Some(&shadow_layout)],
                vertex: "vs_solid",
                fragment: Some(("fs_film", PICTURE_FORMAT)),
                solid: true,
                topology: Topology::TriangleList,
                depth: Some((false, Compare::Less)),
                samples: SAMPLES,
                see_through: Some(hidden),
            })
        };
        let list = Topology::TriangleList;
        let shadow = |label, vertex| {
            pipeline(Kind {
                label,
                groups: &[Some(&globals_layout)],
                vertex,
                fragment: None,
                solid: true,
                topology: list,
                depth: Some((true, Compare::Less)),
                samples: 1,
                see_through: None,
            })
        };
        Self {
            scenery: scene(
                "scenery",
                "vs_scenery",
                "fs_scenery",
                true,
                list,
                (true, Compare::Less),
            ),
            sky: scene(
                "sky",
                "vs_sky",
                "fs_sky",
                false,
                list,
                (false, Compare::Always),
            ),
            ground: scene(
                "ground",
                "vs_ground",
                "fs_ground",
                false,
                list,
                (true, Compare::Less),
            ),
            blades: scene(
                "blades",
                "vs_blade",
                "fs_blade",
                false,
                Topology::TriangleStrip,
                (true, Compare::Less),
            ),
            solid: scene(
                "solid",
                "vs_solid",
                "fs_solid",
                true,
                list,
                (true, Compare::Less),
            ),
            film: [film(wgpu::Face::Front), film(wgpu::Face::Back)],
            shadow: shadow("shadow", "vs_shadow"),
            field_shadow: shadow("field shadow", "vs_field_shadow"),
            copy: pipeline(Kind {
                label: "copy",
                groups: &[Some(&copy_layout)],
                vertex: "vs_copy",
                fragment: Some(("fs_copy", window_format)),
                solid: false,
                topology: list,
                depth: None,
                samples: 1,
                see_through: None,
            }),
            copy_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            vertices: buffer(device, "vertices", 1 << 18, wgpu::BufferUsages::VERTEX),
            indices: buffer(device, "indices", 1 << 17, wgpu::BufferUsages::INDEX),
            index_count: 0,
            path_start: 0,
            field_vertices,
            field_indices,
            field_ends,
            field_shadow_view,
            field_shadow_for: None,
            film_indices: 0..0,
            picture: None,
            globals,
            globals_group,
            shadow_group,
            shadow_view,
            copy_layout,
        }
    }

    fn fit_picture(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.picture.as_ref().is_some_and(|p| p.size == size) {
            return;
        }
        self.picture = None; // frees the old one first
        let target = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let view = |t: wgpu::Texture| t.create_view(&Default::default());
        let result = texture(
            device,
            "picture",
            size,
            1,
            PICTURE_FORMAT,
            target | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        );
        let result_view = result.create_view(&Default::default());
        let copy_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("copy"),
            layout: &self.copy_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&result_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.copy_sampler),
                },
            ],
        });
        self.picture = Some(Picture {
            size,
            smooth: view(texture(
                device,
                "smooth",
                size,
                SAMPLES,
                PICTURE_FORMAT,
                target,
            )),
            depth: view(texture(
                device,
                "depth",
                size,
                SAMPLES,
                DEPTH_FORMAT,
                target,
            )),
            result,
            result_view,
            copy_group,
        });
    }

    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, shapes: &Shapes) {
        let vertices = to_bytes(shapes.vertices.iter().map(|v| v.to_ne_bytes()));
        let indices = to_bytes(shapes.indices.iter().map(|v| v.to_ne_bytes()));
        for (gpu, bytes, usage) in [
            (&mut self.vertices, &vertices, wgpu::BufferUsages::VERTEX),
            (&mut self.indices, &indices, wgpu::BufferUsages::INDEX),
        ] {
            if gpu.size() < bytes.len() as u64 {
                *gpu = buffer(
                    device,
                    "scene shapes",
                    bytes.len().next_power_of_two(),
                    usage,
                );
            }
            queue.write_buffer(gpu, 0, bytes);
        }
        self.index_count = shapes.indices.len() as u32;
        self.film_indices = shapes.film.clone();
        self.path_start = shapes.path_start.min(self.index_count);
    }

    /// Draws the scene into the picture.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: [u32; 2],
        view: &View,
        shapes: &Shapes,
    ) {
        self.fit_picture(device, size);
        self.upload(device, queue, shapes);

        let aspect = size[0] as f32 / size[1] as f32;
        let view_proj = view.view_proj(aspect);
        let r = view.shadow_radius;
        let sun_up = if view.towards_sun.z > 0.99 {
            Vec3::Y
        } else {
            Vec3::Z
        };
        let from_sun = |centre: Vec3, r: f32| {
            let eye = centre + view.towards_sun * 2.0 * r;
            projection::orthographic(-r, r, -r, r, 0.0, 4.0 * r)
                * camera_view::look_at_mat4(eye, centre, sun_up)
        };
        let sun_view_proj = from_sun(view.shadow_centre, r);
        let mut g: Vec<f32> = Vec::with_capacity(GLOBAL_FLOATS);
        g.extend(view_proj.to_cols_array());
        g.extend(view_proj.inverse().to_cols_array());
        g.extend(sun_view_proj.to_cols_array());
        g.extend(from_sun(Vec3::ZERO, FIELD_SHADOW_HALF_M).to_cols_array());
        g.extend(view.eye.extend(view.film_passes).to_array());
        g.extend(view.towards_sun.extend(view.brightness).to_array());
        g.extend([
            view.wind.x,
            view.wind.y,
            view.time_s,
            2.0 * r / SHADOW_SIZE as f32,
        ]);
        let o = shapes.origin;
        g.extend([o.x as f32, o.y as f32, 0.0, (-o.z - GRASS_DEPTH_M) as f32]);
        let (tarp, half) = (view.tarp_centre, view.tarp_half);
        g.extend([tarp.x, tarp.y, half.x, half.y]);
        g.extend([
            o.z as f32,
            2.0 * FIELD_SHADOW_HALF_M / SHADOW_SIZE as f32,
            0.0,
            0.0,
        ]);
        assert_eq!(g.len(), GLOBAL_FLOATS);
        queue.write_buffer(
            &self.globals,
            0,
            &to_bytes(g.iter().map(|v| v.to_ne_bytes())),
        );

        let depth = |view, store| {
            Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store,
                }),
                stencil_ops: None,
            })
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                depth_stencil_attachment: depth(&self.shadow_view, wgpu::StoreOp::Store),
                ..Default::default()
            });
            pass.set_pipeline(&self.shadow);
            pass.set_bind_group(0, &self.globals_group, &[]);
            self.draw_shapes(&mut pass, 0..self.path_start);
        }
        // These never move, so once is enough.
        let shadow_for = Some((view.towards_sun, view.scenery));
        if self.field_shadow_for != shadow_for {
            self.field_shadow_for = shadow_for;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("field shadow"),
                depth_stencil_attachment: depth(&self.field_shadow_view, wgpu::StoreOp::Store),
                ..Default::default()
            });
            pass.set_pipeline(&self.field_shadow);
            pass.set_bind_group(0, &self.globals_group, &[]);
            self.draw_field(&mut pass, view.scenery);
        }
        let picture = self.picture.as_ref().expect("made above");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &picture.smooth,
                depth_slice: None,
                resolve_target: Some(&picture.result_view),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: depth(&picture.depth, wgpu::StoreOp::Discard),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.globals_group, &[]);
        pass.set_bind_group(1, &self.shadow_group, &[]);
        pass.set_pipeline(&self.sky);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.solid);
        self.draw_shapes(&mut pass, 0..self.film_indices.start);
        self.draw_shapes(&mut pass, self.film_indices.end..self.index_count);
        pass.set_pipeline(&self.scenery);
        self.draw_field(&mut pass, view.scenery);
        pass.set_pipeline(&self.blades);
        pass.draw(0..5, 0..BLADES);
        pass.set_pipeline(&self.ground);
        pass.draw(0..6, 0..1);
        for side in &self.film {
            pass.set_pipeline(side);
            self.draw_shapes(&mut pass, self.film_indices.clone());
        }
    }

    fn draw_field(&self, pass: &mut wgpu::RenderPass<'_>, shown: [bool; 3]) {
        pass.set_vertex_buffer(0, self.field_vertices.slice(..));
        pass.set_index_buffer(self.field_indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut start = 0;
        for (end, shown) in self.field_ends.into_iter().zip(shown) {
            if shown {
                pass.draw_indexed(start..end, 0, 0..1);
            }
            start = end;
        }
    }

    fn draw_shapes(&self, pass: &mut wgpu::RenderPass<'_>, indices: std::ops::Range<u32>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(indices, 0, 0..1);
    }

    /// Copies the last drawn picture into the current viewport.
    pub fn copy_to(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(picture) = &self.picture else { return };
        pass.set_pipeline(&self.copy);
        pass.set_bind_group(0, &picture.copy_group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// The last drawn picture, for saving to a file.
    pub fn picture(&self) -> Option<&wgpu::Texture> {
        self.picture.as_ref().map(|p| &p.result)
    }
}
