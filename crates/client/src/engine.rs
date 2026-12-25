//! Native winit + wgpu playable Minecraft 1.16.1 client engine.
//!
//! Windows ARM64 (Snapdragon X Plus): on `Auto`/`prefer_dx12`, explicitly prefers
//! **`wgpu::Backends::DX12` before Vulkan** (per Horizon's `docs/windows-arm64.md`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use mc116::blocks::BlockId;
use mc116::piechart::{evaluate_seed, PieChartReport, ScanConfig};
use mc116::terrain::Chunk;
use rayon::prelude::*;
use wgpu::util::DeviceExt;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

use crate::assets::AssetPack;
use crate::light::ChunkLight;
use crate::mesh::{mesh_chunk, ChunkMesh, ChunkPieCounts, ChunkVertex, ColumnHeader, Frustum, NeighborChunks};
use crate::overlay::{build_overlay, DebugHudState, OverlayVertex};
use crate::player::{raycast_block, MoveInput, Perspective, Player, REACH_DISTANCE};
use crate::server::{IntegratedServer, ServerSnapshot};
use crate::{ClientConfig, ClientExitAction};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct FrameUniforms {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    fog_color: [f32; 4],
    fog_params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct LineVertex {
    pos: [f32; 3],
    color: [f32; 4],
}

struct GpuChunk {
    header: ColumnHeader,
    opaque_vb: Option<wgpu::Buffer>,
    opaque_ib: Option<wgpu::Buffer>,
    opaque_count: u32,
    trans_vb: Option<wgpu::Buffer>,
    trans_ib: Option<wgpu::Buffer>,
    trans_count: u32,
    pie_counts: ChunkPieCounts,
    gpu_bytes: usize,
}

#[derive(Default)]
struct InputFlags {
    forward: bool,
    backward: bool,
    left: bool,
    right: bool,
    jump: bool,
    sneak: bool,
    sprint: bool,
    shift_held: bool,
}

struct GpuState {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    depth_view: wgpu::TextureView,
    backend_name: String,
    adapter_name: String,

    uniform_buf: wgpu::Buffer,
    terrain_bind_group: wgpu::BindGroup,
    overlay_bind_group: wgpu::BindGroup,

    opaque_pipeline: wgpu::RenderPipeline,
    trans_pipeline: wgpu::RenderPipeline,
    line_pipeline: wgpu::RenderPipeline,
    overlay_pipeline: wgpu::RenderPipeline,

    _block_tex: wgpu::Texture,
    _font_tex: wgpu::Texture,
}

struct ClientApp {
    client_cfg: ClientConfig,
    assets: Arc<AssetPack>,
    server: IntegratedServer,
    active_gen: u64,
    current_seed: i64,
    bank_index: usize,

    window: Option<Arc<Window>>,
    gpu: Option<GpuState>,

    player: Player,
    input: InputFlags,
    pointer_locked: bool,
    show_f3: bool,
    show_pie: bool,
    show_hotbar: bool,
    seed_ready: bool,
    pie_path: Vec<usize>,
    pie_report: Option<PieChartReport>,

    chunks: HashMap<(i32, i32), Arc<Chunk>>,
    lights: HashMap<(i32, i32), Arc<ChunkLight>>,
    dirty_mesh: HashSet<(i32, i32)>,
    gpu_chunks: HashMap<(i32, i32), GpuChunk>,

    last_frame: Instant,
    start_time: Instant,
    fps_smooth: f32,
    frame_ms_smooth: f32,
    last_sent_chunk: (i32, i32),
    exit_action: Option<ClientExitAction>,
}

/// Launch the native playable Rust 1.16.1 client window.
pub fn run_native_client(config: ClientConfig) -> Result<ClientExitAction, String> {
    let assets = Arc::new(AssetPack::load_from_jar(&config.jar_path));
    let server = IntegratedServer::spawn(config.seed, config.render_distance);
    let initial_seed = config.seed;
    let initial_gen = server.current_generation();
    let pie_report = Some(evaluate_seed(initial_seed, &ScanConfig::default()).pie_chart);

    let event_loop = EventLoop::new().map_err(|e| format!("failed to create winit event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut start_player = Player::new(0, 80, 0);
    start_player.perspective = match config.initial_f5 {
        1 => Perspective::ThirdPersonBack,
        2 => Perspective::ThirdPersonFront,
        _ => Perspective::FirstPerson,
    };

    let show_hotbar = config.show_hotbar;
    let mut app = ClientApp {
        client_cfg: config,
        assets,
        server,
        active_gen: initial_gen,
        current_seed: initial_seed,
        bank_index: 0,
        window: None,
        gpu: None,
        player: start_player,
        input: InputFlags::default(),
        pointer_locked: false,
        show_f3: true,
        show_pie: false,
        show_hotbar,
        seed_ready: false,
        pie_path: Vec::new(),
        pie_report,
        chunks: HashMap::new(),
        lights: HashMap::new(),
        dirty_mesh: HashSet::new(),
        gpu_chunks: HashMap::new(),
        last_frame: Instant::now(),
        start_time: Instant::now(),
        fps_smooth: 60.0,
        frame_ms_smooth: 16.6,
        last_sent_chunk: (i32::MAX, i32::MAX),
        exit_action: None,
    };

    event_loop
        .run_app(&mut app)
        .map_err(|e| format!("event loop error: {e}"))?;

    Ok(app.exit_action.unwrap_or(ClientExitAction::ReturnToMenu))
}

impl ClientApp {
    fn init_gpu(&mut self, window: Arc<Window>) {
        let size = window.inner_size();
        let w = size.width.max(1);
        let h = size.height.max(1);

        // Windows ARM64 (Snapdragon X Plus): prefer DirectX 12 before Vulkan!
        let backend_order: &[wgpu::Backends] = if self.client_cfg.prefer_dx12 {
            &[wgpu::Backends::DX12, wgpu::Backends::VULKAN, wgpu::Backends::PRIMARY]
        } else {
            &[wgpu::Backends::VULKAN, wgpu::Backends::DX12, wgpu::Backends::PRIMARY]
        };

        let mut chosen = None;
        for &backends in backend_order {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            });
            let Ok(surface) = instance.create_surface(Arc::clone(&window)) else {
                continue;
            };
            let adapter_res = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                ..Default::default()
            }));
            if let Ok(adapter) = adapter_res {
                chosen = Some((surface, adapter));
                break;
            }
        }

        let (surface, adapter) = chosen.expect("no suitable wgpu GPU adapter found (tried DX12/Vulkan)");
        let info = adapter.get_info();
        let backend_name = format!("{:?}", info.backend);
        let adapter_name = info.name.clone();

        let adapter_limits = adapter.limits();
        let requested_layers = self
            .assets
            .layer_count
            .max(256)
            .min(adapter_limits.max_texture_array_layers);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("piequeue_client_device"),
            required_limits: wgpu::Limits {
                max_texture_array_layers: requested_layers.max(adapter_limits.max_texture_array_layers.min(2048)),
                max_texture_dimension_2d: adapter_limits.max_texture_dimension_2d.min(8192),
                ..wgpu::Limits::default()
            },
            ..Default::default()
        }))
        .expect("failed to request wgpu device");

        let mut config = surface
            .get_default_config(&adapter, w, h)
            .expect("surface does not support default config");
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);

        let depth_view = create_depth_view(&device, w, h);

        let (block_tex, block_view) = self.assets.create_block_texture_array(&device, &queue);
        let (font_tex, font_view) = self.assets.create_font_texture(&device, &queue);

        let block_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("piequeue_block_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let font_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("piequeue_font_sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let init_uniforms = FrameUniforms {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_pos: [0.0; 4],
            fog_color: [0.73, 0.84, 0.96, 1.0],
            fog_params: [64.0, 128.0, 0.0, 0.5],
        };
        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("piequeue_uniforms"),
            contents: bytemuck::bytes_of(&init_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let terrain_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("piequeue_terrain_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let terrain_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("piequeue_terrain_bg"),
            layout: &terrain_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&block_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&block_sampler),
                },
            ],
        });

        let overlay_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("piequeue_overlay_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let overlay_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("piequeue_overlay_bg"),
            layout: &overlay_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&font_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&font_sampler),
                },
            ],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("piequeue_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let overlay_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("piequeue_overlay_shader"),
            source: wgpu::ShaderSource::Wgsl(OVERLAY_WGSL.into()),
        });

        let terrain_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("piequeue_terrain_layout"),
            bind_group_layouts: &[Some(&terrain_bgl)],
            immediate_size: 0,
        });

        let overlay_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("piequeue_overlay_layout"),
            bind_group_layouts: &[Some(&overlay_bgl)],
            immediate_size: 0,
        });

        let opaque_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("piequeue_opaque_pipeline"),
            layout: Some(&terrain_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_terrain"),
                buffers: &[Some(ChunkVertex::LAYOUT)],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_terrain_opaque"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });

        let trans_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("piequeue_trans_pipeline"),
            layout: Some(&terrain_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_terrain"),
                buffers: &[Some(ChunkVertex::LAYOUT)],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_terrain_translucent"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });

        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("piequeue_line_pipeline"),
            layout: Some(&terrain_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_line"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x3,
                        },
                        wgpu::VertexAttribute {
                            offset: 12,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Float32x4,
                        },
                    ],
                })],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_line"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });

        let overlay_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("piequeue_overlay_pipeline"),
            layout: Some(&overlay_layout),
            vertex: wgpu::VertexState {
                module: &overlay_shader,
                entry_point: Some("vs_overlay"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<OverlayVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: 8,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Float32x2,
                        },
                        wgpu::VertexAttribute {
                            offset: 16,
                            shader_location: 2,
                            format: wgpu::VertexFormat::Float32x4,
                        },
                        wgpu::VertexAttribute {
                            offset: 32,
                            shader_location: 3,
                            format: wgpu::VertexFormat::Uint32,
                        },
                    ],
                })],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &overlay_shader,
                entry_point: Some("fs_overlay"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });

        self.gpu = Some(GpuState {
            surface,
            device,
            queue,
            config,
            depth_view,
            backend_name,
            adapter_name,
            uniform_buf,
            terrain_bind_group,
            overlay_bind_group,
            opaque_pipeline,
            trans_pipeline,
            line_pipeline,
            overlay_pipeline,
            _block_tex: block_tex,
            _font_tex: font_tex,
        });
    }

    fn drain_server_snapshots(&mut self) {
        let mut received = 0;
        while received < 24 {
            let Some(snap) = self.server.try_recv() else {
                break;
            };
            received += 1;
            match snap {
                ServerSnapshot::SeedReady {
                    generation,
                    seed,
                    spawn,
                } => {
                    if generation < self.active_gen {
                        continue;
                    }
                    self.active_gen = generation;
                    self.current_seed = seed;
                    self.chunks.clear();
                    self.lights.clear();
                    self.dirty_mesh.clear();
                    self.gpu_chunks.clear();
                    self.player.teleport(
                        spawn.spawn_x as f32 + 0.5,
                        spawn.spawn_y as f32 + 0.2,
                        spawn.spawn_z as f32 + 0.5,
                    );
                    self.last_sent_chunk = (spawn.chunk_x, spawn.chunk_z);
                    self.seed_ready = true;
                    self.pie_report = Some(evaluate_seed(seed, &ScanConfig::default()).pie_chart);
                    if let Some(ref win) = self.window {
                        win.set_title(&format!("PieQueue 1.16.1 — Seed {seed}"));
                    }
                }
                ServerSnapshot::ChunkReady {
                    generation,
                    cx,
                    cz,
                    chunk,
                    light,
                } => {
                    if generation != self.active_gen {
                        continue;
                    }
                    let first_load = !self.chunks.contains_key(&(cx, cz));
                    if first_load {
                        let px = self.player.pos.x.floor() as i32;
                        let pz = self.player.pos.z.floor() as i32;
                        if px.div_euclid(16) == cx && pz.div_euclid(16) == cz {
                            let lx = px.rem_euclid(16) as usize;
                            let lz = pz.rem_euclid(16) as usize;
                            let mut py = self.player.pos.y.floor().clamp(1.0, 240.0) as usize;
                            let feet_blocked = chunk.get_block(lx, py, lz).is_solid();
                            let head_blocked = chunk.get_block(lx, (py + 1).min(255), lz).is_solid();
                            if feet_blocked || head_blocked {
                                while py < 245
                                    && (chunk.get_block(lx, py, lz).is_solid()
                                        || chunk.get_block(lx, py + 1, lz).is_solid())
                                {
                                    py += 1;
                                }
                                self.player.teleport(self.player.pos.x, py as f32 + 0.05, self.player.pos.z);
                            }
                        }
                    }
                    self.chunks.insert((cx, cz), chunk);
                    self.lights.insert((cx, cz), light);
                    self.dirty_mesh.insert((cx, cz));
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let nb = (cx + dx, cz + dz);
                        if self.chunks.contains_key(&nb) {
                            self.dirty_mesh.insert(nb);
                        }
                    }
                }
            }
        }
    }

    fn rebuild_dirty_meshes(&mut self) {
        if self.dirty_mesh.is_empty() || self.gpu.is_none() {
            return;
        }
        // Sort dirty chunks closest-to-player FIRST so spawn & nearby structures appear immediately
        // instead of popping in after far chunks (Horizon streaming priority parity!).
        let px_c = self.player.pos.x.div_euclid(16.0) as i32;
        let pz_c = self.player.pos.z.div_euclid(16.0) as i32;
        let mut sorted: Vec<(i32, i32)> = self.dirty_mesh.iter().copied().collect();
        sorted.sort_by_key(|&(cx, cz)| {
            let dx = cx - px_c;
            let dz = cz - pz_c;
            dx * dx + dz * dz
        });
        let coords: Vec<(i32, i32)> = sorted.into_iter().take(16).collect();
        for c in &coords {
            self.dirty_mesh.remove(c);
        }

        let chunks_ref = &self.chunks;
        let lights_ref = &self.lights;
        let assets_ref = &self.assets;

        let meshes: Vec<ChunkMesh> = coords
            .into_par_iter()
            .filter_map(|(cx, cz)| {
                let chunk = chunks_ref.get(&(cx, cz))?;
                let light = lights_ref.get(&(cx, cz))?;
                let neighbors = NeighborChunks {
                    pos_x: chunks_ref.get(&(cx + 1, cz)).map(|a| a.as_ref()),
                    neg_x: chunks_ref.get(&(cx - 1, cz)).map(|a| a.as_ref()),
                    pos_z: chunks_ref.get(&(cx, cz + 1)).map(|a| a.as_ref()),
                    neg_z: chunks_ref.get(&(cx, cz - 1)).map(|a| a.as_ref()),
                    light_pos_x: lights_ref.get(&(cx + 1, cz)).map(|a| a.as_ref()),
                    light_neg_x: lights_ref.get(&(cx - 1, cz)).map(|a| a.as_ref()),
                    light_pos_z: lights_ref.get(&(cx, cz + 1)).map(|a| a.as_ref()),
                    light_neg_z: lights_ref.get(&(cx, cz - 1)).map(|a| a.as_ref()),
                };
                Some(mesh_chunk(chunk, light, &neighbors, assets_ref))
            })
            .collect();

        let gpu = self.gpu.as_ref().unwrap();
        for m in meshes {
            let opaque_vb = if !m.opaque_verts.is_empty() {
                Some(gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("chunk_opaque_vb"),
                    contents: bytemuck::cast_slice(&m.opaque_verts),
                    usage: wgpu::BufferUsages::VERTEX,
                }))
            } else {
                None
            };
            let opaque_ib = if !m.opaque_indices.is_empty() {
                Some(gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("chunk_opaque_ib"),
                    contents: bytemuck::cast_slice(&m.opaque_indices),
                    usage: wgpu::BufferUsages::INDEX,
                }))
            } else {
                None
            };
            let trans_vb = if !m.translucent_verts.is_empty() {
                Some(gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("chunk_trans_vb"),
                    contents: bytemuck::cast_slice(&m.translucent_verts),
                    usage: wgpu::BufferUsages::VERTEX,
                }))
            } else {
                None
            };
            let trans_ib = if !m.translucent_indices.is_empty() {
                Some(gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("chunk_trans_ib"),
                    contents: bytemuck::cast_slice(&m.translucent_indices),
                    usage: wgpu::BufferUsages::INDEX,
                }))
            } else {
                None
            };

            let gpu_bytes = m.opaque_verts.len() * std::mem::size_of::<ChunkVertex>()
                + m.opaque_indices.len() * 4
                + m.translucent_verts.len() * std::mem::size_of::<ChunkVertex>()
                + m.translucent_indices.len() * 4;

            self.gpu_chunks.insert(
                (m.cx, m.cz),
                GpuChunk {
                    header: ColumnHeader {
                        cx: m.cx,
                        cz: m.cz,
                        min_y: m.min_y,
                        max_y: m.max_y,
                    },
                    opaque_vb,
                    opaque_ib,
                    opaque_count: m.opaque_indices.len() as u32,
                    trans_vb,
                    trans_ib,
                    trans_count: m.translucent_indices.len() as u32,
                    pie_counts: m.pie_counts,
                    gpu_bytes,
                },
            );
        }
    }

    fn get_block(&self, wx: i32, wy: i32, wz: i32) -> BlockId {
        if !(0..256).contains(&wy) {
            return BlockId::Air;
        }
        let cx = wx.div_euclid(16);
        let cz = wz.div_euclid(16);
        self.chunks
            .get(&(cx, cz))
            .map(|c| c.get_block(wx.rem_euclid(16) as usize, wy as usize, wz.rem_euclid(16) as usize))
            .unwrap_or(BlockId::Air)
    }

    fn set_cursor_lock(&mut self, lock: bool) {
        if let Some(ref win) = self.window {
            let ok = if lock {
                win.set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| win.set_cursor_grab(CursorGrabMode::Confined))
                    .is_ok()
            } else {
                let _ = win.set_cursor_grab(CursorGrabMode::None);
                true
            };
            win.set_cursor_visible(!lock);
            self.pointer_locked = if lock { ok } else { false };
        }
    }

    fn trigger_instant_reset(&mut self) {
        let next_seed = if !self.client_cfg.seed_bank.is_empty() {
            self.bank_index = (self.bank_index + 1) % self.client_cfg.seed_bank.len();
            self.client_cfg.seed_bank[self.bank_index]
        } else {
            self.current_seed
        };
        self.server.reset_to_seed(next_seed);
        self.active_gen = self.server.current_generation();
        self.seed_ready = false;
        self.chunks.clear();
        self.lights.clear();
        self.dirty_mesh.clear();
        self.gpu_chunks.clear();
    }

    fn evict_far_chunks(&mut self, center_cx: i32, center_cz: i32) {
        // Mirror `server.rs` eviction radius (Chebyshev > rd + 2) so GPU buffers & client `Arc<Chunk>`
        // clones are released promptly and server `Arc::make_mut` edits mutate in place!
        let max_dist = self.client_cfg.render_distance.max(2) + 2;
        let in_range = |cx: i32, cz: i32| {
            (cx - center_cx).abs() <= max_dist && (cz - center_cz).abs() <= max_dist
        };
        let prev_chunks = self.chunks.len();
        self.chunks.retain(|&(cx, cz), _| in_range(cx, cz));
        self.lights.retain(|&(cx, cz), _| in_range(cx, cz));
        self.dirty_mesh.retain(|&(cx, cz)| in_range(cx, cz));
        self.gpu_chunks.retain(|&(cx, cz), _| in_range(cx, cz));
        if self.chunks.len() * 2 < prev_chunks && prev_chunks > 64 {
            self.chunks.shrink_to_fit();
            self.lights.shrink_to_fit();
            self.dirty_mesh.shrink_to_fit();
            self.gpu_chunks.shrink_to_fit();
        }
    }

    fn update_and_render(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.0005, 0.05);
        self.last_frame = now;
        let ms = dt * 1000.0;
        self.frame_ms_smooth = self.frame_ms_smooth * 0.9 + ms * 0.1;
        self.fps_smooth = 1000.0 / self.frame_ms_smooth.max(0.01);

        self.drain_server_snapshots();

        // Advance player physics only if spawn chunk is loaded (prevents falling through void at startup).
        let pcx = self.player.pos.x.floor() as i32;
        let pcz = self.player.pos.z.floor() as i32;
        let chunk_coord = (pcx.div_euclid(16), pcz.div_euclid(16));
        if self.chunks.contains_key(&chunk_coord) {
            let mv = MoveInput {
                forward: self.input.forward,
                backward: self.input.backward,
                left: self.input.left,
                right: self.input.right,
                jump: self.input.jump,
                sneak: self.input.sneak,
                sprint: self.input.sprint,
            };
            let chunks_ref = &self.chunks;
            self.player.tick(dt, mv, |x, y, z| {
                if !(0..256).contains(&y) {
                    return false;
                }
                let cx = x.div_euclid(16);
                let cz = z.div_euclid(16);
                chunks_ref
                    .get(&(cx, cz))
                    .map(|c| {
                        c.get_block(x.rem_euclid(16) as usize, y as usize, z.rem_euclid(16) as usize)
                            .is_solid()
                    })
                    .unwrap_or(false)
            });
        }

        if self.seed_ready && chunk_coord != self.last_sent_chunk {
            self.last_sent_chunk = chunk_coord;
            self.evict_far_chunks(chunk_coord.0, chunk_coord.1);
            self.server
                .update_player(chunk_coord.0, chunk_coord.1, self.client_cfg.render_distance);
        }

        self.rebuild_dirty_meshes();

        let Some(ref gpu) = self.gpu else {
            return;
        };

        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gpu.surface.configure(&gpu.device, &gpu.config);
                return;
            }
            _ => return,
        };

        let color_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let aspect = (gpu.config.width as f32 / gpu.config.height.max(1) as f32)
            * self.client_cfg.stretched_aspect.clamp(0.5, 2.5);
        let far = (self.client_cfg.render_distance.max(2) * 16 + 32) as f32;
        let eye = self.player.eye_pos();
        let (cam_pos, cam_dir) = self.player.camera_state(|x, y, z| self.get_block(x, y, z).is_solid());
        let mut view = self.player.view_matrix_from(cam_pos, cam_dir);
        // Vanilla 1.16.1 `GameRenderer.bobView` applied in 1P when `player.bob_view` is enabled.
        if self.player.perspective == Perspective::FirstPerson && self.player.bob_view {
            let (bx, by, broll, bpitch) = self.player.view_bob_offsets();
            let bob_xf = Mat4::from_translation(glam::Vec3::new(bx * 0.45, by * 0.45, 0.0))
                * Mat4::from_rotation_z(broll * 0.5)
                * Mat4::from_rotation_x(bpitch * 0.5);
            view = bob_xf * view;
        }
        let proj = self.player.proj_matrix(self.client_cfg.fov_deg, aspect, far);
        let view_proj = proj * view;
        let frustum = Frustum::from_view_proj(view_proj);

        let fog_end = (self.client_cfg.render_distance.max(2) * 16) as f32;
        let fog_start = fog_end * 0.62;
        let uniforms = FrameUniforms {
            view_proj: view_proj.to_cols_array_2d(),
            camera_pos: [cam_pos.x, cam_pos.y, cam_pos.z, 1.0],
            fog_color: [0.73, 0.84, 0.96, 1.0],
            fog_params: [
                fog_start,
                fog_end,
                self.start_time.elapsed().as_secs_f32(),
                0.45,
            ],
        };
        gpu.queue
            .write_buffer(&gpu.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        // Raycast targeted block for wireframe highlight + F3 display.
        let hit = raycast_block(eye, self.player.forward(), REACH_DISTANCE, |x, y, z| {
            self.get_block(x, y, z)
        });
        let line_buf = hit.map(|h| {
            let verts = build_selection_box(h.pos);
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("selection_box_vb"),
                contents: bytemuck::cast_slice(&verts),
                usage: wgpu::BufferUsages::VERTEX,
            })
        });

        // Frustum-cull chunks using ColumnHeader AABBs & gather live telemetry.
        let mut drawn = 0usize;
        let mut culled = 0usize;
        let mut tris = 0usize;
        let mut total_pie = ChunkPieCounts::default();
        let mut total_gpu_bytes = 0usize;
        let mut visible_keys: Vec<(i32, i32)> = Vec::with_capacity(self.gpu_chunks.len());
        for (&key, gc) in &self.gpu_chunks {
            total_pie.add_assign(gc.pie_counts);
            total_gpu_bytes += gc.gpu_bytes;
            if frustum.intersects_column(&gc.header) {
                drawn += 1;
                visible_keys.push(key);
            } else {
                culled += 1;
            }
        }
        // Sort translucent chunks back-to-front relative to camera.
        visible_keys.sort_by(|a, b| {
            let da = ((a.0 * 16 + 8) as f32 - eye.x).powi(2) + ((a.1 * 16 + 8) as f32 - eye.z).powi(2);
            let db = ((b.0 * 16 + 8) as f32 - eye.x).powi(2) + ((b.1 * 16 + 8) as f32 - eye.z).powi(2);
            db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut chunk_ram_bytes = 0usize;
        for c in self.chunks.values() {
            chunk_ram_bytes += c.memory_bytes();
        }
        let ram_mb = (total_gpu_bytes + chunk_ram_bytes + self.assets.atlas_rgba.len()) as f32
            / (1024.0 * 1024.0);

        let feet_x = self.player.pos.x.floor() as i32;
        let feet_y = self.player.pos.y.floor().clamp(0.0, 255.0) as usize;
        let feet_z = self.player.pos.z.floor() as i32;
        let fc = (feet_x.div_euclid(16), feet_z.div_euclid(16));
        let flx = feet_x.rem_euclid(16) as usize;
        let flz = feet_z.rem_euclid(16) as usize;
        let biome = self
            .chunks
            .get(&fc)
            .map(|c| c.biome_at(flx, flz))
            .unwrap_or(mc116::biomes::BiomeId(1));
        let (sky_light, block_light) = self
            .lights
            .get(&fc)
            .map(|l| (l.get_sky(flx, feet_y, flz), l.get_block(flx, feet_y, flz)))
            .unwrap_or((15, 0));

        // Build 2D HUD + F3 + Pie Chart overlay.
        for &key in &visible_keys {
            let gc = &self.gpu_chunks[&key];
            tris += (gc.opaque_count + gc.trans_count) as usize / 3;
        }
        let hud_state = DebugHudState {
            fps: self.fps_smooth,
            frame_ms: self.frame_ms_smooth,
            chunks_loaded: self.chunks.len(),
            chunks_drawn: drawn,
            chunks_culled: culled,
            triangles_drawn: tris,
            ram_mb,
            pos: [self.player.pos.x, self.player.pos.y, self.player.pos.z],
            yaw_deg: self.player.yaw_deg,
            pitch_deg: self.player.pitch_deg,
            biome_name: biome.name().to_string(),
            biome_id: biome.0,
            sky_light,
            block_light,
            seed: self.current_seed,
            backend_name: gpu.backend_name.clone(),
            adapter_name: gpu.adapter_name.clone(),
            render_distance: self.client_cfg.render_distance,
            fov_deg: self.client_cfg.fov_deg,
            flying: self.player.flying,
            target_block: hit.map(|h| (h.pos, h.block)),
            hotbar: self.player.hotbar,
            selected_slot: self.player.selected_slot,
            show_f3: self.show_f3,
            show_pie: self.show_pie,
            show_hotbar: self.show_hotbar && self.seed_ready && self.chunks.contains_key(&chunk_coord),
            show_hand: self.seed_ready
                && self.chunks.contains_key(&chunk_coord)
                && self.player.perspective == Perspective::FirstPerson
                && self.player.hotbar[self.player.selected_slot] == BlockId::Air,
            time_secs: self.start_time.elapsed().as_secs_f32(),
            hand_swing_progress: self.player.hand_swing_progress,
            hand_sway_deg: {
                let (sy, sp) = self.player.hand_sway_deg();
                [sy, sp]
            },
            pointer_locked: self.pointer_locked,
            pie_path: self.pie_path.clone(),
            pie_report: self.pie_report.clone(),
            live_block_entities: total_pie.total_block_entities(),
            live_furnaces: total_pie.furnaces,
            live_chests: total_pie.chests,
            live_campfires: total_pie.campfires,
            live_spawners: total_pie.spawners,
            live_lava_blocks: total_pie.lava_blocks,
            live_crying_obs: total_pie.crying_obs,
        };
        let (ov_verts, ov_indices) = build_overlay(
            gpu.config.width,
            gpu.config.height,
            &self.assets,
            &hud_state,
        );
        let ov_vb = if !ov_verts.is_empty() {
            Some(gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("overlay_vb"),
                contents: bytemuck::cast_slice(&ov_verts),
                usage: wgpu::BufferUsages::VERTEX,
            }))
        } else {
            None
        };
        let ov_ib = if !ov_indices.is_empty() {
            Some(gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("overlay_ib"),
                contents: bytemuck::cast_slice(&ov_indices),
                usage: wgpu::BufferUsages::INDEX,
            }))
        } else {
            None
        };

        // Build 3rd-person player model mesh when in F5 Back / Front perspective!
        let player_bufs = if self.player.perspective != Perspective::FirstPerson {
            let t = self.start_time.elapsed().as_secs_f32();
            let (pv, pi) = build_player_mesh(&self.player, &self.assets, sky_light, block_light, t);
            Some((
                gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("player_model_vb"),
                    contents: bytemuck::cast_slice(&pv),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
                gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("player_model_ib"),
                    contents: bytemuck::cast_slice(&pi),
                    usage: wgpu::BufferUsages::INDEX,
                }),
                pi.len() as u32,
            ))
        } else {
            None
        };

        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("piequeue_frame_encoder"),
        });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("piequeue_main_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.48,
                            g: 0.67,
                            b: 0.94,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &gpu.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });

            // 1. Opaque & cutout terrain pass.
            pass.set_pipeline(&gpu.opaque_pipeline);
            pass.set_bind_group(0, &gpu.terrain_bind_group, &[]);
            for &key in &visible_keys {
                let gc = &self.gpu_chunks[&key];
                if let (Some(vb), Some(ib)) = (&gc.opaque_vb, &gc.opaque_ib) {
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..gc.opaque_count, 0, 0..1);
                }
            }

            // 1b. 3rd-person player model (visible in F5 Back & F5 Front!).
            if let Some((ref vb, ref ib, count)) = player_bufs {
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..count, 0, 0..1);
            }

            // 2. Translucent terrain pass (water, glass, ice sorted back-to-front).
            pass.set_pipeline(&gpu.trans_pipeline);
            pass.set_bind_group(0, &gpu.terrain_bind_group, &[]);
            for &key in &visible_keys {
                let gc = &self.gpu_chunks[&key];
                if let (Some(vb), Some(ib)) = (&gc.trans_vb, &gc.trans_ib) {
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..gc.trans_count, 0, 0..1);
                }
            }

            // 3. Targeted block wireframe outline.
            if let Some(ref lb) = line_buf {
                pass.set_pipeline(&gpu.line_pipeline);
                pass.set_bind_group(0, &gpu.terrain_bind_group, &[]);
                pass.set_vertex_buffer(0, lb.slice(..));
                pass.draw(0..24, 0..1);
            }
        }

        // 4. 2D Overlay pass (no depth attachment — matches overlay_pipeline.depth_stencil = None).
        if let (Some(vb), Some(ib)) = (&ov_vb, &ov_ib) {
            let mut ov_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("piequeue_overlay_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            ov_pass.set_pipeline(&gpu.overlay_pipeline);
            ov_pass.set_bind_group(0, &gpu.overlay_bind_group, &[]);
            ov_pass.set_vertex_buffer(0, vb.slice(..));
            ov_pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            ov_pass.draw_indexed(0..ov_indices.len() as u32, 0, 0..1);
        }

        gpu.queue.submit(std::iter::once(encoder.finish()));
        gpu.queue.present(frame);
    }
}

