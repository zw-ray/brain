//! 渲染器 —— wgpu 初始化、管线创建、帧渲染
//!
//! 神经元为实例化 billboard 圆盘（小点）；可与信号光点共用同一管线与缓冲。

use crate::camera::Camera;
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// 相机 Uniform 数据（对齐到 GPU）
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct CameraUniform {
    pub view_proj: [f32; 16],
    pub eye_pos: [f32; 3],
    pub _pad0: f32,
    pub viewport_size: [f32; 2],
    pub _pad1: [f32; 2],
}

/// 神经元实例数据
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct NeuronInstance {
    pub center: [f32; 3],
    pub _pad0: f32,
    pub color: [f32; 4],
    /// 神经元点半径（像素）
    pub radius: f32,
    pub _pad1: [f32; 3],
}

/// 突触顶点数据
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SynapseVertex {
    pub position: [f32; 3],
    pub _pad: f32,
    pub color: [f32; 4],
}

/// 波动实例数据
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct WaveInstance {
    pub center: [f32; 3],
    pub _pad0: f32,
    pub color: [f32; 4],
    pub radius: f32,
    pub thickness: f32,
    pub _pad1: [f32; 2],
}

/// GPU 渲染器
pub struct Renderer {
    pub device: Arc<wgpu::Device>,
    pub queue: Arc<wgpu::Queue>,
    pub surface: wgpu::Surface<'static>,
    pub surface_config: wgpu::SurfaceConfiguration,

    // 管线
    pub neuron_pipeline: wgpu::RenderPipeline,
    pub synapse_pipeline: wgpu::RenderPipeline,
    pub wave_pipeline: wgpu::RenderPipeline,

    // 相机 uniform
    pub camera_buffer: wgpu::Buffer,
    pub camera_bind_group: wgpu::BindGroup,

    // 深度缓冲
    pub depth_texture: wgpu::TextureView,

    // 动态缓冲区
    pub neuron_instance_buffer: wgpu::Buffer,
    pub neuron_instance_count: u32,
    pub synapse_vertex_buffer: wgpu::Buffer,
    pub synapse_vertex_count: u32,
    pub wave_instance_buffer: wgpu::Buffer,
    pub wave_instance_count: u32,

    // 最大容量
    max_neurons: u32,
    max_synapse_verts: u32,
    max_waves: u32,
}

