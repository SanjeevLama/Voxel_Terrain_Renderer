use glam::{Mat4, Vec3, Vec4};
use noise::{NoiseFn, Perlin};
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::camera::{Camera, CameraUniform};
use crate::chunk::{Chunk, VOXEL_SIZE, WORLD_SIZE};
use crate::chunk_generator_thread::{Answer, Task};
use crate::fog::Fog;
use crate::instance::Instance;
use crate::light::Light;
use crate::matter::Matter;
use crate::sky::sky_vertex::SkyVertex;
use crate::sun::sun_vertex::SunVertex;
use crate::text::TextRendererWrapper;
use crate::vertex::Vertex;

pub struct State {
    pub window: Arc<Window>,
    pub _instance: wgpu::Instance,
    pub surface: wgpu::Surface<'static>,
    pub surface_config: wgpu::SurfaceConfiguration,
    pub _adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,

    // for 3D (depth texture)
    pub depth_texture_view: wgpu::TextureView,

    // camera details
    pub camera: Camera,
    pub camera_buffer: wgpu::Buffer,
    pub camera_bind_group: wgpu::BindGroup,

    // light details
    pub light: Light,
    pub _light_buffer: wgpu::Buffer,
    pub light_bind_group: wgpu::BindGroup,

    // chunks
    pub chunks: Vec<Chunk>,
    pub chunk_ids: HashMap<(i32, i32, i32), u32>,

    // text render
    text_render: TextRendererWrapper,

    // pipeline
    pub render_pipeline: wgpu::RenderPipeline,

    // FPS tracking
    pub last_update: Instant,
    pub frame_count: u32,
    pub fps: f32,

    // thread sender and receiver
    pub main_sender: Sender<Task>,
    pub main_receiver: Receiver<Answer>,

    // player position in chunk
    pub player_position: Vec3,

    // requested chunks
    pub requested_chunks: HashSet<(i32, i32, i32)>,

    // sun information
    pub sun_vertex_buffer: wgpu::Buffer,
    pub sun_index_buffer: wgpu::Buffer,
    pub sun_instance_buffer: wgpu::Buffer,
    pub sun_bind_group: wgpu::BindGroup,
    pub sun_render_pipeline: wgpu::RenderPipeline,

    // sky information
    pub sky_vertex_buffer: wgpu::Buffer,
    pub sky_index_buffer: wgpu::Buffer,
    pub sky_render_pipeline: wgpu::RenderPipeline,

    // fog information
    pub _fog: Fog,
    pub _fog_uniform_buffer: wgpu::Buffer,
    pub fog_bind_group: wgpu::BindGroup,
}

impl State {
    pub async fn new(window: Arc<Window>) -> State {
        // instance creation
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        // surface creation
        let surface = instance.create_surface(window.clone()).unwrap();

        // adapter creation
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .unwrap();

        // device and queue creation
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();

        // get surface capability
        let surface_caps = surface.get_capabilities(&adapter);

        // configure the surface
        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_caps.formats[0],
            width: window.inner_size().width,
            height: window.inner_size().height,
            present_mode: surface_caps.present_modes[0],
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };

        // apply the configuration to the surface
        surface.configure(&device, &surface_config);

