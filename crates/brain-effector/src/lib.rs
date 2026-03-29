//! # brain-effector
//!
//! 输出器官抽象层（LAWS §6.5, §6.6）：只读宇宙状态并生成外部输出。

use brain_entity::plasticity::FireEvent;
use brain_field::Wave;

/// 时间窗口上的动力学签名（LAWS §6.6 最小读回单元）。
#[derive(Debug, Clone)]
pub struct DynamicSignature {
    pub tick_start: u64,
    pub tick_end: u64,
    /// 归一化特征向量（默认: transmitter x radial_bin 分布 + 总发放强度）。
    pub features: Vec<f64>,
    pub total_fires: usize,
}

impl DynamicSignature {
    pub fn dimension(&self) -> usize {
        self.features.len()
    }
}

/// 帧级输出器官：把动力学签名映射为外部输出。
pub trait Effector {
    type Output;

    fn readback(
        &mut self,
        signature: &DynamicSignature,
        observe_note: Option<&str>,
    ) -> Self::Output;
}

/// 单 tick 输出产物。
#[derive(Debug, Clone, Default)]
pub struct EffectorEmit {
    /// 输出器官生成的可解释文本（用于日志/HUD）。
    pub output_note: Option<String>,
    /// 读回置信度（0~1）。
    pub confidence: Option<f32>,
    /// 可选反馈波（预留感知-运动回路）。
    pub feedback_waves: Vec<Wave>,
}

/// tick 级输出接口：逐 tick 消费发放事件，在窗口完成时触发读回。
pub trait TickEffector {
    fn extract_for_tick(
        &mut self,
        tick: u64,
        fire_events: &[FireEvent],
        observe_note: Option<&str>,
    ) -> EffectorEmit;
}

/// 空输出器官（对照实验）。
#[derive(Debug, Clone, Default)]
pub struct NullEffector;

impl TickEffector for NullEffector {
    fn extract_for_tick(
        &mut self,
        _tick: u64,
        _fire_events: &[FireEvent],
        _observe_note: Option<&str>,
    ) -> EffectorEmit {
        EffectorEmit::default()
    }
}

/// 动力学签名构建器：把逐 tick 发放事件聚合为固定窗口签名。
///
/// 支持 3D 笛卡尔空间分箱 × 递质类型 × 时间分箱多维特征向量。
/// 额外追加 3 个已证明高 I(D;R) 的统计特征：early_ratio, near_z_ratio, transmitter_entropy。
/// 特征维度 = temporal_bins × bins_per_axis³ × n_transmitter_types + 4。
#[derive(Debug, Clone)]
pub struct SignatureBuilder {
    window_ticks: u64,
    bins_per_axis: usize,
    n_transmitter_types: usize,
    temporal_bins: usize,
    space_radius: f32,
    /// accum[t_bin][cell * n_transmitter_types + transmitter]
    /// cell = iz * bpa² + iy * bpa + ix
    accum: Vec<Vec<f64>>,
    total_fires: usize,
    early_fires: usize,
    near_z_fires: usize,
    transmitter_counts: Vec<usize>,
    window_start: Option<u64>,
}

impl SignatureBuilder {
    /// `spatial_bins` 表示每轴分箱数（bins_per_axis）。
    /// 总空间格子数 = spatial_bins³。
    pub fn new(
        window_ticks: u64,
        spatial_bins: usize,
        n_transmitter_types: usize,
        space_radius: f32,
    ) -> Self {
        Self::with_temporal_bins(
            window_ticks,
            spatial_bins,
            n_transmitter_types,
            space_radius,
            1,
        )
    }

    pub fn with_temporal_bins(
        window_ticks: u64,
        spatial_bins: usize,
        n_transmitter_types: usize,
        space_radius: f32,
        temporal_bins: usize,
    ) -> Self {
        let bpa = spatial_bins.max(1);
        let transmitters = n_transmitter_types.max(1);
        let t_bins = temporal_bins.max(1);
        let spatial_cells = bpa * bpa * bpa;
        let per_slot = spatial_cells * transmitters;
        Self {
            window_ticks: window_ticks.max(1),
            bins_per_axis: bpa,
            n_transmitter_types: transmitters,
            temporal_bins: t_bins,
            space_radius: space_radius.max(1e-6),
            accum: vec![vec![0.0; per_slot]; t_bins],
            total_fires: 0,
            early_fires: 0,
            near_z_fires: 0,
            transmitter_counts: vec![0; transmitters],
            window_start: None,
        }
    }