impl Renderer {
    pub async fn new(window: Arc<winit::window::Window>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });

        let surface = instance.create_surface(window.clone()).unwrap();

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .expect("无法找到合适的 GPU 适配器");

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("brain-viz device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    ..Default::default()
                },
                None,
            )
            .await
            .expect("无法创建 GPU 设备");

        let device = Arc::new(device);
        let queue = Arc::new(queue);

        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
        };
        surface.configure(&device, &surface_config);

        // 着色器
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("brain-viz shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        // 相机 uniform buffer
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera uniform"),
            contents: bytemuck::cast_slice(&[CameraUniform {
                view_proj: glam::Mat4::IDENTITY.to_cols_array(),
                eye_pos: [0.0, 0.0, 300.0],
                _pad0: 0.0,
                viewport_size: [size.width.max(1) as f32, size.height.max(1) as f32],
                _pad1: [0.0; 2],
            }]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("camera bind group layout"),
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

        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera bind group"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        // 深度纹理
        let depth_texture = Self::create_depth_texture(&device, &surface_config);

        // ===== 神经元管线 =====
        let neuron_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("neuron pipeline layout"),
                bind_group_layouts: &[&camera_bind_group_layout],
                push_constant_ranges: &[],
            });

        let neuron_instance_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<NeuronInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // center: vec3
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // color: vec4
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // radius: f32
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        };

        let neuron_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("neuron pipeline"),
            layout: Some(&neuron_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_neuron"),
                buffers: &[neuron_instance_layout],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_neuron"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // ===== 突触管线 =====
        let synapse_vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SynapseVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        };

        let synapse_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("synapse pipeline layout"),
                bind_group_layouts: &[&camera_bind_group_layout],
                push_constant_ranges: &[],
            });

        let synapse_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("synapse pipeline"),
            layout: Some(&synapse_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_synapse"),
                buffers: &[synapse_vertex_layout],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_synapse"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // ===== 波动管线 =====
        let wave_instance_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<WaveInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Float32,
                },
                wgpu::VertexAttribute {
                    offset: 36,
                    shader_location: 8,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        };

        let wave_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("wave pipeline layout"),
            bind_group_layouts: &[&camera_bind_group_layout],
            push_constant_ranges: &[],
        });

        let wave_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("wave pipeline"),
            layout: Some(&wave_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_wave"),
                buffers: &[wave_instance_layout],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_wave"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false, // 波动半透明，不写深度
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 动态缓冲区（预分配）
        let max_neurons = 8192u32;
        let max_synapse_verts = 32768u32;
        let max_waves = 4096u32;

        let neuron_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("neuron instances"),
            size: (max_neurons as u64) * std::mem::size_of::<NeuronInstance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let synapse_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("synapse vertices"),
            size: (max_synapse_verts as u64) * std::mem::size_of::<SynapseVertex>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let wave_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("wave instances"),
            size: (max_waves as u64) * std::mem::size_of::<WaveInstance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            device,
            queue,
            surface,
            surface_config,
            neuron_pipeline,
            synapse_pipeline,
            wave_pipeline,
            camera_buffer,
            camera_bind_group,
            depth_texture,
            neuron_instance_buffer,
            neuron_instance_count: 0,
            synapse_vertex_buffer,
            synapse_vertex_count: 0,
            wave_instance_buffer,
            wave_instance_count: 0,
            max_neurons,
            max_synapse_verts,
            max_waves,
        }
    }

    fn create_depth_texture(
        device: &wgpu::Device,
        config: &wgpu::SurfaceConfiguration,
    ) -> wgpu::TextureView {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth texture"),
            size: wgpu::Extent3d {
                width: config.width,
                height: config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.surface_config.width = width;
            self.surface_config.height = height;
            self.surface.configure(&self.device, &self.surface_config);
            self.depth_texture = Self::create_depth_texture(&self.device, &self.surface_config);
        }
    }

    /// 更新相机 uniform
    pub fn update_camera(&self, camera: &Camera) {
        let vp = camera.view_proj();
        let eye = camera.eye_position();
        let uniform = CameraUniform {
            view_proj: vp.to_cols_array(),
            eye_pos: [eye.x, eye.y, eye.z],
            _pad0: 0.0,
            viewport_size: [
                self.surface_config.width.max(1) as f32,
                self.surface_config.height.max(1) as f32,
            ],
            _pad1: [0.0; 2],
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::cast_slice(&[uniform]));
    }

    /// 上传神经元实例数据
    pub fn upload_neurons(&mut self, instances: &[NeuronInstance]) {
        let count = (instances.len() as u32).min(self.max_neurons);
        self.neuron_instance_count = count;
        if count > 0 {
            self.queue.write_buffer(
                &self.neuron_instance_buffer,
                0,
                bytemuck::cast_slice(&instances[..count as usize]),
            );
        }
    }

    /// 上传突触顶点数据
    pub fn upload_synapses(&mut self, vertices: &[SynapseVertex]) {
        let count = (vertices.len() as u32).min(self.max_synapse_verts);
        self.synapse_vertex_count = count;
        if count > 0 {
            self.queue.write_buffer(
                &self.synapse_vertex_buffer,
                0,
                bytemuck::cast_slice(&vertices[..count as usize]),
            );
        }
    }

    /// 上传波动实例数据
    pub fn upload_waves(&mut self, instances: &[WaveInstance]) {
        let count = (instances.len() as u32).min(self.max_waves);
        self.wave_instance_count = count;
        if count > 0 {
            self.queue.write_buffer(
                &self.wave_instance_buffer,
                0,
                bytemuck::cast_slice(&instances[..count as usize]),
            );
        }
    }

    /// 渲染 3D 场景，返回 surface 输出供后续 egui pass 使用
    pub fn render_scene(&self) -> Result<wgpu::SurfaceTexture, wgpu::SurfaceError> {
        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("render encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.02,
                            b: 0.05,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_texture,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });

            // 1. 绘制突触（线段）
            if self.synapse_vertex_count > 0 {
                pass.set_pipeline(&self.synapse_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.synapse_vertex_buffer.slice(..));
                pass.draw(0..self.synapse_vertex_count, 0..1);
            }

            // 2. 绘制神经元（实例化 billboard）
            if self.neuron_instance_count > 0 {
                pass.set_pipeline(&self.neuron_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.neuron_instance_buffer.slice(..));
                pass.draw(0..6, 0..self.neuron_instance_count);
            }

            // 3. 绘制波动（半透明，最后绘制）
            if self.wave_instance_count > 0 {
                pass.set_pipeline(&self.wave_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.wave_instance_buffer.slice(..));
                pass.draw(0..6, 0..self.wave_instance_count);
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));

        Ok(output)
    }
}
