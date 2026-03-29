//! 从 `Universe` 构建可视化几何体——供模拟线程调用，与观察窗口解耦。

use crate::renderer::{NeuronInstance, SynapseVertex, WaveInstance};

use brain_core::Universe;
use brain_entity::{Neuron, Synapse};
use brain_field::{FieldType, Vec3 as FieldVec3};
use brain_metabolism::MetabolicState;
use brain_observer::EvalReport;

/// 递质类型 → 颜色映射
const TRANSMITTER_COLORS: [[f32; 3]; 8] = [
    [0.2, 0.8, 1.0],
    [1.0, 0.4, 0.2],
    [0.4, 1.0, 0.3],
    [1.0, 0.3, 0.8],
    [1.0, 1.0, 0.2],
    [0.5, 0.3, 1.0],
    [1.0, 0.6, 0.4],
    [0.3, 0.8, 0.7],
];

const NEURON_DOT_RADIUS: f32 = 2.0;
const SIGNAL_PULSE_RADIUS: f32 = 2.5;
const MAX_DRAWN_SYNAPSES: usize = 2400;
const MAX_DISPLAY_WAVES: usize = 512;
const MAX_WAVES_NEAR_NEURAL: usize = 360;
const MAX_WAVES_FAR_ORIGIN: usize = 18;
const FAR_ORIGIN_MARGIN: f32 = 22.0;
const MAX_SIGNAL_PULSES: usize = 4096;

#[derive(Clone, Copy)]
struct WaveDrawCand {
    idx: usize,
    far_origin: bool,
    amp: f32,
    shell_gap: f32,
}

#[inline]
fn mix_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn wave_shell_may_reach_neural_cloud(
    wave_origin: &FieldVec3,
    front_radius: f32,
    wave_speed: f32,
    neural_center: &FieldVec3,
    neural_cover_r: f32,
) -> bool {
    let d = wave_origin.distance(neural_center);
    let band = wave_speed.max(1.0) * 1.35;
    let gap = (d - front_radius).abs();
    gap <= neural_cover_r + band
}

