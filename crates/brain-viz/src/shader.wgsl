// 顶点着色器 & 片段着色器 —— 神经元（实例化点/球）、突触（线段）、波动（球壳）

// ===== 通用 Uniform =====
struct CameraUniform {
    view_proj: mat4x4<f32>,
    eye_pos: vec3<f32>,
    _pad0: f32,
    viewport_size: vec2<f32>,
    _pad1: vec2<f32>,
};
@group(0) @binding(0) var<uniform> camera: CameraUniform;

// ===== 神经元渲染（实例化 Billboard 四边形） =====
struct NeuronInstance {
    @location(5) center: vec3<f32>,
    @location(6) color: vec4<f32>,
    @location(7) radius: f32,
};

struct NeuronVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
};

// 四边形顶点（2个三角形组成）
// vertex_index: 0-5 对应两个三角形
@vertex
fn vs_neuron(@builtin(vertex_index) vi: u32, inst: NeuronInstance) -> NeuronVsOut {
    // 四边形的 4 个角偏移
    var offsets = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
    );
    let offset = offsets[vi];

    // 固定像素大小：以屏幕像素半径换算到 NDC，再映射回 clip 空间。
    let center_clip = camera.view_proj * vec4<f32>(inst.center, 1.0);
    let vw = max(camera.viewport_size.x, 1.0);
    let vh = max(camera.viewport_size.y, 1.0);
    let px_to_ndc = vec2<f32>(2.0 / vw, 2.0 / vh);
    let ndc_offset = offset * inst.radius * px_to_ndc;
    let clip_offset_xy = ndc_offset * center_clip.w;

    var out: NeuronVsOut;
    out.clip_pos = center_clip + vec4<f32>(clip_offset_xy, 0.0, 0.0);
    out.color = inst.color;
    out.uv = offset;
    return out;
}

@fragment
fn fs_neuron(in: NeuronVsOut) -> @location(0) vec4<f32> {
    // 小圆点：颜色直接反映状态，边缘抗锯齿，避免大球体光照把色相洗灰
    let dist = length(in.uv);
    let alpha = 1.0 - smoothstep(0.88, 1.0, dist);
    if alpha < 0.01 {
        discard;
    }
    let rim = 1.0 - dist;
    let lit = in.color.rgb * (0.92 + 0.08 * rim);
    return vec4<f32>(lit, in.color.a * alpha);
}

// ===== 突触渲染（线段） =====
struct SynapseVertex {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct SynapseVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_synapse(vert: SynapseVertex) -> SynapseVsOut {
    var out: SynapseVsOut;
    out.clip_pos = camera.view_proj * vec4<f32>(vert.position, 1.0);
    out.color = vert.color;
    return out;
}

@fragment
fn fs_synapse(in: SynapseVsOut) -> @location(0) vec4<f32> {
    return in.color;
}

// ===== 波动渲染（Billboard 圆环） =====
struct WaveInstance {
    @location(5) center: vec3<f32>,
    @location(6) color: vec4<f32>,
    @location(7) radius: f32,
    @location(8) thickness: f32,
};

struct WaveVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) inner_ratio: f32,
};

@vertex
fn vs_wave(@builtin(vertex_index) vi: u32, inst: WaveInstance) -> WaveVsOut {
    var offsets = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
    );
    let offset = offsets[vi];

    let outer_r = inst.radius + inst.thickness;
    let to_eye = normalize(camera.eye_pos - inst.center);
    let world_up = vec3<f32>(0.0, 1.0, 0.0);
    let right = normalize(cross(world_up, to_eye));
    let up = cross(to_eye, right);

    let world_pos = inst.center
        + right * offset.x * outer_r
        + up * offset.y * outer_r;

    var out: WaveVsOut;
    out.clip_pos = camera.view_proj * vec4<f32>(world_pos, 1.0);
    out.color = inst.color;
    out.uv = offset;
    out.inner_ratio = inst.radius / outer_r;
    return out;
}

@fragment
fn fs_wave(in: WaveVsOut) -> @location(0) vec4<f32> {
    let dist = length(in.uv);
    if dist > 1.0 || dist < in.inner_ratio {
        discard;
    }
    // 边缘柔化
    let edge_outer = smoothstep(1.0, 0.95, dist);
    let edge_inner = smoothstep(in.inner_ratio, in.inner_ratio + 0.05, dist);
    let alpha = in.color.a * edge_outer * edge_inner;
    return vec4<f32>(in.color.rgb, alpha);
}

// ===== HUD 渲染（全屏四边形 + 文字纹理） =====
struct HudVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_hud(@builtin(vertex_index) vi: u32) -> HudVsOut {
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
    );
    let pos = positions[vi];

    var out: HudVsOut;
    // 映射到 NDC 左上角区域
    out.clip_pos = vec4<f32>(pos.x * 2.0 - 1.0, 1.0 - pos.y * 2.0, 0.0, 1.0);
    out.uv = pos;
    return out;
}

@group(1) @binding(0) var hud_texture: texture_2d<f32>;
@group(1) @binding(1) var hud_sampler: sampler;

@fragment
fn fs_hud(in: HudVsOut) -> @location(0) vec4<f32> {
    return textureSample(hud_texture, hud_sampler, in.uv);
}