impl ApplicationHandler for ClientApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(format!("PieQueue 1.16.1 — Seed {}", self.current_seed))
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .expect("failed to create winit window"),
        );
        self.init_gpu(Arc::clone(&window));
        self.window = Some(window);
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if self.pointer_locked {
            if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
                self.player.look(dx as f32, dy as f32, 0.14);
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::Focused(false) => {
                // Horizon #5206: clear held movement/sneak/sprint flags on focus loss so they never stick!
                self.input = InputFlags::default();
            }
            WindowEvent::CloseRequested => {
                self.exit_action = Some(ClientExitAction::ReturnToMenu);
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if let Some(ref mut gpu) = self.gpu {
                    if new_size.width > 0 && new_size.height > 0 {
                        gpu.config.width = new_size.width;
                        gpu.config.height = new_size.height;
                        gpu.surface.configure(&gpu.device, &gpu.config);
                        gpu.depth_view = create_depth_view(&gpu.device, new_size.width, new_size.height);
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } if state == ElementState::Pressed => {
                if !self.pointer_locked {
                    self.set_cursor_lock(true);
                    return;
                }
                let eye = self.player.eye_pos();
                let hit = raycast_block(eye, self.player.forward(), REACH_DISTANCE, |x, y, z| {
                    self.get_block(x, y, z)
                });
                if let Some(h) = hit {
                    match button {
                        MouseButton::Left => {
                            self.player.trigger_hand_swing();
                            if h.block.is_breakable() {
                                self.server
                                    .edit_block(h.pos[0], h.pos[1], h.pos[2], BlockId::Air);
                            }
                        }
                        MouseButton::Right => {
                            let [px, py, pz] = h.prev_pos;
                            if (0..256).contains(&py) && !self.player.overlaps_block(px, py, pz) {
                                let blk = self.player.active_block();
                                if blk != BlockId::Air {
                                    self.player.trigger_hand_swing();
                                }
                                self.server.edit_block(px, py, pz, blk);
                            }
                        }
                        _ => {}
                    }
                } else if button == MouseButton::Left {
                    self.player.trigger_hand_swing();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let step = match delta {
                    MouseScrollDelta::LineDelta(_, y) => {
                        if y > 0.0 { -1 } else if y < 0.0 { 1 } else { 0 }
                    }
                    MouseScrollDelta::PixelDelta(pos) => {
                        if pos.y > 0.0 { -1 } else if pos.y < 0.0 { 1 } else { 0 }
                    }
                };
                if step != 0 {
                    self.player.scroll_slot(step);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key {
                    match code {
                        KeyCode::KeyW => self.input.forward = pressed,
                        KeyCode::KeyS => self.input.backward = pressed,
                        KeyCode::KeyA => self.input.left = pressed,
                        KeyCode::KeyD => self.input.right = pressed,
                        KeyCode::Space => self.input.jump = pressed,
                        KeyCode::ShiftLeft | KeyCode::ShiftRight => {
                            self.input.sneak = pressed;
                            self.input.shift_held = pressed;
                        }
                        KeyCode::ControlLeft | KeyCode::ControlRight => self.input.sprint = pressed,
                        KeyCode::KeyF if pressed && !event.repeat => self.player.toggle_flight(),
                        KeyCode::F1 if pressed && !event.repeat => {
                            self.show_hotbar = !self.show_hotbar;
                        }
                        KeyCode::F3 if pressed && !event.repeat => {
                            if self.input.shift_held {
                                self.show_pie = !self.show_pie;
                            } else {
                                self.show_f3 = !self.show_f3;
                            }
                        }
                        KeyCode::F5 if pressed && !event.repeat => {
                            self.player.cycle_perspective();
                        }
                        KeyCode::KeyR if pressed && !event.repeat => self.trigger_instant_reset(),
                        KeyCode::Escape if pressed && !event.repeat => {
                            if self.pointer_locked {
                                self.set_cursor_lock(false);
                            } else {
                                self.exit_action = Some(ClientExitAction::ReturnToMenu);
                                event_loop.exit();
                            }
                        }
                        // Hotbar 1-9 OR interactive F3+Shift Pie Chart drilldown (0-9).
                        KeyCode::Digit0 if pressed && !event.repeat && self.show_pie => {
                            self.pie_path.pop();
                        }
                        KeyCode::Digit1 if pressed && !event.repeat => {
                            if self.show_pie && self.input.shift_held {
                                self.pie_path.push(0);
                            } else {
                                self.player.select_slot(0);
                            }
                        }
                        KeyCode::Digit2 if pressed && !event.repeat => {
                            if self.show_pie && self.input.shift_held {
                                self.pie_path.push(1);
                            } else {
                                self.player.select_slot(1);
                            }
                        }
                        KeyCode::Digit3 if pressed && !event.repeat => {
                            if self.show_pie && self.input.shift_held {
                                self.pie_path.push(2);
                            } else {
                                self.player.select_slot(2);
                            }
                        }
                        KeyCode::Digit4 if pressed && !event.repeat => {
                            if self.show_pie && self.input.shift_held {
                                self.pie_path.push(3);
                            } else {
                                self.player.select_slot(3);
                            }
                        }
                        KeyCode::Digit5 if pressed && !event.repeat => {
                            if self.show_pie && self.input.shift_held {
                                self.pie_path.push(4);
                            } else {
                                self.player.select_slot(4);
                            }
                        }
                        KeyCode::Digit6 if pressed && !event.repeat => {
                            if self.show_pie && self.input.shift_held {
                                self.pie_path.push(5);
                            } else {
                                self.player.select_slot(5);
                            }
                        }
                        KeyCode::Digit7 if pressed && !event.repeat => {
                            if self.show_pie && self.input.shift_held {
                                self.pie_path.push(6);
                            } else {
                                self.player.select_slot(6);
                            }
                        }
                        KeyCode::Digit8 if pressed && !event.repeat => {
                            if self.show_pie && self.input.shift_held {
                                self.pie_path.push(7);
                            } else {
                                self.player.select_slot(7);
                            }
                        }
                        KeyCode::Digit9 if pressed && !event.repeat => {
                            if self.show_pie && self.input.shift_held {
                                self.pie_path.push(8);
                            } else {
                                self.player.select_slot(8);
                            }
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.update_and_render();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(ref win) = self.window {
            win.request_redraw();
        }
    }
}

const OVERLAY_WGSL: &str = r#"
@group(0) @binding(0)
var t_font: texture_2d<f32>;

@group(0) @binding(1)
var s_font: sampler;

struct OverlayVertexInput {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) mode: u32,
};

struct OverlayVertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) mode: u32,
};

@vertex
fn vs_overlay(in: OverlayVertexInput) -> OverlayVertexOutput {
    var out: OverlayVertexOutput;
    out.clip_pos = vec4<f32>(in.pos, 0.0, 1.0);
    out.uv = in.uv;
    out.color = in.color;
    out.mode = in.mode;
    return out;
}

@fragment
fn fs_overlay(in: OverlayVertexOutput) -> @location(0) vec4<f32> {
    if (in.mode == 0u) {
        return in.color;
    }
    let glyph = textureSample(t_font, s_font, in.uv);
    if (glyph.a < 0.25) {
        discard;
    }
    return vec4<f32>(glyph.rgb * in.color.rgb, glyph.a * in.color.a);
}
"#;

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("piequeue_depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

fn build_selection_box(pos: [i32; 3]) -> [LineVertex; 24] {
    let e = 0.004f32;
    let x0 = pos[0] as f32 - e;
    let y0 = pos[1] as f32 - e;
    let z0 = pos[2] as f32 - e;
    let x1 = pos[0] as f32 + 1.0 + e;
    let y1 = pos[1] as f32 + 1.0 + e;
    let z1 = pos[2] as f32 + 1.0 + e;
    let c = [0.05, 0.05, 0.05, 0.85];
    let p = |x, y, z| LineVertex { pos: [x, y, z], color: c };
    [
        // bottom loop
        p(x0, y0, z0), p(x1, y0, z0),
        p(x1, y0, z0), p(x1, y0, z1),
        p(x1, y0, z1), p(x0, y0, z1),
        p(x0, y0, z1), p(x0, y0, z0),
        // top loop
        p(x0, y1, z0), p(x1, y1, z0),
        p(x1, y1, z0), p(x1, y1, z1),
        p(x1, y1, z1), p(x0, y1, z1),
        p(x0, y1, z1), p(x0, y1, z0),
        // verticals
        p(x0, y0, z0), p(x0, y1, z0),
        p(x1, y0, z0), p(x1, y1, z0),
        p(x1, y0, z1), p(x1, y1, z1),
        p(x0, y0, z1), p(x0, y1, z1),
    ]
}

/// Emit a pixel-exact Vanilla 1.16.1 Steve player model sampled directly from the user's
/// `assets/minecraft/textures/entity/steve.png` (`64x64` UV layout — zero redistributed files!):
/// - Exact inner body parts + dilated outer skin layers (hat, jacket, sleeves, pants — Horizon #8087)
/// - Head pitch follows `player.pitch_deg`
/// - Walking arm/leg swing animation (`limb_swing` — Horizon #66)
/// - Sneak crouch pose tilt + drop (Horizon #11418)
/// - Ground contact shadow offset above block top to prevent z-fighting (Horizon #1440)
fn build_player_mesh(
    player: &Player,
    assets: &AssetPack,
    sky: u8,
    blk: u8,
    time_secs: f32,
) -> (Vec<ChunkVertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(4200);
    let mut indices = Vec::with_capacity(6300);
    let yaw = player.yaw_deg.to_radians();
    let (sy, cy) = yaw.sin_cos();
    let base = player.pos;
    let sneaking = player.sneaking && !player.flying;
    let sneak_drop = if sneaking { 0.14 } else { 0.0 };
    let horiz_speed = (player.vel.x * player.vel.x + player.vel.z * player.vel.z).sqrt();
    let swing_amp = (horiz_speed / 5.5).clamp(0.0, 1.0) * 0.72;
    let walk_phase = time_secs * 9.5;
    let leg_swing = walk_phase.sin() * swing_amp;
    let attack_swing = if player.hand_swinging {
        let j = player.hand_swing_progress.clamp(0.0, 1.0).sqrt();
        -(j * std::f32::consts::PI).sin() * 1.45
    } else {
        0.0
    };
    let arm_swing = -walk_phase.sin() * swing_amp + (time_secs * 1.4).sin() * 0.035;
    let r_arm_swing = arm_swing + attack_swing;
    let head_pitch = (-player.pitch_deg).clamp(-75.0, 75.0).to_radians();

    // Rotate local offset `(lx, ly, lz)` around pivot `(px, py, pz)` by X-axis angle `rx`, then yaw to world.
    let xform_rot = |lx: f32, ly: f32, lz: f32, pivot: [f32; 3], rx: f32| -> [f32; 3] {
        let dy = ly - pivot[1];
        let dz = lz - pivot[2];
        let (sr, cr) = rx.sin_cos();
        let ry = pivot[1] + dy * cr - dz * sr;
        let rz = pivot[2] + dy * sr + dz * cr;
        [
            base.x + lx * cy - rz * sy,
            base.y + ry,
            base.z + lx * sy + rz * cy,
        ]
    };

    let torso_y = 0.75 - sneak_drop;
    let head_y = torso_y + 0.75;
    let torso_tilt = if sneaking { 0.45 } else { 0.0 };
    let pad = 0.016f32; // Outer skin layer dilation (0.25 px — matches Vanilla PlayerEntityModel).
    let head_pad = 0.031f32; // Hat dilation (0.5 px).

    // Ground contact shadow (lifted +0.015m above feet to eliminate Horizon #1440 z-fighting).
    // Emitted before `emit_tex_face` closure borrows `verts`/`indices`.
    if player.on_ground {
        let b = verts.len() as u32;
        let r = 0.36f32;
        let sh_y = 0.015;
        let light_ao_face = (0u32) | (0u32 << 4) | (0u32 << 8) | (0u32 << 11) | (255u32 << 16);
        for p in [
            [base.x - r, base.y + sh_y, base.z - r],
            [base.x - r, base.y + sh_y, base.z + r],
            [base.x + r, base.y + sh_y, base.z + r],
            [base.x + r, base.y + sh_y, base.z - r],
        ] {
            verts.push(ChunkVertex {
                pos: p,
                uv_layer: 0,
                light_ao_face,
                tint_rgb: 0x00101014,
            });
        }
        indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    // Emit one textured quad grid sampling `steve.png` rectangle `(u0, v0)` of size `(uw, vh)`.
    let mut emit_tex_face = |origin: [f32; 3],
                             right: [f32; 3],
                             down: [f32; 3],
                             pivot: [f32; 3],
                             rx: f32,
                             u0: u32,
                             v0: u32,
                             uw: u32,
                             vh: u32,
                             face: u32| {
        let light_ao_face = (sky.min(15) as u32)
            | ((blk.min(15) as u32) << 4)
            | (face << 8)
            | (3u32 << 11)
            | (255u32 << 16);
        for py in 0..vh {
            let t0 = py as f32 / vh as f32;
            let t1 = (py + 1) as f32 / vh as f32;
            for px in 0..uw {
                let rgba = assets.sample_steve_pixel(u0 + px, v0 + py);
                if rgba[3] < 128 {
                    continue;
                }
                let s0 = px as f32 / uw as f32;
                let s1 = (px + 1) as f32 / uw as f32;
                let pt = |s: f32, t: f32| {
                    xform_rot(
                        origin[0] + right[0] * s + down[0] * t,
                        origin[1] + right[1] * s + down[1] * t,
                        origin[2] + right[2] * s + down[2] * t,
                        pivot,
                        rx,
                    )
                };
                let tint = ((rgba[0] as u32) << 16) | ((rgba[1] as u32) << 8) | (rgba[2] as u32);
                let b = verts.len() as u32;
                for p in [pt(s0, t0), pt(s0, t1), pt(s1, t1), pt(s1, t0)] {
                    verts.push(ChunkVertex {
                        pos: p,
                        uv_layer: 0,
                        light_ao_face,
                        tint_rgb: tint,
                    });
                }
                indices.extend_from_slice(&[b, b + 2, b + 1, b, b + 3, b + 2]);
            }
        }
    };

    // Standard Vanilla 64x64 entity UV box layout (`tex_u, tex_v` top-left of box net).
    let mut add_skin_box = |x0: f32,
                            y0: f32,
                            z0: f32,
                            x1: f32,
                            y1: f32,
                            z1: f32,
                            pivot: [f32; 3],
                            rx: f32,
                            w: u32,
                            h: u32,
                            d: u32,
                            tu: u32,
                            tv: u32| {
        let sx = x1 - x0;
        let sy_h = y1 - y0;
        let sz = z1 - z0;
        emit_tex_face([x1, y1, z1], [-sx, 0.0, 0.0], [0.0, -sy_h, 0.0], pivot, rx, tu + d, tv + d, w, h, 2);
        emit_tex_face([x0, y1, z0], [sx, 0.0, 0.0], [0.0, -sy_h, 0.0], pivot, rx, tu + d + w + d, tv + d, w, h, 3);
        emit_tex_face([x1, y1, z0], [0.0, 0.0, sz], [0.0, -sy_h, 0.0], pivot, rx, tu, tv + d, d, h, 4);
        emit_tex_face([x0, y1, z1], [0.0, 0.0, -sz], [0.0, -sy_h, 0.0], pivot, rx, tu + d + w, tv + d, d, h, 5);
        emit_tex_face([x1, y1, z0], [-sx, 0.0, 0.0], [0.0, 0.0, sz], pivot, rx, tu + d, tv, w, d, 0);
        emit_tex_face([x1, y0, z1], [-sx, 0.0, 0.0], [0.0, 0.0, -sz], pivot, rx, tu + d + w, tv, w, d, 1);
    };

    // Head (8x8x8, UV 0,0) + Hat outer layer (UV 32,0)
    let head_piv = [0.0, head_y, 0.0];
    add_skin_box(-0.25, head_y, -0.25, 0.25, head_y + 0.50, 0.25, head_piv, head_pitch, 8, 8, 8, 0, 0);
    add_skin_box(-0.25 - head_pad, head_y - head_pad, -0.25 - head_pad, 0.25 + head_pad, head_y + 0.50 + head_pad, 0.25 + head_pad, head_piv, head_pitch, 8, 8, 8, 32, 0);

    // Body / Torso (8x12x4, UV 16,16) + Jacket outer layer (UV 16,32)
    let torso_piv = [0.0, torso_y + 0.75, 0.0];
    add_skin_box(-0.25, torso_y, -0.125, 0.25, torso_y + 0.75, 0.125, torso_piv, torso_tilt, 8, 12, 4, 16, 16);
    add_skin_box(-0.25 - pad, torso_y - pad, -0.125 - pad, 0.25 + pad, torso_y + 0.75 + pad, 0.125 + pad, torso_piv, torso_tilt, 8, 12, 4, 16, 32);

    // Right Arm (4x12x4, UV 40,16) + Right Sleeve (UV 40,32)
    let r_arm_piv = [-0.375, torso_y + 0.625, 0.0];
    add_skin_box(-0.50, torso_y, -0.125, -0.25, torso_y + 0.75, 0.125, r_arm_piv, r_arm_swing, 4, 12, 4, 40, 16);
    add_skin_box(-0.50 - pad, torso_y - pad, -0.125 - pad, -0.25 + pad, torso_y + 0.75 + pad, 0.125 + pad, r_arm_piv, r_arm_swing, 4, 12, 4, 40, 32);

    // Left Arm (4x12x4, UV 32,48) + Left Sleeve (UV 48,48)
    let l_arm_piv = [0.375, torso_y + 0.625, 0.0];
    add_skin_box(0.25, torso_y, -0.125, 0.50, torso_y + 0.75, 0.125, l_arm_piv, -arm_swing, 4, 12, 4, 32, 48);
    add_skin_box(0.25 - pad, torso_y - pad, -0.125 - pad, 0.50 + pad, torso_y + 0.75 + pad, 0.125 + pad, l_arm_piv, -arm_swing, 4, 12, 4, 48, 48);

    // Right Leg (4x12x4, UV 0,16) + Right Pants (UV 0,32)
    let leg_h = 0.75 - sneak_drop * 0.3;
    let r_leg_piv = [-0.125, leg_h, 0.0];
    add_skin_box(-0.25, 0.0, -0.125, 0.0, leg_h, 0.125, r_leg_piv, -leg_swing, 4, 12, 4, 0, 16);
    add_skin_box(-0.25 - pad, 0.0, -0.125 - pad, 0.0 + pad, leg_h + pad, 0.125 + pad, r_leg_piv, -leg_swing, 4, 12, 4, 0, 32);

    // Left Leg (4x12x4, UV 16,48) + Left Pants (UV 0,48)
    let l_leg_piv = [0.125, leg_h, 0.0];
    add_skin_box(0.0, 0.0, -0.125, 0.25, leg_h, 0.125, l_leg_piv, leg_swing, 4, 12, 4, 16, 48);
    add_skin_box(0.0 - pad, 0.0, -0.125 - pad, 0.25 + pad, leg_h + pad, 0.125 + pad, l_leg_piv, leg_swing, 4, 12, 4, 0, 48);

    (verts, indices)
}
