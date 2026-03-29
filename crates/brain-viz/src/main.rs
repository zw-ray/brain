//! # brain-viz
//!
//! 神经宇宙可视化观察器 —— 基于 wgpu 的实时 3D 渲染
//!
//! 架构：
//! - **模拟线程**：独立推进 `Universe`，按时间间隔发布 `VizPublished` 快照，与渲染解耦。
//! - **主线程**：按 `SNAPSHOT_INTERVAL_MS` 从快照刷新几何；每帧可重绘以更新相机，不阻塞模拟。
//!
//! 功能概要：小圆点神经元、突触抽样、传导光点、波动环、视觉注入箭头；交互见启动说明。

mod camera;
mod renderer;
mod view_extract;

use camera::Camera;
use glam::Vec2;
use renderer::{Renderer, SynapseVertex};
use view_extract::VizPublished;

use brain_constants::PhysicsConstants;
use brain_core::Universe;
use brain_observer::{EvalReport, EvaluationChain, UniverseSnapshot};
use brain_runner::advance_universe;
use brain_transducer_visual::{DigitCyclingVisualStimulus, DigitVisualStimulusConfig};

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::time::{SystemTime, UNIX_EPOCH};

/// 与 brain-sim 一致：扰动 RNG 与宇宙种子分离
const STIMULUS_RNG_SALT: u64 = 0x9E37_79B9_97F4_A7C5;
/// 观察拉取与模拟发布共用间隔（毫秒）：窗口不每帧重算几何，模拟不随渲染节奏步进
const SNAPSHOT_INTERVAL_MS: u64 = 100;
/// 模拟循环每次迭代休眠，避免空转占满 CPU（毫秒）
const SIM_LOOP_SLEEP_MS: u64 = 1;

use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
    Arc, Mutex,
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};

#[derive(Debug)]
enum SimCommand {
    SetPaused(bool),
    SetTicksPerBatch(u32),
}