        // creating depth texture
        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            size: wgpu::Extent3d {
                width: surface_config.width,
                height: surface_config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float, // depth format
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            label: Some("Depth Texture"),
        });

        // creating depth texture view
        let depth_texture_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // load the shader
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(".././assets/shaders/cube_shader.wgsl").into(),
            ),
        });

        let sun_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sun shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(".././assets/shaders/sun_shader.wgsl").into(),
            ),
        });

        let sky_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sun shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!(".././assets/shaders/sky_shader.wgsl").into(),
            ),
        });

        // creating camera information for projection and view matrix
        let camera = Camera {
            aspect: window.inner_size().width as f32 / window.inner_size().height as f32,
            eye: (0.0, 80.0, 2.0).into(),
            target: (0.0, 80.0, -1.0).into(),
            up: glam::Vec3::Y,
            fov: 45.0_f32.to_radians(),
            near: 0.1,
            far: 200.0,
            yaw: -PI / 2.0,
            pitch: 0.0,
            left_pressed: false,
        };

        // creating camera uniform data
        let camera_uniform = CameraUniform {
            position: camera.eye.to_array(),
            _padding1: 0,
            view_matrix: camera.view_matrix().to_cols_array_2d(),
            vp: (camera.projection_matrix() * camera.view_matrix()).to_cols_array_2d(),
            _padding2: [0.0; 2],
            aspect: camera.aspect,
            fov: camera.fov,
        };

        // creating uniform buffer so gpu can use camera uniform data
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Camera Buffer"),
            contents: bytemuck::cast_slice(&[camera_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // creating bind group layout for camera uniform buffer
        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("camera_bind_group_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // creating bind group
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera_bind_group"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        // creating light data
        let light = Light {
            direction: [-1.0, -1.0, 0.0],
            _padding1: 0,
            color: [1.0, 0.9765, 0.9020],
            _padding2: 0,
            ambient: [0.4; 3],
            _padding3: 0,
            diffuse: [0.5; 3],
            _padding4: 0,
            specular: [0.5; 3],
            _padding5: 0,
        };

        // creating light uniform buffer
        let light_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Light Buffer"),
            contents: bytemuck::cast_slice(&[light]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // creating light uniform bind group layout
        let light_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("light_bind_group_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        // creating light bind group
        let light_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("light_bind_group"),
            layout: &light_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: light_buffer.as_entire_binding(),
            }],
        });

        let chunks: Vec<Chunk> = Vec::new();
        let chunk_ids: HashMap<(i32, i32, i32), u32> = HashMap::new();

        let (worker_sender, main_receiver) = mpsc::channel();
        let (main_sender, worker_receiver) = mpsc::channel();

        let worker_device = device.clone();

        std::thread::Builder::new()
            .name("chunk_generator".to_string())
            .spawn(move || {
                let perlin = Perlin::new(1);

                for task in worker_receiver {
                    match task {
                        Task::GenerateChunks { chunk_ids } => {
                            let mut vertices: Vec<Vertex> = Vec::new();
                            let mut indices: Vec<u32> = Vec::new();

                            for (x, y, z) in chunk_ids.into_iter() {
                                let mut chunk = Chunk::new((x, y, z));

                                let mut height_map: HashMap<(i32, i32), i32> = HashMap::new();

                                for x1 in 0..WORLD_SIZE {
                                    for z1 in 0..WORLD_SIZE {
                                        let global_x = x * WORLD_SIZE as i32 + x1 as i32;
                                        let global_z = z * WORLD_SIZE as i32 + z1 as i32;

                                        let val = perlin.get([
                                            global_x as f64 / 150.0,
                                            global_z as f64 / 150.0,
                                        ]);
                                        let total_terrain_height =
                                            ((val + 1.0) * 55.0 + 10.0) as i32;

                                        height_map
                                            .insert((x1 as i32, z1 as i32), total_terrain_height);

                                        for y1 in 0..WORLD_SIZE {
                                            let global_y = (y * WORLD_SIZE as i32) + y1 as i32;

                                            if global_y < total_terrain_height {
                                                chunk.world_data[x1][y1][z1] = Matter::Solid;
                                            } else {
                                                chunk.world_data[x1][y1][z1] = Matter::Air;
                                            }
                                        }
                                    }
                                }

                                chunk.create_tree(&height_map, y, 15);

                                chunk.greedy_mesh(&mut vertices, &mut indices);

                                if !vertices.is_empty() {
                                    let vertex_buffer = worker_device.create_buffer_init(
                                        &wgpu::util::BufferInitDescriptor {
                                            label: Some("Vertex buffer"),
                                            contents: bytemuck::cast_slice(&vertices),
                                            usage: wgpu::BufferUsages::VERTEX,
                                        },
                                    );

                                    let index_buffer = worker_device.create_buffer_init(
                                        &wgpu::util::BufferInitDescriptor {
                                            label: Some("Index buffer"),
                                            contents: bytemuck::cast_slice(&indices),
                                            usage: wgpu::BufferUsages::INDEX,
                                        },
                                    );

                                    let chunk_instance = Instance::new(
                                        x as f32 * WORLD_SIZE as f32 * VOXEL_SIZE,
                                        y as f32 * WORLD_SIZE as f32 * VOXEL_SIZE,
                                        z as f32 * WORLD_SIZE as f32 * VOXEL_SIZE,
                                    );
                                    let instance_buffer = worker_device.create_buffer_init(
                                        &wgpu::util::BufferInitDescriptor {
                                            label: Some("Instance Buffer"),
                                            contents: bytemuck::bytes_of(&chunk_instance),
                                            usage: wgpu::BufferUsages::VERTEX
                                                | wgpu::BufferUsages::COPY_DST,
                                        },
                                    );

                                    chunk.vertex_buffer = Some(vertex_buffer);
                                    chunk.index_buffer = Some(index_buffer);
                                    chunk.indices_count = indices.len() as u32;
                                    chunk.position = Some(instance_buffer);
                                }

                                vertices.clear();
                                indices.clear();

                                worker_sender
                                    .send(Answer::TerrainGeneratedChunk {
                                        chunk: ((x, y, z), chunk),
                                    })
                                    .ok();
                            }
                        }
                        Task::Shutdown => {
                            break;
                        }
                    }
                }
            })
            .unwrap();

        let chunk_area = WORLD_SIZE as f32 * VOXEL_SIZE;

        let player_position = (camera.eye / Vec3::new(chunk_area, chunk_area, chunk_area)).floor();

        let mut requested_chunks = HashSet::new();

        let mut initial_chunks: Vec<(i32, i32, i32)> = Vec::new();

        for x in (player_position.x as i32 - 5)..(player_position.x as i32 + 5) {
            for z in (player_position.z as i32 - 5)..(player_position.z as i32 + 5) {
                for y in 0..5 {
                    initial_chunks.push((x, y, z));
                    requested_chunks.insert((x, y, z));
                }
            }
        }

        main_sender
            .send(Task::GenerateChunks {
                chunk_ids: initial_chunks,
            })
            .unwrap();

        let text_render = TextRendererWrapper::new(&device, &queue, surface_caps.formats[0]);

        // sun information
        let sun_vertices: [SunVertex; 4] = [
            SunVertex {
                position: [-1.0, 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 0.0],
            },
            SunVertex {
                position: [-1.0, -1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0, 1.0],
            },
            SunVertex {
                position: [1.0, -1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [1.0, 1.0],
            },
            SunVertex {
                position: [1.0, 1.0, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [1.0, 0.0],
            },
        ];

        let sun_indices = [0, 1, 2, 0, 2, 3];

        let sun_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Vertex buffer"),
            contents: bytemuck::cast_slice(&sun_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let sun_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Index buffer"),
            contents: bytemuck::cast_slice(&sun_indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        let sun_instance = Instance::new(0.0, 20.0, -5.0);

        let sun_instance_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Instance Buffer"),
            contents: bytemuck::bytes_of(&sun_instance),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });

        let sun_image = image::open("./assets/images/sun.png").unwrap().to_rgba8();
        let dimension = sun_image.dimensions();

        let sun_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun_texture"),
            size: wgpu::Extent3d {
                width: dimension.0,
                height: dimension.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &sun_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &sun_image,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * dimension.0),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: dimension.0,
                height: dimension.1,
                depth_or_array_layers: 1,
            },
        );

        let sun_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sun_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let sun_texture_view = sun_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let sun_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("sun_bind_group_layout"),
                entries: &[
                    // sampler binding
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    // texture binding
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });

        let sun_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sun_bind_group"),
            layout: &sun_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&sun_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&sun_texture_view),
                },
            ],
        });

        let sun_render_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sun pipeline layout"),
                bind_group_layouts: &[
                    &camera_bind_group_layout,
                    &light_bind_group_layout,
                    &sun_bind_group_layout,
                ],
                ..Default::default()
            });

        let sun_render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Sun Render Pipeline"),
            layout: Some(&sun_render_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &sun_shader,
                entry_point: Some("vs_main"),
                buffers: &[SunVertex::desc(), Instance::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &sun_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_config.format,
                    blend: Some(wgpu::BlendState {
                        alpha: wgpu::BlendComponent::REPLACE,
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less, // smaller depth = closer
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let sky_vertices = [
            SkyVertex {
                position: [-1.0, 1.0],
            },
            SkyVertex {
                position: [-1.0, -1.0],
            },
            SkyVertex {
                position: [1.0, -1.0],
            },
            SkyVertex {
                position: [1.0, 1.0],
            },
        ];

        let sky_indices = [0, 1, 2, 0, 2, 3];

        let sky_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Vertex buffer"),
            contents: bytemuck::cast_slice(&sky_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let sky_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Index buffer"),
            contents: bytemuck::cast_slice(&sky_indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        let sky_render_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sky pipeline layout"),
                bind_group_layouts: &[&camera_bind_group_layout],
                ..Default::default()
            });

        let sky_render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky Render Pipeline"),
            layout: Some(&sky_render_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &sky_shader,
                entry_point: Some("vs_main"),
                buffers: &[SkyVertex::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &sky_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_config.format,
                    blend: Some(wgpu::BlendState {
                        alpha: wgpu::BlendComponent::REPLACE,
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::SrcAlpha,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let fog = Fog {
            color: [0.0; 3],
            density: 0.025,
        };

        let fog_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fog uniform buffer"),
            contents: bytemuck::cast_slice(&[fog]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let fog_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("fog_bind_group_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let fog_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fog_bind_group"),
            layout: &fog_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: fog_uniform_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Pipeline Layout"),
            bind_group_layouts: &[
                &camera_bind_group_layout,
                &light_bind_group_layout,
                &fog_bind_group_layout,
            ],
            ..Default::default()
        });

        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), Instance::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less, // smaller depth = closer
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Self {
            window,
            _instance: instance,
            surface,
            surface_config,
            _adapter: adapter,
            device,
            queue,
            depth_texture_view,
            camera: camera,
            camera_buffer: camera_buffer,
            camera_bind_group,
            light,
            _light_buffer: light_buffer,
            light_bind_group,
            chunks,
            chunk_ids,
            text_render,
            render_pipeline,
            last_update: Instant::now(),
            frame_count: 0,
            fps: 0.0,
            main_sender,
            main_receiver,
            player_position,
            requested_chunks,
            sun_vertex_buffer,
            sun_index_buffer,
            sun_instance_buffer,
            sun_bind_group,
            sun_render_pipeline,
            sky_vertex_buffer,
            sky_index_buffer,
            sky_render_pipeline,
            _fog: fog,
            _fog_uniform_buffer: fog_uniform_buffer,
            fog_bind_group,
        }
    }

    pub fn render(&mut self) -> Result<(), wgpu::SurfaceError> {
        // get frame where we can draw
        let output = self.surface.get_current_texture()?;
        // create view for the frame
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        // create command encoder
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        self.text_render
            .prepare(&self.device, &self.queue, &self.surface_config, &self.fps);

        // render pass for sky, terrain chunks, and sun
        {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_texture_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });

            rp.set_pipeline(&self.sky_render_pipeline);
            rp.set_bind_group(0, &self.camera_bind_group, &[]);
            rp.set_vertex_buffer(0, self.sky_vertex_buffer.slice(..));
            rp.set_index_buffer(self.sky_index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            rp.draw_indexed(0..6, 0, 0..1); //

            // give pipeline to use
            rp.set_pipeline(&self.render_pipeline);
            // set camera bind group
            rp.set_bind_group(0, &self.camera_bind_group, &[]);
            // set light bind group
            rp.set_bind_group(1, &self.light_bind_group, &[]);
            // set fog bind gropu
            rp.set_bind_group(2, &self.fog_bind_group, &[]);

            for chunk in self.chunks.iter() {
                if chunk.vertex_buffer.is_some() {
                    // set vertex buffer
                    rp.set_vertex_buffer(0, chunk.vertex_buffer.as_ref().unwrap().slice(..));
                    // set index buffer
                    rp.set_index_buffer(
                        chunk.index_buffer.as_ref().unwrap().slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    // set instance buffer
                    rp.set_vertex_buffer(1, chunk.position.as_ref().unwrap().slice(..));
                    // draw
                    rp.draw_indexed(0..chunk.indices_count, 0, 0..1);
                }
            }

            // for rendering sun
            // replacing previous render pipeline with sun pipeline
            rp.set_pipeline(&self.sun_render_pipeline);
            // adding sun bind group
            rp.set_bind_group(2, &self.sun_bind_group, &[]);
            // set vertex buffer
            rp.set_vertex_buffer(0, self.sun_vertex_buffer.slice(..));
            // set index buffer
            rp.set_index_buffer(self.sun_index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            // set instance buffer
            rp.set_vertex_buffer(1, self.sun_instance_buffer.slice(..));
            // draw
            rp.draw_indexed(0..6, 0, 0..1);
        }

        // render pass for text
        {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Text Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });

            self.text_render
                .text_renderer
                .render(&self.text_render.atlas, &self.text_render.viewport, &mut rp)
                .unwrap();
        }

        // submitting render pass work to the gpu
        self.queue.submit(std::iter::once(encoder.finish()));
        // presenting the outcome from the gpu
        output.present();
        // returning empty value
        Ok(())
    }

    pub fn update(&mut self) {
        // fps update
        self.frame_count += 1;

        let now = Instant::now();
        let delta = now - self.last_update;

        if delta >= Duration::from_secs(1) {
            self.fps = self.frame_count as f32 / delta.as_secs_f32();
            self.frame_count = 0;
            self.last_update = now;
        }

        // camera update
        let camera = CameraUniform {
            position: self.camera.eye.to_array(),
            _padding1: 0,
            view_matrix: self.camera.view_matrix().to_cols_array_2d(),
            vp: (self.camera.projection_matrix() * self.camera.view_matrix()).to_cols_array_2d(),
            _padding2: [0.0; 2],
            aspect: self.camera.aspect,
            fov: self.camera.fov,
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::cast_slice(&[camera]));

        let chunk_area = WORLD_SIZE as f32 * VOXEL_SIZE;

        // get player location
        let new_player_position =
            (self.camera.eye / Vec3::new(chunk_area, chunk_area, chunk_area)).floor();

        // get chunk from worker thread
        while let Ok(answer) = self.main_receiver.try_recv() {
            match answer {
                Answer::TerrainGeneratedChunk { chunk } => {
                    self.requested_chunks.remove(&chunk.0);

                    let dx = (chunk.0.0 - new_player_position.x as i32).abs();
                    let dz = (chunk.0.2 - new_player_position.z as i32).abs();

                    if dx <= 8 && dz <= 8 {
                        self.chunks.push(chunk.1);
                        self.chunk_ids
                            .insert(chunk.0, (self.chunks.len() - 1) as u32);
                    }
                }
            }
        }

        if new_player_position.x != self.player_position.x
            || new_player_position.z != self.player_position.z
        {
            let mut new_chunks: HashSet<(i32, i32, i32)> = HashSet::new();

            for x in (new_player_position.x as i32 - 5)..(new_player_position.x as i32 + 5) {
                for z in (new_player_position.z as i32 - 5)..(new_player_position.z as i32 + 5) {
                    for y in 0..5 {
                        new_chunks.insert((x, y, z));
                    }
                }
            }

            let old_chunks: HashSet<(i32, i32, i32)> = self.chunk_ids.keys().copied().collect();

            let subtract_chunks: Vec<(i32, i32, i32)> = old_chunks
                .iter()
                .filter(|coordinte| !new_chunks.contains(coordinte))
                .copied()
                .collect();

            for (x, y, z) in subtract_chunks.into_iter() {
                if let Some(&index) = self.chunk_ids.get(&(x, y, z)) {
                    let last = (self.chunks.len() - 1) as u32;

                    if index != last {
                        self.chunks.swap(index as usize, last as usize);

                        let moved_chunk = &self.chunks[index as usize];
                        self.chunk_ids.insert(moved_chunk.coordinate, index);
                    }

                    self.chunks.pop();
                    self.chunk_ids.remove(&(x, y, z));
                }
            }

            let add_chunks: Vec<(i32, i32, i32)> = new_chunks
                .into_iter()
                .filter(|coordinate| {
                    !old_chunks.contains(coordinate) && !self.requested_chunks.contains(coordinate)
                })
                .collect();

            for coordinates in add_chunks.iter() {
                self.requested_chunks.insert(*coordinates);
            }

            self.main_sender
                .send(Task::GenerateChunks {
                    chunk_ids: add_chunks,
                })
                .unwrap();
        }

        // update player location
        self.player_position = new_player_position;

        // rotating sun toward the camera
        let camera_rotation = Mat4::from_cols(
            self.camera.view_matrix().col(0),
            self.camera.view_matrix().col(1),
            self.camera.view_matrix().col(2),
            Vec4::W,
        );
        let sun_rotation = camera_rotation.transpose();

        let sun_direction = -(Vec3::from(self.light.direction).normalize());
        let sun_distance = 99.0;

        let sun_angular_size_rad = 10.0_f32.to_radians();
        let sun_scale = sun_distance * sun_angular_size_rad.tan();

        let sun_model = (Mat4::from_translation(self.camera.eye + sun_direction * sun_distance)
            * Mat4::from_scale(Vec3::splat(sun_scale))
            * sun_rotation)
            .to_cols_array_2d();

        self.queue.write_buffer(
            &self.sun_instance_buffer,
            0,
            bytemuck::cast_slice(&[sun_model]),
        );
    }

    pub fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            // updating surface
            self.surface_config.width = new_size.width;
            self.surface_config.height = new_size.height;
            self.surface.configure(&self.device, &self.surface_config);

            // updating camera
            self.camera.aspect = new_size.width as f32 / new_size.height as f32;

            // updating depth texture
            let depth_texture = self.device.create_texture(&wgpu::wgt::TextureDescriptor {
                label: Some("Depth texture"),
                size: wgpu::Extent3d {
                    width: self.surface_config.width,
                    height: self.surface_config.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.depth_texture_view =
                depth_texture.create_view(&wgpu::TextureViewDescriptor::default());
        }
    }
}