    /// 将 xyz 坐标（范围 [-R, R]）映射到 3D 网格索引
    fn position_to_cell(&self, x: f32, y: f32, z: f32) -> usize {
        let r = self.space_radius;
        let bpa = self.bins_per_axis;
        let to_bin = |v: f32| -> usize {
            let ratio = ((v + r) / (2.0 * r)).clamp(0.0, 0.999_999);
            (ratio * bpa as f32) as usize
        };
        let ix = to_bin(x);
        let iy = to_bin(y);
        let iz = to_bin(z);
        iz * bpa * bpa + iy * bpa + ix
    }

    /// 返回窗口完成时的签名；否则返回 None。
    pub fn feed_tick(&mut self, tick: u64, fire_events: &[FireEvent]) -> Option<DynamicSignature> {
        let start = *self.window_start.get_or_insert(tick);
        let elapsed = tick.saturating_sub(start);

        let t_bin =
            ((elapsed as f64 / self.window_ticks as f64) * self.temporal_bins as f64) as usize;
        let t_bin = t_bin.min(self.temporal_bins - 1);

        let spatial_cells = self.bins_per_axis.pow(3);
        let half_window = self.window_ticks / 2;

        for ev in fire_events {
            let t = ev.transmitter_type.min(self.n_transmitter_types - 1);
            let cell = self.position_to_cell(ev.position.x, ev.position.y, ev.position.z);
            let idx = cell * self.n_transmitter_types + t;
            debug_assert!(idx < spatial_cells * self.n_transmitter_types);
            self.accum[t_bin][idx] += 1.0;

            // 统计特征累积
            if elapsed < half_window {
                self.early_fires += 1;
            }
            if ev.position.z < 0.0 {
                self.near_z_fires += 1;
            }
            self.transmitter_counts[t] += 1;
        }
        self.total_fires += fire_events.len();

        let total_elapsed = elapsed + 1;
        if total_elapsed < self.window_ticks {
            return None;
        }

        // 拼接空间网格特征
        let per_slot = spatial_cells * self.n_transmitter_types;
        let mut features = Vec::with_capacity(self.temporal_bins * per_slot + 4);
        let norm = self.window_ticks.max(1) as f64;
        for t_accum in &self.accum {
            for &v in t_accum {
                features.push(v / norm);
            }
        }
        // 全局强度
        features.push((self.total_fires as f64 + 1.0).ln() / self.window_ticks as f64);
        // early_ratio: 前半窗口发放占比
        let denom = self.total_fires.max(1) as f64;
        features.push(self.early_fires as f64 / denom);
        // near_z_ratio: z<0（靠近输入面）的发放占比
        features.push(self.near_z_fires as f64 / denom);
        // transmitter_entropy: 递质类型归一化熵
        features.push(normalized_entropy(&self.transmitter_counts));

        let sig = DynamicSignature {
            tick_start: start,
            tick_end: tick,
            features,
            total_fires: self.total_fires,
        };

        for t_accum in &mut self.accum {
            t_accum.fill(0.0);
        }
        self.total_fires = 0;
        self.early_fires = 0;
        self.near_z_fires = 0;
        self.transmitter_counts.fill(0);
        self.window_start = Some(tick.saturating_add(1));
        Some(sig)
    }
}

/// 归一化熵: H(p) / log2(n)，值域 [0, 1]
fn normalized_entropy(counts: &[usize]) -> f64 {
    let total: usize = counts.iter().sum();
    if total == 0 || counts.len() <= 1 {
        return 0.0;
    }
    let t = total as f64;
    let mut h = 0.0;
    for &c in counts {
        if c > 0 {
            let p = c as f64 / t;
            h -= p * p.log2();
        }
    }
    h / (counts.len() as f64).log2()
}