fn simulation_thread_main(
    published: Arc<Mutex<VizPublished>>,
    cmd_rx: Receiver<SimCommand>,
    running: Arc<AtomicBool>,
    use_default: bool,
) {
    let (constants, seed) = if use_default {
        println!("[常数模式] 使用基准默认值");
        let constants = PhysicsConstants::default();
        constants.print_table(0);
        println!();
        (constants, 42u64)
    } else {
        let constants_seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let mut constants_rng = ChaCha8Rng::seed_from_u64(constants_seed);
        let constants = PhysicsConstants::randomize(&mut constants_rng);
        println!("[常数模式] 随机生成 (传入 --default 使用基准值)");
        constants.print_table(constants_seed);
        println!();
        (constants, constants_seed.wrapping_add(1))
    };
    let mut universe = Universe::new(constants, seed);
    let mut stimulus = DigitCyclingVisualStimulus::new(
        &universe.constants,
        seed.wrapping_add(STIMULUS_RNG_SALT),
        DigitVisualStimulusConfig::default(),
    );

    let mut sim_paused = false;
    let mut ticks_per_batch = 1u32;
    let mut last_stim_note: Option<String> = None;
    let mut last_centroid: Option<[f32; 3]> = None;
    let mut eval_chain = EvaluationChain::new(&universe.constants);
    eval_chain.update_centroid(&universe.entities);
    let mut eval_summary = String::new();
    let mut last_eval_report: Option<EvalReport> = None;
    let mut last_eval_round = 0u32;

    let publish_iv = Duration::from_millis(SNAPSHOT_INTERVAL_MS);
    let mut last_publish = Instant::now();
    let sleep_d = Duration::from_millis(SIM_LOOP_SLEEP_MS);

    // 首帧即有可显示状态，避免窗口打开后长时间空白
    {
        let snap = view_extract::snapshot_universe(
            &universe,
            last_stim_note.as_deref(),
            last_centroid,
            sim_paused,
            ticks_per_batch,
            &eval_summary,
            last_eval_report.as_ref(),
        );
        if let Ok(mut g) = published.lock() {
            *g = snap;
        }
    }

    while running.load(Ordering::SeqCst) {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                SimCommand::SetPaused(p) => sim_paused = p,
                SimCommand::SetTicksPerBatch(n) => {
                    ticks_per_batch = n.clamp(1, 128);
                }
            }
        }

        if !sim_paused {
            for _ in 0..ticks_per_batch {
                let meta = advance_universe(&mut universe, &mut stimulus);
                last_stim_note = meta.observe_note.clone();
                last_centroid = meta.visual_injection_centroid;

                // 喂入评估链
                eval_chain.feed_tick(
                    &universe.last_fire_events,
                    universe.current_tick.saturating_sub(1),
                    meta.observe_note.as_deref(),
                );

                // 轮次切换时打印报告
                let current_round = eval_chain.current_round();
                if current_round > last_eval_round {
                    eval_chain.update_centroid(&universe.entities);
                    let stats = universe.stats();
                    let snapshot = UniverseSnapshot {
                        tick: stats.tick,
                        neuron_count: stats.neuron_count,
                        synapse_count: stats.synapse_count,
                        energy_pool: stats.energy_pool,
                        metabolic_state: stats.metabolic_state,
                        net_flux: stats.net_flux,
                        active_waves: stats.active_waves,
                        fire_count: stats.fire_count,
                    };
                    let report = eval_chain.generate_report(&universe.entities, &snapshot);
                    report.print();
                    eval_summary = eval_chain.hud_summary();
                    last_eval_report = Some(report);
                    last_eval_round = current_round;
                }
            }
            if universe.current_tick > 0 && universe.current_tick % 50 == 0 {
                universe.reset_fire_counter();
            }
        }

        if last_publish.elapsed() >= publish_iv {
            let snap = view_extract::snapshot_universe(
                &universe,
                last_stim_note.as_deref(),
                last_centroid,
                sim_paused,
                ticks_per_batch,
                &eval_summary,
                last_eval_report.as_ref(),
            );
            if let Ok(mut g) = published.lock() {
                *g = snap;
            }
            last_publish = Instant::now();
        }

        thread::sleep(sleep_d);
    }
}

/// 应用状态（仅观察侧：无 `Universe`）
struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    camera: Camera,

    published: Option<Arc<Mutex<VizPublished>>>,
    cmd_tx: Option<Sender<SimCommand>>,
    sim_running: Option<Arc<AtomicBool>>,
    sim_join: Option<JoinHandle<()>>,

    /// 最近一次从模拟拉取的几何与统计（按 SNAPSHOT_INTERVAL_MS 更新）
    geometry_cache: VizPublished,
    last_geometry_pull: Instant,
    syn_upload_buf: Vec<SynapseVertex>,
    last_show_synapses: bool,

    mouse_orbit: bool,
    mouse_pan: bool,
    last_mouse_pos: Option<(f32, f32)>,
    cursor_pos: Option<(f32, f32)>,

    show_waves: bool,
    show_synapses: bool,

    /// 首次拿到神经元数据后自动对准质心，之后不再自动移动
    camera_auto_centered: bool,

    frame_count: u64,

    /// 是否使用默认常数（--default）
    use_default: bool,

    /// egui
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    egui_renderer: Option<egui_wgpu::Renderer>,
}