#[inline]
fn cross_field(a: &FieldVec3, b: &FieldVec3) -> FieldVec3 {
    FieldVec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// 模拟线程发布的一帧观察数据（与 wgpu 无关，可克隆到主线程）
#[derive(Clone)]
pub struct VizPublished {
    pub neurons: Vec<NeuronInstance>,
    pub synapses: Vec<SynapseVertex>,
    pub stimulus_overlay: Vec<SynapseVertex>,
    pub waves: Vec<WaveInstance>,
    pub tick: u64,
    pub stim_note: String,
    pub neuron_count: usize,
    pub synapse_count: usize,
    pub energy_pool: f64,
    pub metabolic_state: MetabolicState,
    pub active_waves: usize,
    pub sim_paused: bool,
    pub sim_ticks_per_batch: u32,
    pub eval_summary: String,
    pub eval_report: Option<EvalReport>,
}

impl Default for VizPublished {
    fn default() -> Self {
        Self {
            neurons: Vec::new(),
            synapses: Vec::new(),
            stimulus_overlay: Vec::new(),
            waves: Vec::new(),
            tick: 0,
            stim_note: String::new(),
            neuron_count: 0,
            synapse_count: 0,
            energy_pool: 0.0,
            metabolic_state: MetabolicState::Steady,
            active_waves: 0,
            sim_paused: false,
            sim_ticks_per_batch: 1,
            eval_summary: String::new(),
            eval_report: None,
        }
    }
}

fn neuron_state_rgba(
    tick: u64,
    constants: &brain_constants::PhysicsConstants,
    neuron: &Neuron,
) -> [f32; 4] {
    let v_rest = constants.resting_potential;
    let span = (neuron.threshold - v_rest).max(0.04);
    let charge = ((neuron.membrane_potential - v_rest) / span).clamp(0.0, 1.0);

    let tt = neuron.transmitter_type % TRANSMITTER_COLORS.len();
    let type_tint = TRANSMITTER_COLORS[tt];
    let type_mix = if neuron.excitatory { 0.22 } else { 0.12 };

    if neuron.refractory_remaining > 0 {
        let base = [0.38, 0.36, 0.48];
        let rgb = mix_rgb(base, type_tint, type_mix * 0.5);
        return [rgb[0], rgb[1], rgb[2], 1.0];
    }

    if let Some(last) = neuron.last_fire_tick {
        let age = tick.saturating_sub(last) as f32;
        if age <= 12.0 {
            let flash = (1.0 - age / 12.0).clamp(0.0, 1.0);
            let hot = [1.0, 0.92, 0.55];
            let rest_base = mix_rgb([0.25, 0.45, 0.85], type_tint, type_mix);
            let rgb = mix_rgb(rest_base, hot, flash);
            return [rgb[0].min(1.0), rgb[1].min(1.0), rgb[2].min(1.0), 1.0];
        }
    }

    let syn_mag = neuron.synaptic_input.abs().min(1.5) / 1.5;
    let field_mag = neuron.field_input.abs().min(2.0) / 2.0;
    let drive = (syn_mag * 0.85 + field_mag * 0.35).clamp(0.0, 1.0);

    let cool = [0.2, 0.55, 0.95];
    let warm = [0.95, 0.72, 0.2];
    let near_fire = [0.98, 0.35, 0.28];
    let mut rgb = mix_rgb(cool, warm, charge.powf(0.85));
    if charge > 0.82 {
        rgb = mix_rgb(rgb, near_fire, (charge - 0.82) / 0.18);
    }
    rgb = mix_rgb(rgb, type_tint, type_mix);

    let e = neuron.energy.clamp(0.0, 1.0);
    let dim = 0.35 + 0.65 * e;
    let drive_glow = [0.15, 0.9, 0.55];
    rgb = mix_rgb(
        [rgb[0] * dim, rgb[1] * dim, rgb[2] * dim],
        drive_glow,
        drive * 0.55,
    );

    [rgb[0].min(1.0), rgb[1].min(1.0), rgb[2].min(1.0), 1.0]
}

fn extract_neuron_instances(universe: &Universe) -> Vec<NeuronInstance> {
    let tick = universe.current_tick;
    let n = universe.entities.neuron_count();
    let mut instances = Vec::with_capacity(n);
    for neuron in universe.entities.neurons() {
        let rgba = neuron_state_rgba(tick, &universe.constants, neuron);
        instances.push(NeuronInstance {
            center: [neuron.position.x, neuron.position.y, neuron.position.z],
            _pad0: 0.0,
            color: rgba,
            radius: NEURON_DOT_RADIUS,
            _pad1: [0.0; 3],
        });
    }
    instances
}

fn extract_signal_pulse_instances(universe: &Universe) -> Vec<NeuronInstance> {
    let tick = universe.current_tick;
    let mut out = Vec::new();

    for synapse in universe.entities.synapses() {
        if out.len() >= MAX_SIGNAL_PULSES {
            break;
        }
        let Some(pre) = universe.entities.get_neuron(synapse.pre) else {
            continue;
        };
        let Some(post) = universe.entities.get_neuron(synapse.post) else {
            continue;
        };
        let Some(fire_tick) = pre.last_fire_tick else {
            continue;
        };
        let dt = tick.saturating_sub(fire_tick);
        if dt == 0 || dt > synapse.delay as u64 {
            continue;
        }

        let delay = synapse.delay.max(1) as f32;
        let t = (dt as f32 / delay).clamp(0.0, 1.0);
        let p1 = pre.position;
        let p2 = post.position;
        let cx = p1.x + (p2.x - p1.x) * t;
        let cy = p1.y + (p2.y - p1.y) * t;
        let cz = p1.z + (p2.z - p1.z) * t;

        let k = synapse.transmitter_type % TRANSMITTER_COLORS.len();
        let mut rgb = TRANSMITTER_COLORS[k];
        let brighten = 0.35 + 0.65 * t;
        rgb = [rgb[0] * brighten, rgb[1] * brighten, rgb[2] * brighten];
        out.push(NeuronInstance {
            center: [cx, cy, cz],
            _pad0: 0.0,
            color: [rgb[0].min(1.0), rgb[1].min(1.0), rgb[2].min(1.0), 1.0],
            radius: SIGNAL_PULSE_RADIUS,
            _pad1: [0.0; 3],
        });
    }
    out
}

fn synapse_draw_rank(universe: &Universe, synapse: &Synapse, tick: u64) -> i32 {
    let Some(pre_n) = universe.entities.get_neuron(synapse.pre) else {
        return 0;
    };
    let in_transit = pre_n
        .last_fire_tick
        .map(|ft| {
            let dt = tick.saturating_sub(ft);
            dt > 0 && dt <= synapse.delay as u64
        })
        .unwrap_or(false);
    let wn = synapse
        .weight
        .clamp(universe.constants.min_weight, universe.constants.max_weight);
    let w_mag = wn.abs();
    let mut r = (synapse.activity * 4096.0) as i32 + (w_mag * 768.0) as i32;
    if synapse.consolidated {
        r += 600;
    }
    if in_transit {
        r += 5_000_000;
    }
    r
}

fn push_synapse_vertices(
    universe: &Universe,
    synapse: &Synapse,
    tick: u64,
    vertices: &mut Vec<SynapseVertex>,
) {
    let pre = universe.entities.get_neuron(synapse.pre);
    let post = universe.entities.get_neuron(synapse.post);
    let (Some(pre_n), Some(post_n)) = (pre, post) else {
        return;
    };
    let p1 = pre_n.position;
    let p2 = post_n.position;

    let k = synapse.transmitter_type % TRANSMITTER_COLORS.len();
    let mut rgb = TRANSMITTER_COLORS[k];
    let wn = synapse
        .weight
        .clamp(universe.constants.min_weight, universe.constants.max_weight);
    let w_mag = wn.abs();
    let weight_shade = 0.45 + 0.55 * w_mag;
    rgb = [
        rgb[0] * weight_shade,
        rgb[1] * weight_shade,
        rgb[2] * weight_shade,
    ];
    if wn < 0.0 {
        rgb = mix_rgb(rgb, [0.55, 0.65, 1.0], 0.35);
    }

    let in_transit = pre_n
        .last_fire_tick
        .map(|ft| {
            let dt = tick.saturating_sub(ft);
            dt > 0 && dt <= synapse.delay as u64
        })
        .unwrap_or(false);

    if synapse.consolidated {
        rgb = mix_rgb(rgb, [1.0, 0.85, 0.4], 0.2);
    }

    let mut alpha = (0.10 + synapse.activity * 0.32) * (0.35 + 0.65 * w_mag);
    if in_transit {
        alpha *= 2.4;
        rgb = mix_rgb(rgb, [1.0, 1.0, 1.0], 0.5);
    }
    let alpha = alpha.clamp(0.05, 0.78);
    let color = [rgb[0].min(1.0), rgb[1].min(1.0), rgb[2].min(1.0), alpha];

    vertices.push(SynapseVertex {
        position: [p1.x, p1.y, p1.z],
        _pad: 0.0,
        color,
    });
    vertices.push(SynapseVertex {
        position: [p2.x, p2.y, p2.z],
        _pad: 0.0,
        color,
    });
}

fn extract_synapse_vertices(universe: &Universe) -> Vec<SynapseVertex> {
    let tick = universe.current_tick;
    let syn_list: Vec<&Synapse> = universe.entities.synapses().collect();
    let n = syn_list.len();
    if n == 0 {
        return Vec::new();
    }

    let take = n.min(MAX_DRAWN_SYNAPSES);
    let mut vertices = Vec::with_capacity(take * 2);

    if n <= MAX_DRAWN_SYNAPSES {
        for synapse in syn_list {
            push_synapse_vertices(universe, synapse, tick, &mut vertices);
        }
        return vertices;
    }

    let mut order: Vec<usize> = (0..n).collect();
    order.sort_unstable_by_key(|&i| {
        std::cmp::Reverse(synapse_draw_rank(universe, syn_list[i], tick))
    });
    for &i in order.iter().take(take) {
        push_synapse_vertices(universe, syn_list[i], tick, &mut vertices);
    }
    vertices
}

fn neural_mass_bounds(universe: &Universe) -> Option<(FieldVec3, f32)> {
    let mut n = 0usize;
    let mut sx = 0f32;
    let mut sy = 0f32;
    let mut sz = 0f32;
    for neuron in universe.entities.neurons() {
        sx += neuron.position.x;
        sy += neuron.position.y;
        sz += neuron.position.z;
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let inv = 1.0 / n as f32;
    let center = FieldVec3::new(sx * inv, sy * inv, sz * inv);
    let mut r_max = 0f32;
    for neuron in universe.entities.neurons() {
        r_max = r_max.max(center.distance(&neuron.position));
    }
    let pad = universe.constants.space_radius.mul_add(0.06, 10.0);
    Some((center, r_max + pad))
}

fn push_line_vertex(
    vertices: &mut Vec<SynapseVertex>,
    a: FieldVec3,
    b: FieldVec3,
    color: [f32; 4],
) {
    vertices.push(SynapseVertex {
        position: [a.x, a.y, a.z],
        _pad: 0.0,
        color,
    });
    vertices.push(SynapseVertex {
        position: [b.x, b.y, b.z],
        _pad: 0.0,
        color,
    });
}

fn extract_stimulus_overlay_vertices(
    universe: &Universe,
    centroid: Option<FieldVec3>,
) -> Vec<SynapseVertex> {
    let Some(origin) = centroid else {
        return Vec::new();
    };
    let Some((nc, _)) = neural_mass_bounds(universe) else {
        return Vec::new();
    };

    let sr = universe.constants.space_radius;
    let mut dir = nc - origin;
    let dlen = dir.length();
    if dlen < 1e-3 {
        dir = FieldVec3::new(0.0, 0.0, 1.0);
    } else {
        dir = dir * (1.0 / dlen);
    }

    let arrow_len = (sr * 0.38).clamp(12.0, 55.0);
    let tip = origin + dir * arrow_len;

    let main_col = [1.0, 0.42, 0.15, 0.95];
    let mark_col = [0.35, 1.0, 0.85, 0.92];
    let mut out = Vec::with_capacity(16);

    push_line_vertex(&mut out, origin, tip, main_col);

    let world_up = FieldVec3::new(0.0, 1.0, 0.0);
    let mut side = cross_field(&dir, &world_up);
    let sl = side.length();
    if sl < 1e-4 {
        side = cross_field(&dir, &FieldVec3::new(1.0, 0.0, 0.0));
    }
    let sl = side.length().max(1e-4);
    side = side * (1.0 / sl);
    let h = arrow_len * 0.11;
    let w = arrow_len * 0.065;
    let base = tip - dir * h;
    push_line_vertex(&mut out, base + side * w, tip, main_col);
    push_line_vertex(&mut out, base - side * w, tip, main_col);

    let cross_s = (sr * 0.028).clamp(1.2, 4.5);
    let ox = FieldVec3::new(cross_s, 0.0, 0.0);
    let oy = FieldVec3::new(0.0, cross_s, 0.0);
    let oz = FieldVec3::new(0.0, 0.0, cross_s);
    push_line_vertex(&mut out, origin - ox, origin + ox, mark_col);
    push_line_vertex(&mut out, origin - oy, origin + oy, mark_col);
    push_line_vertex(&mut out, origin - oz, origin + oz, mark_col);

    out
}

fn extract_wave_instances(universe: &Universe) -> Vec<WaveInstance> {
    let bounds = neural_mass_bounds(universe);
    let waves = &universe.field.active_waves;
    let scan = waves.len().min(MAX_DISPLAY_WAVES);

    let mut cands: Vec<WaveDrawCand> = Vec::new();

    for idx in 0..scan {
        let wave = &waves[idx];
        let elapsed = universe.current_tick.saturating_sub(wave.origin_tick) as f32;
        let radius = wave.speed * elapsed;

        if radius < 0.5 || radius > universe.constants.space_radius * 2.0 {
            continue;
        }

        if let Some((ref c, neural_r)) = bounds {
            if !wave_shell_may_reach_neural_cloud(&wave.origin, radius, wave.speed, c, neural_r) {
                continue;
            }
            let d_o = wave.origin.distance(c);
            let far_origin = d_o > neural_r + FAR_ORIGIN_MARGIN;
            let shell_gap = (d_o - radius).abs();
            cands.push(WaveDrawCand {
                idx,
                far_origin,
                amp: wave.amplitude.abs(),
                shell_gap,
            });
        } else {
            cands.push(WaveDrawCand {
                idx,
                far_origin: false,
                amp: wave.amplitude.abs(),
                shell_gap: 0.0,
            });
        }
    }

    let mut near: Vec<WaveDrawCand> = cands.iter().copied().filter(|c| !c.far_origin).collect();
    near.sort_by(|a, b| {
        a.shell_gap
            .partial_cmp(&b.shell_gap)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    near.truncate(MAX_WAVES_NEAR_NEURAL);

    let mut far: Vec<WaveDrawCand> = cands.iter().copied().filter(|c| c.far_origin).collect();
    far.sort_by(|a, b| {
        b.amp
            .partial_cmp(&a.amp)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    far.truncate(MAX_WAVES_FAR_ORIGIN);

    let mut chosen: Vec<usize> = near
        .iter()
        .map(|c| c.idx)
        .chain(far.iter().map(|c| c.idx))
        .collect();
    chosen.sort_unstable();

    let mut instances = Vec::with_capacity(chosen.len());
    for idx in chosen {
        let wave = &waves[idx];
        let elapsed = universe.current_tick.saturating_sub(wave.origin_tick) as f32;
        let radius = wave.speed * elapsed;

        let (r, g, b) = match wave.field_type {
            FieldType::Electrical => {
                if wave.polarity > 0.0 {
                    (0.6, 0.7, 1.0)
                } else {
                    (1.0, 0.5, 0.3)
                }
            }
            FieldType::Chemical(k) => {
                let c = TRANSMITTER_COLORS[k % TRANSMITTER_COLORS.len()];
                (c[0], c[1], c[2])
            }
        };

        let decay = (-radius * 0.01).exp();
        let alpha = (wave.amplitude * decay * 0.3).clamp(0.02, 0.25);

        instances.push(WaveInstance {
            center: [wave.origin.x, wave.origin.y, wave.origin.z],
            _pad0: 0.0,
            color: [r, g, b, alpha],
            radius,
            thickness: wave.speed.max(1.0),
            _pad1: [0.0; 2],
        });
    }
    instances
}

/// 从当前宇宙状态生成一帧观察快照（在模拟线程中调用）
pub fn snapshot_universe(
    universe: &Universe,
    last_stim_note: Option<&str>,
    last_centroid: Option<[f32; 3]>,
    sim_paused: bool,
    sim_ticks_per_batch: u32,
    eval_summary: &str,
    eval_report: Option<&EvalReport>,
) -> VizPublished {
    let stats = universe.stats();
    let centroid_f = last_centroid.map(|[x, y, z]| FieldVec3::new(x, y, z));

    let mut neurons = extract_neuron_instances(universe);
    neurons.extend(extract_signal_pulse_instances(universe));

    let synapses = extract_synapse_vertices(universe);
    let stimulus_overlay = extract_stimulus_overlay_vertices(universe, centroid_f);
    let waves = extract_wave_instances(universe);

    VizPublished {
        neurons,
        synapses,
        stimulus_overlay,
        waves,
        tick: stats.tick,
        stim_note: last_stim_note.unwrap_or("—").to_string(),
        neuron_count: stats.neuron_count,
        synapse_count: stats.synapse_count,
        energy_pool: stats.energy_pool,
        metabolic_state: stats.metabolic_state,
        active_waves: stats.active_waves,
        sim_paused,
        sim_ticks_per_batch,
        eval_summary: eval_summary.to_string(),
        eval_report: eval_report.cloned(),
    }
}