impl App {
    fn new(use_default: bool) -> Self {
        Self {
            window: None,
            renderer: None,
            camera: Camera::new(300.0, 1.0),
            published: None,
            cmd_tx: None,
            sim_running: None,
            sim_join: None,
            geometry_cache: VizPublished::default(),
            last_geometry_pull: Instant::now()
                .checked_sub(Duration::from_secs(1))
                .unwrap_or_else(Instant::now),
            syn_upload_buf: Vec::new(),
            last_show_synapses: true,
            mouse_orbit: false,
            mouse_pan: false,
            use_default,
            last_mouse_pos: None,
            cursor_pos: None,
            show_waves: true,
            show_synapses: true,
            camera_auto_centered: false,
            frame_count: 0,
            egui_ctx: {
                let ctx = egui::Context::default();
                // 加载系统中文字体，避免 CJK 字符显示为方块
                if let Some(font_bytes) = load_cjk_font() {
                    let mut fonts = egui::FontDefinitions::default();
                    fonts.font_data.insert(
                        "cjk".to_owned(),
                        egui::FontData::from_owned(font_bytes).into(),
                    );
                    // 在比例字体族首位插入，使 CJK 字形优先回退到此字体
                    fonts
                        .families
                        .entry(egui::FontFamily::Proportional)
                        .or_default()
                        .insert(1, "cjk".to_owned());
                    fonts
                        .families
                        .entry(egui::FontFamily::Monospace)
                        .or_default()
                        .push("cjk".to_owned());
                    ctx.set_fonts(fonts);
                }
                ctx
            },
            egui_state: None,
            egui_renderer: None,
        }
    }

    fn viewport_size(&self) -> Option<Vec2> {
        if let Some(renderer) = &self.renderer {
            return Some(Vec2::new(
                renderer.surface_config.width as f32,
                renderer.surface_config.height as f32,
            ));
        }
        self.window
            .as_ref()
            .map(|w| w.inner_size())
            .map(|s| Vec2::new(s.width as f32, s.height as f32))
    }

    fn rebuild_syn_upload(&mut self) {
        self.syn_upload_buf.clear();
        if self.show_synapses {
            self.syn_upload_buf
                .extend_from_slice(&self.geometry_cache.synapses);
        }
        self.syn_upload_buf
            .extend_from_slice(&self.geometry_cache.stimulus_overlay);
    }

    /// 尝试拉取模拟线程新快照；成功则更新几何缓存与线段合并缓冲
    fn maybe_pull_geometry(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_geometry_pull) < Duration::from_millis(SNAPSHOT_INTERVAL_MS)
        {
            return;
        }
        let maybe_pub = self.published.as_ref().map(Arc::clone);
        if let Some(pub_arc) = maybe_pub {
            if let Ok(guard) = pub_arc.try_lock() {
                self.geometry_cache = guard.clone();
                self.last_geometry_pull = now;
                self.rebuild_syn_upload();
                self.last_show_synapses = self.show_synapses;

                // 首次收到神经元数据时，将相机 target 对准神经元质心
                if !self.camera_auto_centered && !self.geometry_cache.neurons.is_empty() {
                    let neurons = &self.geometry_cache.neurons;
                    let inv = 1.0 / neurons.len() as f32;
                    let cx = neurons.iter().map(|n| n.center[0]).sum::<f32>() * inv;
                    let cy = neurons.iter().map(|n| n.center[1]).sum::<f32>() * inv;
                    let cz = neurons.iter().map(|n| n.center[2]).sum::<f32>() * inv;
                    self.camera.target = glam::Vec3::new(cx, cy, cz);
                    self.camera_auto_centered = true;
                }
            }
        }
    }

    fn render_frame(&mut self) {
        self.maybe_pull_geometry();

        if self.last_show_synapses != self.show_synapses {
            self.rebuild_syn_upload();
            self.last_show_synapses = self.show_synapses;
        }

        let p = &self.geometry_cache;
        let wave_slice = if self.show_waves {
            p.waves.as_slice()
        } else {
            &[]
        };

        // ---- egui 帧 ----
        let egui_input = self
            .egui_state
            .as_mut()
            .map(|st| st.take_egui_input(self.window.as_ref().unwrap()));

        let geo = &self.geometry_cache;
        let egui_full_output = if let Some(input) = egui_input {
            let full = self.egui_ctx.run(input, |ctx| {
                build_hud(ctx, geo);
            });
            Some(full)
        } else {
            None
        };

        let (primitives, textures_delta, screen_desc) =
            if let (Some(output), Some(window)) = (&egui_full_output, &self.window) {
                if let Some(st) = &mut self.egui_state {
                    st.handle_platform_output(window, output.platform_output.clone());
                }
                let primitives = self
                    .egui_ctx
                    .tessellate(output.shapes.clone(), output.pixels_per_point);
                let size = window.inner_size();
                let sd = egui_wgpu::ScreenDescriptor {
                    size_in_pixels: [size.width, size.height],
                    pixels_per_point: output.pixels_per_point,
                };
                (primitives, output.textures_delta.clone(), sd)
            } else {
                let sz = self
                    .window
                    .as_ref()
                    .map(|w| w.inner_size())
                    .unwrap_or(winit::dpi::PhysicalSize::new(1280, 800));
                (
                    vec![],
                    egui::TexturesDelta::default(),
                    egui_wgpu::ScreenDescriptor {
                        size_in_pixels: [sz.width, sz.height],
                        pixels_per_point: 1.0,
                    },
                )
            };

        if let Some(renderer) = &mut self.renderer {
            renderer.update_camera(&self.camera);
            renderer.upload_neurons(&p.neurons);
            renderer.upload_synapses(&self.syn_upload_buf);
            renderer.upload_waves(wave_slice);

            match renderer.render_scene() {
                Ok(surface_output) => {
                    // egui pass: 在 3D 场景之上叠加绘制
                    if let Some(mut egui_rend) = self.egui_renderer.take() {
                        let view = surface_output
                            .texture
                            .create_view(&wgpu::TextureViewDescriptor::default());

                        for (id, image_delta) in &textures_delta.set {
                            egui_rend.update_texture(
                                &renderer.device,
                                &renderer.queue,
                                *id,
                                image_delta,
                            );
                        }

                        let mut encoder = renderer.device.create_command_encoder(
                            &wgpu::CommandEncoderDescriptor {
                                label: Some("egui encoder"),
                            },
                        );
                        egui_rend.update_buffers(
                            &renderer.device,
                            &renderer.queue,
                            &mut encoder,
                            &primitives,
                            &screen_desc,
                        );
                        {
                            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: Some("egui pass"),
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &view,
                                    resolve_target: None,
                                    ops: wgpu::Operations {
                                        load: wgpu::LoadOp::Load,
                                        store: wgpu::StoreOp::Store,
                                    },
                                })],
                                depth_stencil_attachment: None,
                                ..Default::default()
                            });
                            let mut pass = pass.forget_lifetime();
                            egui_rend.render(&mut pass, &primitives, &screen_desc);
                        }
                        renderer.queue.submit(std::iter::once(encoder.finish()));

                        for id in &textures_delta.free {
                            egui_rend.free_texture(id);
                        }

                        self.egui_renderer = Some(egui_rend);
                    }

                    surface_output.present();
                }
                Err(wgpu::SurfaceError::Lost) => {
                    let w = renderer.surface_config.width;
                    let h = renderer.surface_config.height;
                    renderer.resize(w, h);
                }
                Err(wgpu::SurfaceError::OutOfMemory) => {
                    log::error!("GPU 内存不足！");
                }
                Err(e) => {
                    log::warn!("渲染错误: {:?}", e);
                }
            }
        }

        self.frame_count += 1;

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn shutdown_sim(&mut self) {
        if let Some(r) = &self.sim_running {
            r.store(false, Ordering::SeqCst);
        }
        self.cmd_tx.take();
        if let Some(h) = self.sim_join.take() {
            let _ = h.join();
        }
        self.sim_running = None;
        self.published = None;
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let window_attrs = Window::default_attributes()
            .with_title("Brain - 神经宇宙可视化观察器")
            .with_inner_size(PhysicalSize::new(1280u32, 800u32));

        let window = Arc::new(event_loop.create_window(window_attrs).unwrap());
        let size = window.inner_size();
        self.camera.aspect = size.width as f32 / size.height.max(1) as f32;

        let renderer = pollster::block_on(Renderer::new(window.clone()));

        let published = Arc::new(Mutex::new(VizPublished::default()));
        let sim_running = Arc::new(AtomicBool::new(true));
        let (cmd_tx, cmd_rx) = mpsc::channel::<SimCommand>();

        let pub_clone = published.clone();
        let run_clone = sim_running.clone();
        let use_default = self.use_default;
        let join = thread::spawn(move || {
            simulation_thread_main(pub_clone, cmd_rx, run_clone, use_default)
        });

        self.window = Some(window.clone());
        self.renderer = Some(renderer);
        self.published = Some(published);
        self.cmd_tx = Some(cmd_tx);
        self.sim_running = Some(sim_running);
        self.sim_join = Some(join);
        self.last_geometry_pull = Instant::now()
            .checked_sub(Duration::from_secs(2))
            .unwrap_or_else(Instant::now);

        // 初始化 egui
        let egui_state = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        self.egui_state = Some(egui_state);

        // 初始化 egui wgpu 渲染器（需要在 self.renderer 设置之后）
        if let Some(r) = &self.renderer {
            self.egui_renderer = Some(egui_wgpu::Renderer::new(
                &r.device,
                r.surface_config.format,
                None,
                1,
                false,
            ));
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        // 先让 egui 处理事件
        let egui_consumed = if let Some(st) = &mut self.egui_state {
            if let Some(window) = &self.window {
                let resp = st.on_window_event(window, &event);
                resp.consumed
            } else {
                false
            }
        } else {
            false
        };

        match event {
            WindowEvent::CloseRequested => {
                self.shutdown_sim();
                event_loop.exit();
            }

            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                    self.camera.aspect = size.width as f32 / size.height.max(1) as f32;
                }
            }

            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => match logical_key.as_ref() {
                Key::Named(NamedKey::Space) => {
                    if let Some(tx) = &self.cmd_tx {
                        let cur = self.geometry_cache.sim_paused;
                        let _ = tx.send(SimCommand::SetPaused(!cur));
                    }
                }
                Key::Character("=" | "+") => {
                    if let Some(tx) = &self.cmd_tx {
                        let n = self
                            .geometry_cache
                            .sim_ticks_per_batch
                            .saturating_mul(2)
                            .min(128);
                        let _ = tx.send(SimCommand::SetTicksPerBatch(n));
                    }
                }
                Key::Character("-") => {
                    if let Some(tx) = &self.cmd_tx {
                        let n = (self.geometry_cache.sim_ticks_per_batch / 2).max(1);
                        let _ = tx.send(SimCommand::SetTicksPerBatch(n));
                    }
                }
                Key::Character("w") => {
                    self.show_waves = !self.show_waves;
                }
                Key::Character("s") => {
                    self.show_synapses = !self.show_synapses;
                }
                Key::Character("r") => {
                    self.camera = Camera::new(300.0, self.camera.aspect);
                    self.camera_auto_centered = false; // 下次拉取时重新对准质心
                }
                Key::Named(NamedKey::Escape) => {
                    self.shutdown_sim();
                    event_loop.exit();
                }
                _ => {}
            },

            WindowEvent::MouseInput { state, button, .. } if !egui_consumed => {
                let pressed = state == ElementState::Pressed;
                match button {
                    MouseButton::Left => {
                        self.mouse_orbit = pressed;
                        if pressed {
                            self.last_mouse_pos = self.cursor_pos;
                        }
                        if !pressed && !self.mouse_pan {
                            self.last_mouse_pos = None;
                        }
                    }
                    MouseButton::Right => {
                        self.mouse_pan = pressed;
                        if pressed {
                            self.last_mouse_pos = self.cursor_pos;
                        }
                        if !pressed && !self.mouse_orbit {
                            self.last_mouse_pos = None;
                        }
                    }
                    _ => {}
                }
            }

            WindowEvent::CursorMoved { position, .. } => {
                let cx = position.x as f32;
                let cy = position.y as f32;
                self.cursor_pos = Some((cx, cy));

                if !egui_consumed && (self.mouse_orbit || self.mouse_pan) {
                    if let Some((lx, ly)) = self.last_mouse_pos {
                        let dx = cx - lx;
                        let dy = cy - ly;
                        if self.mouse_orbit {
                            if let Some(vp) = self.viewport_size() {
                                self.camera.rotate(dx, dy, Vec2::new(cx, cy), vp);
                            }
                        } else if self.mouse_pan {
                            if let Some(vp) = self.viewport_size() {
                                self.camera.pan(dx, dy, Vec2::new(lx, ly), vp);
                            }
                        }
                    }
                    self.last_mouse_pos = Some((cx, cy));
                }
            }

            WindowEvent::MouseWheel { delta, .. } if !egui_consumed => {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(pos) => pos.y as f32 / 50.0,
                };

                if let Some(vp) = self.viewport_size() {
                    let cursor = self
                        .cursor_pos
                        .map(|(x, y)| Vec2::new(x, y))
                        .unwrap_or_else(|| Vec2::new(vp.x * 0.5, vp.y * 0.5));
                    self.camera.zoom(scroll, cursor, vp);
                }
            }

            WindowEvent::RedrawRequested => {
                self.render_frame();
            }

            _ => {}
        }
    }
}

/// 尝试从操作系统加载 CJK 字体（macOS / Linux / Windows）
fn load_cjk_font() -> Option<Vec<u8>> {
    let candidates: &[&str] = &[
        // macOS
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/STHeiti Medium.ttc",
        // Linux (Noto CJK)
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJKsc-Regular.otf",
        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
        // Windows
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\simsun.ttc",
    ];
    for path in candidates {
        if let Ok(data) = std::fs::read(path) {
            log::info!("已加载 CJK 字体: {path}");
            return Some(data);
        }
    }
    log::warn!("未找到 CJK 字体，中文将显示为方块");
    None
}

/// 构建 egui HUD 面板（左上角半透明信息窗口）
fn build_hud(ctx: &egui::Context, p: &VizPublished) {
    use brain_metabolism::MetabolicState;

    let state_str = match p.metabolic_state {
        MetabolicState::Surplus => "盈余",
        MetabolicState::Steady => "稳态",
        MetabolicState::Deficit => "赤字",
    };

    egui::Area::new(egui::Id::new("hud_panel"))
        .fixed_pos(egui::pos2(10.0, 10.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(180))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.style_mut().visuals.override_text_color =
                        Some(egui::Color32::from_rgb(220, 220, 220));

                    ui.heading("Brain — 神经宇宙观察器");
                    ui.separator();

                    egui::Grid::new("hud_grid")
                        .num_columns(2)
                        .spacing([12.0, 4.0])
                        .show(ui, |ui| {
                            ui.label("Tick");
                            ui.label(format!("{}", p.tick));
                            ui.end_row();

                            ui.label("刺激");
                            ui.label(&p.stim_note);
                            ui.end_row();

                            ui.label("神经元");
                            ui.label(format!("{}", p.neuron_count));
                            ui.end_row();

                            ui.label("突触");
                            ui.label(format!("{}", p.synapse_count));
                            ui.end_row();

                            ui.label("能量");
                            ui.label(format!("{:.0}", p.energy_pool));
                            ui.end_row();

                            ui.label("代谢");
                            ui.label(state_str);
                            ui.end_row();

                            ui.label("波动");
                            ui.label(format!("{}", p.active_waves));
                            ui.end_row();

                            ui.label("模拟批");
                            ui.label(format!("×{}", p.sim_ticks_per_batch));
                            ui.end_row();

                            ui.label("视图刷新");
                            ui.label(format!("{}ms", SNAPSHOT_INTERVAL_MS));
                            ui.end_row();
                        });

                    if p.sim_paused {
                        ui.separator();
                        ui.colored_label(egui::Color32::YELLOW, "▌▌ 模拟暂停");
                    }

                    // ── 评估链详细信息 ──
                    if let Some(report) = &p.eval_report {
                        ui.separator();
                        ui.colored_label(
                            egui::Color32::from_rgb(120, 200, 255),
                            format!("评估报告 (第 {} 轮)", report.round),
                        );

                        ui.add_space(4.0);
                        ui.label("── L1 动力学体制 ──");
                        egui::Grid::new("eval_l1")
                            .num_columns(2)
                            .spacing([12.0, 2.0])
                            .show(ui, |ui| {
                                let d = &report.dynamics;
                                ui.label("分支比 σ");
                                ui.label(format!("{:.3}", d.branching_ratio));
                                ui.end_row();
                                ui.label("雪崩数");
                                ui.label(format!(
                                    "{} (均值 {:.1}, 最大 {})",
                                    d.avalanche_count, d.avalanche_mean_size, d.avalanche_max_size
                                ));
                                ui.end_row();
                                ui.label("幂律 α");
                                ui.label(match d.alpha {
                                    Some(a) => format!("{:.2}", a),
                                    None => "⚠样本不足".into(),
                                });
                                ui.end_row();
                                ui.label("自相关 τ_c");
                                ui.label(format!("{:.0} tick", d.autocorrelation_time));
                                ui.end_row();
                                ui.label("体制");
                                ui.label(d.regime);
                                ui.end_row();
                            });

                        ui.add_space(4.0);
                        ui.label("── L2 网络结构 ──");
                        egui::Grid::new("eval_l2")
                            .num_columns(2)
                            .spacing([12.0, 2.0])
                            .show(ui, |ui| {
                                let t = &report.topology;
                                ui.label("平均度 <k>");
                                ui.label(format!("{:.1}", t.mean_degree));
                                ui.end_row();
                                ui.label("E/I 比");
                                ui.label(format!("{:.1}", t.ei_ratio));
                                ui.end_row();
                                ui.label("聚类系数 C");
                                ui.label(format!("{:.3}", t.clustering_coefficient));
                                ui.end_row();
                                ui.label("路径长度 L");
                                ui.label(match t.avg_path_length {
                                    Some(v) => format!("{:.1}", v),
                                    None => "—".into(),
                                });
                                ui.end_row();
                                ui.label("小世界 σ_SW");
                                ui.label(match t.small_world_sigma {
                                    Some(v) => format!("{:.1}", v),
                                    None => "—".into(),
                                });
                                ui.end_row();
                            });

                        ui.add_space(4.0);
                        ui.label("── L3 响应张量 ──");
                        egui::Grid::new("eval_l3")
                            .num_columns(2)
                            .spacing([12.0, 2.0])
                            .show(ui, |ui| {
                                ui.label("同质性 H");
                                ui.label(format!("{:.3}", report.response.homogeneity));
                                ui.end_row();
                                ui.label("各数字发放");
                                let rates: Vec<String> = report
                                    .response
                                    .digit_rates
                                    .iter()
                                    .enumerate()
                                    .map(|(d, r)| format!("{}:{:.0}", d, r))
                                    .collect();
                                ui.label(rates.join(" "));
                                ui.end_row();
                            });

                        ui.add_space(4.0);
                        ui.label("── L4 信息含量 ──");
                        egui::Grid::new("eval_l4")
                            .num_columns(2)
                            .spacing([12.0, 2.0])
                            .show(ui, |ui| {
                                let info = &report.information;
                                ui.label("I(D; R)");
                                ui.label(match info.mutual_info {
                                    Some(mi) => format!(
                                        "{:.3} / {:.2} bit ({:.1}%)",
                                        mi,
                                        info.max_possible,
                                        info.percent.unwrap_or(0.0)
                                    ),
                                    None => "⚠ 样本不足".into(),
                                });
                                ui.end_row();
                            });

                        ui.add_space(4.0);
                        ui.label("── L5 可靠性 ──");
                        egui::Grid::new("eval_l5")
                            .num_columns(2)
                            .spacing([12.0, 2.0])
                            .show(ui, |ui| {
                                let r = &report.reliability;
                                ui.label("SNR 均值");
                                ui.label(format!("{:.1}", r.snr_mean));
                                ui.end_row();
                                ui.label("Fano 均值");
                                ui.label(format!("{:.2}", r.fano_mean));
                                ui.end_row();
                                ui.label("最稳定");
                                ui.label(format!(
                                    "d={} (SNR={:.1})",
                                    r.most_stable_digit, r.most_stable_snr
                                ));
                                ui.end_row();
                                ui.label("最不稳定");
                                ui.label(format!(
                                    "d={} (SNR={:.1})",
                                    r.least_stable_digit, r.least_stable_snr
                                ));
                                ui.end_row();
                            });

                        // 时间演化趋势
                        if !report.trends.is_empty() {
                            ui.add_space(4.0);
                            ui.label("── 时间演化 ──");
                            egui::Grid::new("eval_trends")
                                .num_columns(2)
                                .spacing([12.0, 2.0])
                                .show(ui, |ui| {
                                    for t in &report.trends {
                                        ui.label(t.name);
                                        if t.direction == "⚠样本不足" {
                                            ui.label("⚠样本不足");
                                        } else {
                                            ui.label(format!(
                                                "{:.2} → {:.2} ({})",
                                                t.first, t.last, t.direction
                                            ));
                                        }
                                        ui.end_row();
                                    }
                                });
                        }
                    } else if !p.eval_summary.is_empty() {
                        ui.separator();
                        ui.label(&p.eval_summary);
                    } else {
                        ui.separator();
                        ui.weak("评估: 等待首轮数据...");
                    }

                    ui.separator();
                    ui.weak("[空格]暂停  [+/-]批大小  [W]波动  [S]突触  [R]重置相机");
                });
        });
}

fn main() {
    env_logger::init();

    println!("╔══════════════════════════════════════════════════╗");
    println!("║      Brain - 神经宇宙可视化观察器 v0.1.0       ║");
    println!("╠══════════════════════════════════════════════════╣");
    println!("║  架构：模拟在后台线程运行；窗口仅按间隔采样状态  ║");
    println!("║  操作说明：                                      ║");
    println!("║    鼠标左键拖拽  - 旋转视角（跟随鼠标焦点）      ║");
    println!("║    鼠标右键拖拽  - 平移观察中心（跟随鼠标）      ║");
    println!("║    鼠标滚轮      - 缩放（以鼠标位置为中心）      ║");
    println!("║    空格          - 暂停/继续【模拟】（非渲染）   ║");
    println!("║    +/-           - 模拟每轮批处理 tick 数        ║");
    println!("║    W             - 切换波动显示                  ║");
    println!("║    S             - 切换突触显示                  ║");
    println!("║  神经元色=膜电位/不应期/发放；亮线+光点=突触传导中 ║");
    println!("║  青十字=视觉注入质心；橙箭头=波前朝向神经元团簇   ║");
    println!("║    R             - 重置相机                      ║");
    println!("║    Esc           - 退出                          ║");
    println!("╚══════════════════════════════════════════════════╝");
    println!();

    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(ControlFlow::Wait);

    let use_default = std::env::args().any(|a| a == "--default");

    let mut app = App::new(use_default);
    event_loop.run_app(&mut app).unwrap();
}
