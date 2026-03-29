//! # brain-observer
//!
//! 观测接口——只读，不修改宇宙（LAWS §6.3）
//!
//! 包含六层评估链（EVALUATION.md）和基础快照。

use brain_constants::PhysicsConstants;
use brain_entity::plasticity::FireEvent;
use brain_entity::EntityStore;
use brain_field::Vec3;
use brain_metabolism::MetabolicState;
use ndarray::{Array1, Array4};
use petgraph::graph::UnGraph;
use petgraph::visit::EdgeRef;
use std::collections::HashMap;

/// 宇宙快照——某一时刻的完整状态（只读）
#[derive(Debug, Clone)]
pub struct UniverseSnapshot {
    pub tick: u64,
    pub neuron_count: usize,
    pub synapse_count: usize,
    pub energy_pool: f64,
    pub metabolic_state: MetabolicState,
    pub net_flux: f64,
    pub active_waves: usize,
    pub fire_count: usize,
}

/// 观测器 trait（LAWS §6.3）
///
/// 观测不改变被观测的宇宙——只读接口。
pub trait Observer {
    /// 在每个 tick 结束后调用，接收只读快照
    fn observe(&mut self, snapshot: &UniverseSnapshot);
}

/// 标准输出观测器——打印关键指标到终端
pub struct StdoutObserver {
    /// 打印间隔（每 N tick 打印一次）
    pub interval: u64,
}

impl StdoutObserver {
    pub fn new(interval: u64) -> Self {
        StdoutObserver { interval }
    }
}

impl Observer for StdoutObserver {
    fn observe(&mut self, snapshot: &UniverseSnapshot) {
        if snapshot.tick % self.interval != 0 {
            return;
        }

        let state_str = match snapshot.metabolic_state {
            MetabolicState::Surplus => "盈余",
            MetabolicState::Steady => "稳态",
            MetabolicState::Deficit => "赤字",
        };

        println!(
            "[tick {:>6}] 神经元: {:>4} | 突触: {:>6} | 能量池: {:>8.2} | 状态: {} | 净通量: {:>+8.4} | 波动: {:>4} | 发放: {:>3}",
            snapshot.tick,
            snapshot.neuron_count,
            snapshot.synapse_count,
            snapshot.energy_pool,
            state_str,
            snapshot.net_flux,
            snapshot.active_waves,
            snapshot.fire_count,
        );
    }
}

// ═══════════════════════════════════════════════════════════════
// 六层评估链
// ═══════════════════════════════════════════════════════════════

/// 评估链配置
#[derive(Debug, Clone)]
pub struct EvalConfig {
    /// 每个数字展示的 tick 数
    pub ticks_per_digit: u32,
    /// 时间分桶数 T（沿 tick_in_digit 轴）
    pub time_bins: usize,
    /// 空间分桶数 S（沿径向距离轴）
    pub spatial_bins: usize,
    /// 递质类型数 K
    pub n_transmitter_types: usize,
    /// 空间半径（用于空间分桶）
    pub space_radius: f32,
    /// Layer 1 幂律拟合最低雪崩数
    pub min_avalanches_for_alpha: usize,
    /// Layer 4 互信息最低轮次数
    pub min_rounds_for_mi: usize,
}

impl EvalConfig {
    pub fn from_constants(c: &PhysicsConstants) -> Self {
        Self {
            ticks_per_digit: 40,
            time_bins: 8,
            spatial_bins: 3,
            n_transmitter_types: c.n_transmitter_types,
            space_radius: c.space_radius,
            min_avalanches_for_alpha: 100,
            min_rounds_for_mi: 10,
        }
    }
}

// ─────────────────────────────────────────────────────────────
// Layer 1: 动力学体制
// ─────────────────────────────────────────────────────────────

/// 雪崩追踪器
pub struct DynamicsEvaluator {
    /// 每个 tick 的发放数序列（用于雪崩检测）
    tick_fire_counts: Vec<usize>,
    /// 本轮累计的雪崩大小
    avalanche_sizes: Vec<usize>,
    /// 分支比（后继发放数 / 祖先发放数）累加器
    branching_num: f64,
    branching_den: f64,
    /// 自相关缓冲区
    fire_rate_buffer: Vec<f64>,
    /// 雪崩检测的时间 bin 大小（ticks）
    avalanche_bin_size: usize,
}

/// Layer 1 结果
#[derive(Debug, Clone)]
pub struct DynamicsResult {
    pub avalanche_count: usize,
    pub avalanche_mean_size: f64,
    pub avalanche_max_size: usize,
    pub alpha: Option<f64>,
    pub branching_ratio: f64,
    pub autocorrelation_time: f64,
    pub regime: &'static str,
}

impl DynamicsEvaluator {
    pub fn new() -> Self {
        Self {
            tick_fire_counts: Vec::new(),
            avalanche_sizes: Vec::new(),
            branching_num: 0.0,
            branching_den: 0.0,
            fire_rate_buffer: Vec::new(),
            avalanche_bin_size: 4,
        }
    }

    /// 每 tick 喂入该 tick 的发放事件数
    pub fn feed_tick(&mut self, fire_count: usize) {
        // 分支比：σ = n(t) / n(t-1)
        if let Some(&prev) = self.tick_fire_counts.last() {
            if prev > 0 {
                self.branching_num += fire_count as f64;
                self.branching_den += prev as f64;
            }
        }
        self.tick_fire_counts.push(fire_count);
        self.fire_rate_buffer.push(fire_count as f64);
    }

    /// 计算本轮结果
    pub fn evaluate(&mut self) -> DynamicsResult {
        // 时间分桶：将 tick_fire_counts 按 bin_size 合并
        let bin_counts: Vec<usize> = self
            .tick_fire_counts
            .chunks(self.avalanche_bin_size)
            .map(|chunk| chunk.iter().sum())
            .collect();

        // 自适应阈值：以均值为基线
        // 低于均值的 bin 视为"静默"，高于均值的连续 bin 构成一次雪崩
        // (Friedman et al. 2012; 对持续驱动的网络标准做法)
        let threshold = if bin_counts.is_empty() {
            0
        } else {
            let mean = bin_counts.iter().sum::<usize>() as f64 / bin_counts.len() as f64;
            mean as usize
        };

        // 检测雪崩：连续 bin_count > threshold 的段
        self.avalanche_sizes.clear();
        let mut current_size: usize = 0;
        for &c in &bin_counts {
            if c > threshold {
                current_size += c;
            } else if current_size > 0 {
                self.avalanche_sizes.push(current_size);
                current_size = 0;
            }
        }
        if current_size > 0 {
            self.avalanche_sizes.push(current_size);
        }

        let avalanche_count = self.avalanche_sizes.len();
        let avalanche_max_size = self.avalanche_sizes.iter().copied().max().unwrap_or(0);
        let avalanche_mean_size = if avalanche_count > 0 {
            self.avalanche_sizes.iter().sum::<usize>() as f64 / avalanche_count as f64
        } else {
            0.0
        };

        // 幂律指数 α（MLE for discrete power-law: Clauset et al. 2009 的简化）
        // α ≈ 1 + n / Σ ln(x_i / x_min)
        let alpha = if avalanche_count >= 100 {
            let x_min = 1.0_f64;
            let sum_ln: f64 = self
                .avalanche_sizes
                .iter()
                .map(|&s| (s as f64 / x_min).ln())
                .sum();
            if sum_ln > 0.0 {
                Some(1.0 + avalanche_count as f64 / sum_ln)
            } else {
                None
            }
        } else {
            None
        };

        let branching_ratio = if self.branching_den > 0.0 {
            self.branching_num / self.branching_den
        } else {
            0.0
        };

        // 自相关时间：找到自相关函数首次降到 1/e 的 lag
        let autocorrelation_time = compute_autocorrelation_time(&self.fire_rate_buffer);

        let regime = classify_regime(branching_ratio, alpha);

        DynamicsResult {
            avalanche_count,
            avalanche_mean_size,
            avalanche_max_size,
            alpha,
            branching_ratio,
            autocorrelation_time,
            regime,
        }
    }

    /// 轮次结束后重置累积器
    pub fn reset(&mut self) {
        self.tick_fire_counts.clear();
        self.branching_num = 0.0;
        self.branching_den = 0.0;
        self.fire_rate_buffer.clear();
    }
}

fn compute_autocorrelation_time(series: &[f64]) -> f64 {
    let n = series.len();
    if n < 4 {
        return 0.0;
    }
    let mean = series.iter().sum::<f64>() / n as f64;
    let var: f64 = series.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64;
    if var < 1e-12 {
        return 0.0;
    }
    let threshold = 1.0 / std::f64::consts::E;
    let max_lag = (n / 2).min(200);
    for lag in 1..max_lag {
        let cov: f64 = (0..n - lag)
            .map(|i| (series[i] - mean) * (series[i + lag] - mean))
            .sum::<f64>()
            / (n - lag) as f64;
        if cov / var < threshold {
            return lag as f64;
        }
    }
    max_lag as f64
}

fn classify_regime(sigma: f64, alpha: Option<f64>) -> &'static str {
    if sigma < 0.01 {
        return "静默";
    }
    if sigma > 1.5 {
        return "超临界（癫痫）";
    }
    if sigma < 0.5 {
        return "亚临界";
    }
    match alpha {
        Some(a) if (1.2..2.0).contains(&a) && (0.8..1.2).contains(&sigma) => "近临界",
        _ => {
            if (0.8..1.2).contains(&sigma) {
                "近临界（α不可靠）"
            } else {
                "过渡态"
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────
// Layer 2: 网络拓扑
// ─────────────────────────────────────────────────────────────

/// Layer 2 结果
#[derive(Debug, Clone)]
pub struct TopologyResult {
    pub neuron_count: usize,
    pub synapse_count: usize,
    pub mean_degree: f64,
    pub clustering_coefficient: f64,
    pub avg_path_length: Option<f64>,
    pub small_world_sigma: Option<f64>,
    pub ei_ratio: f64,
}

pub struct TopologyEvaluator;

impl TopologyEvaluator {
    pub fn new() -> Self {
        Self
    }

    /// 从实体存储中计算拓扑指标（低频调用，如每轮一次）
    pub fn evaluate(&self, entities: &EntityStore) -> TopologyResult {
        let neuron_count = entities.neuron_count();
        let synapse_count = entities.synapse_count();

        if neuron_count == 0 {
            return TopologyResult {
                neuron_count: 0,
                synapse_count: 0,
                mean_degree: 0.0,
                clustering_coefficient: 0.0,
                avg_path_length: None,
                small_world_sigma: None,
                ei_ratio: 0.0,
            };
        }

        let mean_degree = if neuron_count > 0 {
            synapse_count as f64 / neuron_count as f64
        } else {
            0.0
        };

        // 构建 petgraph 无向图
        let mut id_map: HashMap<u64, petgraph::graph::NodeIndex> = HashMap::new();
        let mut graph = UnGraph::<(), ()>::new_undirected();

        for neuron in entities.neurons() {
            let idx = graph.add_node(());
            id_map.insert(neuron.id.0, idx);
        }

        for synapse in entities.synapses() {
            if let (Some(&pre_idx), Some(&post_idx)) =
                (id_map.get(&synapse.pre.0), id_map.get(&synapse.post.0))
            {
                // 避免重复边（无向图中 A->B 和 B->A 合并）
                if !graph.edges(pre_idx).any(|e| e.target() == post_idx) {
                    graph.add_edge(pre_idx, post_idx, ());
                }
            }
        }

        // 聚类系数
        let clustering_coefficient = compute_clustering(&graph);

        // 平均最短路径（BFS，仅在图小时计算）
        let avg_path_length = if neuron_count <= 500 {
            compute_avg_path_length(&graph)
        } else {
            // 采样 100 个节点做 BFS
            compute_avg_path_length_sampled(&graph, 100)
        };

        // 小世界指数 σ_SW = (C/C_rand) / (L/L_rand)
        // 随机图: C_rand ≈ <k>/N, L_rand ≈ ln(N)/ln(<k>)
        let small_world_sigma = if neuron_count >= 10 && mean_degree > 1.0 {
            let c_rand = mean_degree / neuron_count as f64;
            let l_rand = (neuron_count as f64).ln() / mean_degree.ln();
            if let Some(l) = avg_path_length {
                if c_rand > 1e-10 && l_rand > 1e-10 && l > 1e-10 {
                    let gamma = clustering_coefficient / c_rand;
                    let lambda = l / l_rand;
                    if lambda > 1e-10 {
                        Some(gamma / lambda)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        // E/I 比
        let mut excitatory_count = 0usize;
        let mut inhibitory_count = 0usize;
        for neuron in entities.neurons() {
            if neuron.excitatory {
                excitatory_count += 1;
            } else {
                inhibitory_count += 1;
            }
        }
        let ei_ratio = if inhibitory_count > 0 {
            excitatory_count as f64 / inhibitory_count as f64
        } else {
            excitatory_count as f64
        };

        TopologyResult {
            neuron_count,
            synapse_count,
            mean_degree,
            clustering_coefficient,
            avg_path_length,
            small_world_sigma,
            ei_ratio,
        }
    }
}

fn compute_clustering(graph: &UnGraph<(), ()>) -> f64 {
    let n = graph.node_count();
    if n == 0 {
        return 0.0;
    }
    let mut total = 0.0;
    let mut count = 0;
    for node in graph.node_indices() {
        let neighbors: Vec<_> = graph.neighbors(node).collect();
        let k = neighbors.len();
        if k < 2 {
            continue;
        }
        let mut triangles = 0u32;
        for i in 0..k {
            for j in (i + 1)..k {
                if graph.contains_edge(neighbors[i], neighbors[j]) {
                    triangles += 1;
                }
            }
        }
        total += 2.0 * triangles as f64 / (k * (k - 1)) as f64;
        count += 1;
    }
    if count > 0 {
        total / count as f64
    } else {
        0.0
    }
}

fn compute_avg_path_length(graph: &UnGraph<(), ()>) -> Option<f64> {
    let n = graph.node_count();
    if n < 2 {
        return None;
    }
    let mut total_dist: f64 = 0.0;
    let mut pair_count: usize = 0;

    for start in graph.node_indices() {
        let dists = petgraph::algo::dijkstra(graph, start, None, |_| 1u32);
        for (&_target, &d) in &dists {
            if d > 0 {
                total_dist += d as f64;
                pair_count += 1;
            }
        }
    }
    if pair_count > 0 {
        Some(total_dist / pair_count as f64)
    } else {
        None
    }
}

fn compute_avg_path_length_sampled(graph: &UnGraph<(), ()>, sample: usize) -> Option<f64> {
    let n = graph.node_count();
    if n < 2 {
        return None;
    }
    let step = (n / sample).max(1);
    let mut total_dist: f64 = 0.0;
    let mut pair_count: usize = 0;

    for (i, start) in graph.node_indices().enumerate() {
        if i % step != 0 {
            continue;
        }
        let dists = petgraph::algo::dijkstra(graph, start, None, |_| 1u32);
        for (&_target, &d) in &dists {
            if d > 0 {
                total_dist += d as f64;
                pair_count += 1;
            }
        }
    }
    if pair_count > 0 {
        Some(total_dist / pair_count as f64)
    } else {
        None
    }
}

// ─────────────────────────────────────────────────────────────
// Layer 3: 响应张量
// ─────────────────────────────────────────────────────────────

pub struct ResponseTensor {
    config: EvalConfig,
    /// R[d, t, s, k] — 累积发放计数
    data: Array4<f64>,
    /// 每个数字已展示的轮次数
    cycle_count: Array1<f64>,
}

/// Layer 3 结果
#[derive(Debug, Clone)]
pub struct ResponseResult {
    pub homogeneity: f64,
    /// 每个数字的总发放率（降维后）
    pub digit_rates: Vec<f64>,
}

impl ResponseTensor {
    pub fn new(config: &EvalConfig) -> Self {
        let shape = (
            10,
            config.time_bins,
            config.spatial_bins,
            config.n_transmitter_types,
        );
        Self {
            config: config.clone(),
            data: Array4::zeros(shape),
            cycle_count: Array1::zeros(10),
        }
    }

    /// 喂入一个 tick 的发放事件
    pub fn feed_tick(
        &mut self,
        fire_events: &[FireEvent],
        current_digit: usize,
        tick_in_digit: u32,
        neural_centroid: &Vec3,
    ) {
        if current_digit >= 10 {
            return;
        }
        let t_bin =
            (tick_in_digit as usize * self.config.time_bins) / self.config.ticks_per_digit as usize;
        let t_bin = t_bin.min(self.config.time_bins - 1);

        for ev in fire_events {
            let dist = ev.position.distance(neural_centroid);
            let s_bin = spatial_bin(dist, self.config.space_radius, self.config.spatial_bins);
            let k = ev.transmitter_type.min(self.config.n_transmitter_types - 1);
            self.data[[current_digit, t_bin, s_bin, k]] += 1.0;
        }
    }

    /// 数字切换时调用，标记一个数字展示完成
    pub fn mark_digit_complete(&mut self, digit: usize) {
        if digit < 10 {
            self.cycle_count[digit] += 1.0;
        }
    }

    /// 计算结果
    pub fn evaluate(&self) -> ResponseResult {
        // 归一化：除以轮次数得平均
        let mut normed = self.data.clone();
        for d in 0..10 {
            let c = self.cycle_count[d];
            if c > 0.0 {
                normed
                    .slice_mut(ndarray::s![d, .., .., ..])
                    .mapv_inplace(|x| x / c);
            }
        }

        // 同质性 H = 各数字响应向量的平均余弦相似度
        let homogeneity = compute_homogeneity(&normed);

        // 每个数字的总发放率
        let digit_rates: Vec<f64> = (0..10)
            .map(|d| {
                let c = self.cycle_count[d];
                if c > 0.0 {
                    self.data.slice(ndarray::s![d, .., .., ..]).sum() / c
                } else {
                    0.0
                }
            })
            .collect();

        ResponseResult {
            homogeneity,
            digit_rates,
        }
    }

    pub fn reset(&mut self) {
        self.data.fill(0.0);
        self.cycle_count.fill(0.0);
    }
}

fn spatial_bin(dist: f32, space_radius: f32, n_bins: usize) -> usize {
    let frac = (dist / space_radius).clamp(0.0, 0.999);
    (frac * n_bins as f32) as usize
}

fn compute_homogeneity(normed: &Array4<f64>) -> f64 {
    // 将每个数字的响应展平为一维向量，计算所有对的余弦相似度
    let n_elem = normed.shape()[1] * normed.shape()[2] * normed.shape()[3];
    if n_elem == 0 {
        return 1.0;
    }

    let mut vecs: Vec<Vec<f64>> = Vec::with_capacity(10);
    for d in 0..10 {
        let flat: Vec<f64> = normed
            .slice(ndarray::s![d, .., .., ..])
            .iter()
            .copied()
            .collect();
        vecs.push(flat);
    }

    let mut cos_sum = 0.0;
    let mut pair_count = 0;
    for i in 0..10 {
        for j in (i + 1)..10 {
            let dot: f64 = vecs[i].iter().zip(&vecs[j]).map(|(a, b)| a * b).sum();
            let mag_a: f64 = vecs[i].iter().map(|x| x * x).sum::<f64>().sqrt();
            let mag_b: f64 = vecs[j].iter().map(|x| x * x).sum::<f64>().sqrt();
            if mag_a > 1e-12 && mag_b > 1e-12 {
                cos_sum += dot / (mag_a * mag_b);
            } else {
                cos_sum += 1.0; // 两个零向量视为相同
            }
            pair_count += 1;
        }
    }
    if pair_count > 0 {
        cos_sum / pair_count as f64
    } else {
        1.0
    }
}

// ─────────────────────────────────────────────────────────────
// Layer 4: 信息含量
// ─────────────────────────────────────────────────────────────

pub struct InformationEvaluator {
    config: EvalConfig,
    /// 每个数字的样本集合（每次数字展示结束产生一个样本）
    samples: Vec<Vec<DigitInfoSample>>,
    /// 每个特征的分箱数（总响应桶数 = n_bins_per_feature^4）
    n_bins_per_feature: usize,
    /// 总样本数
    total_samples: u32,
}

#[derive(Debug, Clone, Copy)]
struct DigitInfoSample {
    total_fires: usize,
    early_fires: usize,
    near_fires: usize,
    transmitter_entropy: f64,
}

/// Layer 4 结果
#[derive(Debug, Clone)]
pub struct InformationResult {
    pub mutual_info: Option<f64>,
    pub max_possible: f64,
    pub percent: Option<f64>,
}

impl InformationEvaluator {
    pub fn new(config: &EvalConfig) -> Self {
        let n_bins_per_feature = 4;
        Self {
            config: config.clone(),
            samples: vec![Vec::new(); 10],
            n_bins_per_feature,
            total_samples: 0,
        }
    }

    /// 一个数字展示完成后，喂入该数字的响应特征样本。
    pub fn feed_digit_response(
        &mut self,
        digit: usize,
        total_fires: usize,
        early_fires: usize,
        near_fires: usize,
        transmitter_counts: &[usize],
    ) {
        if digit >= 10 {
            return;
        }

        let entropy = normalized_entropy(transmitter_counts);
        self.samples[digit].push(DigitInfoSample {
            total_fires,
            early_fires,
            near_fires,
            transmitter_entropy: entropy,
        });
        self.total_samples += 1;
    }

    pub fn evaluate(&self) -> InformationResult {
        let max_possible = (10.0_f64).log2(); // log2(10) ≈ 3.32 bit

        if self.total_samples < (self.config.min_rounds_for_mi * 10) as u32 {
            return InformationResult {
                mutual_info: None,
                max_possible,
                percent: None,
            };
        }

        let bins = self.n_bins_per_feature;
        let n_response_bins = bins.pow(4u32);

        let mut f_total = Vec::new();
        let mut f_early = Vec::new();
        let mut f_near = Vec::new();
        let mut f_entropy = Vec::new();
        for digit_samples in &self.samples {
            for s in digit_samples {
                let total = (1.0 + s.total_fires as f64).ln();
                let denom = s.total_fires.max(1) as f64;
                f_total.push(total);
                f_early.push((s.early_fires as f64 / denom).clamp(0.0, 1.0));
                f_near.push((s.near_fires as f64 / denom).clamp(0.0, 1.0));
                f_entropy.push(s.transmitter_entropy.clamp(0.0, 1.0));
            }
        }

        let e_total = quantile_edges(&f_total, bins);
        let e_early = quantile_edges(&f_early, bins);
        let e_near = quantile_edges(&f_near, bins);
        let e_entropy = quantile_edges(&f_entropy, bins);

        let mut joint_counts = vec![vec![0u32; n_response_bins]; 10];
        for d in 0..10 {
            for s in &self.samples[d] {
                let total = (1.0 + s.total_fires as f64).ln();
                let denom = s.total_fires.max(1) as f64;
                let early = (s.early_fires as f64 / denom).clamp(0.0, 1.0);
                let near = (s.near_fires as f64 / denom).clamp(0.0, 1.0);
                let entropy = s.transmitter_entropy.clamp(0.0, 1.0);

                let b0 = quantize_with_edges(total, &e_total);
                let b1 = quantize_with_edges(early, &e_early);
                let b2 = quantize_with_edges(near, &e_near);
                let b3 = quantize_with_edges(entropy, &e_entropy);
                let bin = (((b0 * bins + b1) * bins + b2) * bins + b3).min(n_response_bins - 1);
                joint_counts[d][bin] += 1;
            }
        }

        let n = self.total_samples as f64;

        // P(d)
        let p_d: Vec<f64> = (0..10)
            .map(|d| joint_counts[d].iter().sum::<u32>() as f64 / n)
            .collect();

        // P(r)
        let mut p_r = vec![0.0_f64; n_response_bins];
        for d in 0..10 {
            for r in 0..n_response_bins {
                p_r[r] += joint_counts[d][r] as f64 / n;
            }
        }

        // I(D; R) = Σ P(d,r) log2(P(d,r) / (P(d) P(r)))
        let mut mi = 0.0;
        for d in 0..10 {
            for r in 0..n_response_bins {
                let p_dr = joint_counts[d][r] as f64 / n;
                if p_dr > 1e-15 && p_d[d] > 1e-15 && p_r[r] > 1e-15 {
                    mi += p_dr * (p_dr / (p_d[d] * p_r[r])).log2();
                }
            }
        }
        mi = mi.max(0.0);

        InformationResult {
            mutual_info: Some(mi),
            max_possible,
            percent: Some(mi / max_possible * 100.0),
        }
    }

    pub fn reset(&mut self) {
        for digit_samples in &mut self.samples {
            digit_samples.clear();
        }
        self.total_samples = 0;
    }
}

fn normalized_entropy(counts: &[usize]) -> f64 {
    let total: usize = counts.iter().sum();
    if total == 0 || counts.is_empty() {
        return 0.0;
    }
    let total_f = total as f64;
    let mut h = 0.0;
    for &c in counts {
        if c == 0 {
            continue;
        }
        let p = c as f64 / total_f;
        h -= p * p.log2();
    }
    let h_max = (counts.len() as f64).log2().max(1e-12);
    (h / h_max).clamp(0.0, 1.0)
}

fn quantile_edges(values: &[f64], bins: usize) -> Vec<f64> {
    if bins <= 1 || values.is_empty() {
        return Vec::new();
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len();
    let mut edges = Vec::with_capacity(bins - 1);
    for i in 1..bins {
        let pos = (i * n) / bins;
        let idx = pos.min(n - 1);
        edges.push(sorted[idx]);
    }
    edges
}

fn quantize_with_edges(v: f64, edges: &[f64]) -> usize {
    let mut b = 0usize;
    while b < edges.len() && v > edges[b] {
        b += 1;
    }
    b
}

// ─────────────────────────────────────────────────────────────
// Layer 5: 可靠性（Welford 在线统计）
// ─────────────────────────────────────────────────────────────

pub struct ReliabilityEvaluator {
    config: EvalConfig,
    /// Welford 在线均值
    mean: Array4<f64>,
    /// Welford M2 累积量
    m2: Array4<f64>,
    /// 每个数字的样本计数
    count: Array1<f64>,
    /// 当前数字展示期间的临时累积
    current_accumulator: Array4<f64>,
}

/// Layer 5 结果
#[derive(Debug, Clone)]
pub struct ReliabilityResult {
    pub snr_mean: f64,
    pub fano_mean: f64,
    pub most_stable_digit: usize,
    pub least_stable_digit: usize,
    pub most_stable_snr: f64,
    pub least_stable_snr: f64,
}

impl ReliabilityEvaluator {
    pub fn new(config: &EvalConfig) -> Self {
        let shape = (
            10,
            config.time_bins,
            config.spatial_bins,
            config.n_transmitter_types,
        );
        Self {
            config: config.clone(),
            mean: Array4::zeros(shape),
            m2: Array4::zeros(shape),
            count: Array1::zeros(10),
            current_accumulator: Array4::zeros(shape),
        }
    }

    /// 每 tick 累积发放（与 ResponseTensor.feed_tick 同步调用）
    pub fn feed_tick(
        &mut self,
        fire_events: &[FireEvent],
        current_digit: usize,
        tick_in_digit: u32,
        neural_centroid: &Vec3,
    ) {
        if current_digit >= 10 {
            return;
        }
        let t_bin =
            (tick_in_digit as usize * self.config.time_bins) / self.config.ticks_per_digit as usize;
        let t_bin = t_bin.min(self.config.time_bins - 1);

        for ev in fire_events {
            let dist = ev.position.distance(neural_centroid);
            let s_bin = spatial_bin(dist, self.config.space_radius, self.config.spatial_bins);
            let k = ev.transmitter_type.min(self.config.n_transmitter_types - 1);
            self.current_accumulator[[current_digit, t_bin, s_bin, k]] += 1.0;
        }
    }

    /// 数字切换时：Welford 更新，然后清零当前累积
    pub fn mark_digit_complete(&mut self, digit: usize) {
        if digit >= 10 {
            return;
        }
        self.count[digit] += 1.0;
        let n = self.count[digit];
        let shape = self.mean.shape();
        let (t, s, k) = (shape[1], shape[2], shape[3]);

        for ti in 0..t {
            for si in 0..s {
                for ki in 0..k {
                    let idx = [digit, ti, si, ki];
                    let x = self.current_accumulator[idx];
                    let delta = x - self.mean[idx];
                    self.mean[idx] += delta / n;
                    let delta2 = x - self.mean[idx];
                    self.m2[idx] += delta * delta2;
                    self.current_accumulator[idx] = 0.0;
                }
            }
        }
    }

    pub fn evaluate(&self) -> ReliabilityResult {
        // 每个数字的 SNR
        let mut digit_snr = [0.0_f64; 10];
        for d in 0..10 {
            let mean_slice = self.mean.slice(ndarray::s![d, .., .., ..]);
            let m2_slice = self.m2.slice(ndarray::s![d, .., .., ..]);
            let c = self.count[d];

            let mean_mag_sq: f64 = mean_slice.iter().map(|x| x * x).sum();
            let total_var: f64 = if c > 1.0 {
                m2_slice.iter().sum::<f64>() / (c - 1.0)
            } else {
                0.0
            };
            digit_snr[d] = if total_var > 1e-12 {
                mean_mag_sq / total_var
            } else if mean_mag_sq > 1e-12 {
                f64::INFINITY
            } else {
                0.0
            };
        }

        let snr_mean = {
            let finite: Vec<f64> = digit_snr
                .iter()
                .filter(|x| x.is_finite())
                .copied()
                .collect();
            if finite.is_empty() {
                0.0
            } else {
                finite.iter().sum::<f64>() / finite.len() as f64
            }
        };

        // Fano 因子 (mean)
        let mut fano_values = Vec::new();
        for d in 0..10 {
            let c = self.count[d];
            if c < 2.0 {
                continue;
            }
            let mean_slice = self.mean.slice(ndarray::s![d, .., .., ..]);
            let m2_slice = self.m2.slice(ndarray::s![d, .., .., ..]);
            for (m, v) in mean_slice.iter().zip(m2_slice.iter()) {
                let var = v / (c - 1.0);
                if m.abs() > 1e-12 {
                    fano_values.push(var / m.abs());
                }
            }
        }
        let fano_mean = if fano_values.is_empty() {
            1.0
        } else {
            fano_values.iter().sum::<f64>() / fano_values.len() as f64
        };

        let (most_stable, most_stable_snr) = digit_snr
            .iter()
            .enumerate()
            .filter(|(_, x)| x.is_finite())
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, &v)| (i, v))
            .unwrap_or((0, 0.0));

        let (least_stable, least_stable_snr) = digit_snr
            .iter()
            .enumerate()
            .filter(|(_, x)| x.is_finite())
            .min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, &v)| (i, v))
            .unwrap_or((0, 0.0));

        ReliabilityResult {
            snr_mean,
            fano_mean,
            most_stable_digit: most_stable,
            least_stable_digit: least_stable,
            most_stable_snr,
            least_stable_snr,
        }
    }
}

// ─────────────────────────────────────────────────────────────
// 时间演化追踪
// ─────────────────────────────────────────────────────────────

/// 每一轮（0-9 循环）结束时的指标快照
#[derive(Debug, Clone)]
pub struct RoundSnapshot {
    pub round: u32,
    pub tick_range: (u64, u64),
    // Layer 0
    pub neuron_count: usize,
    pub energy_pool: f64,
    // Layer 1
    pub branching_ratio: f64,
    pub avalanche_alpha: Option<f64>,
    pub autocorrelation_time: f64,
    // Layer 2
    pub mean_degree: f64,
    pub clustering: f64,
    pub small_world_sigma: Option<f64>,
    pub ei_ratio: f64,
    // Layer 3
    pub homogeneity: f64,
    // Layer 4
    pub mutual_info: Option<f64>,
    // Layer 5
    pub snr_mean: f64,
    pub fano_mean: f64,
}

pub struct TemporalTracker {
    pub history: Vec<RoundSnapshot>,
}

/// 单个指标的趋势
#[derive(Debug, Clone)]
pub struct Trend {
    pub name: &'static str,
    pub first: f64,
    pub last: f64,
    pub slope: f64,
    pub direction: &'static str,
}

impl TemporalTracker {
    pub fn new() -> Self {
        Self {
            history: Vec::new(),
        }
    }

    pub fn push(&mut self, snapshot: RoundSnapshot) {
        self.history.push(snapshot);
    }

    /// 对关键指标做线性回归，返回趋势
    pub fn trends(&self) -> Vec<Trend> {
        let n = self.history.len();
        if n < 2 {
            return Vec::new();
        }

        let mut results = Vec::new();

        macro_rules! trend {
            ($name:expr, $field:ident) => {
                let values: Vec<f64> = self.history.iter().map(|s| s.$field).collect();
                let slope = linear_regression_slope(&values);
                let dir = classify_trend(slope, &values);
                results.push(Trend {
                    name: $name,
                    first: values[0],
                    last: values[n - 1],
                    slope,
                    direction: dir,
                });
            };
        }

        trend!("σ", branching_ratio);
        trend!("<k>", mean_degree);
        trend!("C", clustering);
        trend!("H", homogeneity);
        trend!("SNR", snr_mean);

        // 互信息需要特殊处理（Option）
        {
            let values: Vec<f64> = self.history.iter().filter_map(|s| s.mutual_info).collect();
            if values.len() >= 2 {
                let slope = linear_regression_slope(&values);
                let dir = classify_trend(slope, &values);
                results.push(Trend {
                    name: "I",
                    first: values[0],
                    last: *values.last().unwrap(),
                    slope,
                    direction: dir,
                });
            } else {
                results.push(Trend {
                    name: "I",
                    first: 0.0,
                    last: 0.0,
                    slope: 0.0,
                    direction: "⚠样本不足",
                });
            }
        }

        results
    }
}

fn linear_regression_slope(values: &[f64]) -> f64 {
    let n = values.len() as f64;
    if n < 2.0 {
        return 0.0;
    }
    let x_mean = (n - 1.0) / 2.0;
    let y_mean = values.iter().sum::<f64>() / n;
    let mut num = 0.0;
    let mut den = 0.0;
    for (i, &y) in values.iter().enumerate() {
        let x = i as f64;
        num += (x - x_mean) * (y - y_mean);
        den += (x - x_mean).powi(2);
    }
    if den.abs() < 1e-15 {
        0.0
    } else {
        num / den
    }
}

fn classify_trend(slope: f64, values: &[f64]) -> &'static str {
    if values.len() < 2 {
        return "—";
    }
    let min_v = values.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_v = values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let span = (max_v - min_v).abs();
    // 用斜率 × 轮数得到总变化量，与值域比较
    let total_change = (slope * (values.len() - 1) as f64).abs();
    let threshold = if span > 1e-10 { span * 0.15 } else { 1e-6 };
    if total_change < threshold {
        "稳定"
    } else if slope > 0.0 {
        "↑"
    } else {
        "↓"
    }
}

// ─────────────────────────────────────────────────────────────
// 评估链主体
// ─────────────────────────────────────────────────────────────

/// 完整的六层评估链
pub struct EvaluationChain {
    pub config: EvalConfig,
    pub dynamics: DynamicsEvaluator,
    pub topology: TopologyEvaluator,
    pub response: ResponseTensor,
    pub information: InformationEvaluator,
    pub reliability: ReliabilityEvaluator,
    pub temporal: TemporalTracker,

    // 内部状态
    round_count: u32,
    round_start_tick: u64,
    prev_digit: Option<usize>,
    digit_fire_accumulator: usize,
    digit_early_fire_accumulator: usize,
    digit_near_fire_accumulator: usize,
    digit_transmitter_accumulator: Vec<usize>,
    neural_centroid: Vec3,
}

impl EvaluationChain {
    pub fn new(constants: &PhysicsConstants) -> Self {
        let config = EvalConfig::from_constants(constants);
        Self {
            dynamics: DynamicsEvaluator::new(),
            topology: TopologyEvaluator::new(),
            response: ResponseTensor::new(&config),
            information: InformationEvaluator::new(&config),
            reliability: ReliabilityEvaluator::new(&config),
            temporal: TemporalTracker::new(),
            round_count: 0,
            round_start_tick: 0,
            prev_digit: None,
            digit_fire_accumulator: 0,
            digit_early_fire_accumulator: 0,
            digit_near_fire_accumulator: 0,
            digit_transmitter_accumulator: vec![0; config.n_transmitter_types],
            neural_centroid: Vec3::new(0.0, 0.0, 0.0),
            config,
        }
    }

    /// 更新神经元质心（用于空间分桶）
    pub fn update_centroid(&mut self, entities: &EntityStore) {
        let mut cx = 0.0_f32;
        let mut cy = 0.0_f32;
        let mut cz = 0.0_f32;
        let mut n = 0usize;
        for neuron in entities.neurons() {
            cx += neuron.position.x;
            cy += neuron.position.y;
            cz += neuron.position.z;
            n += 1;
        }
        if n > 0 {
            let inv = 1.0 / n as f32;
            self.neural_centroid = Vec3::new(cx * inv, cy * inv, cz * inv);
        }
    }

    /// 每 tick 调用：喂入发放事件和刺激上下文
    pub fn feed_tick(
        &mut self,
        fire_events: &[FireEvent],
        current_tick: u64,
        _observe_note: Option<&str>,
    ) {
        // 解析当前数字
        let tpd = self.config.ticks_per_digit as u64;
        let current_digit = ((current_tick / tpd) % 10) as usize;
        let tick_in_digit = (current_tick % tpd) as u32;

        // Layer 1: 动力学
        self.dynamics.feed_tick(fire_events.len());

        // 检测数字切换
        if let Some(prev) = self.prev_digit {
            if prev != current_digit {
                // 上一个数字展示完毕
                self.response.mark_digit_complete(prev);
                self.reliability.mark_digit_complete(prev);
                self.information.feed_digit_response(
                    prev,
                    self.digit_fire_accumulator,
                    self.digit_early_fire_accumulator,
                    self.digit_near_fire_accumulator,
                    &self.digit_transmitter_accumulator,
                );
                self.digit_fire_accumulator = 0;
                self.digit_early_fire_accumulator = 0;
                self.digit_near_fire_accumulator = 0;
                for v in &mut self.digit_transmitter_accumulator {
                    *v = 0;
                }

                // 检测完整轮次（从 9 切换到 0）
                if prev == 9 && current_digit == 0 {
                    self.round_count += 1;
                }
            }
        }
        self.prev_digit = Some(current_digit);

        // Layer 3 + Layer 5: 发放张量
        self.response.feed_tick(
            fire_events,
            current_digit,
            tick_in_digit,
            &self.neural_centroid,
        );
        self.reliability.feed_tick(
            fire_events,
            current_digit,
            tick_in_digit,
            &self.neural_centroid,
        );

        // Layer 4 原始特征累积（不改变宇宙状态，仅观测）
        self.digit_fire_accumulator += fire_events.len();
        let early_threshold = self.config.ticks_per_digit / 2;
        for ev in fire_events {
            if tick_in_digit < early_threshold {
                self.digit_early_fire_accumulator += 1;
            }
            let dist = ev.position.distance(&self.neural_centroid);
            let s_bin = spatial_bin(dist, self.config.space_radius, self.config.spatial_bins);
            if s_bin == 0 {
                self.digit_near_fire_accumulator += 1;
            }
            let k = ev.transmitter_type.min(self.config.n_transmitter_types - 1);
            self.digit_transmitter_accumulator[k] += 1;
        }
    }

    /// 生成评估报告（每轮结束时调用）
    pub fn generate_report(
        &mut self,
        entities: &EntityStore,
        snapshot: &UniverseSnapshot,
    ) -> EvalReport {
        // 更新质心
        self.update_centroid(entities);

        // Layer 1
        let dynamics = self.dynamics.evaluate();
        // Layer 2
        let topology = self.topology.evaluate(entities);
        // Layer 3
        let response = self.response.evaluate();
        // Layer 4
        let information = self.information.evaluate();
        // Layer 5
        let reliability = self.reliability.evaluate();

        // 时间演化快照
        let round_snap = RoundSnapshot {
            round: self.round_count,
            tick_range: (self.round_start_tick, snapshot.tick),
            neuron_count: snapshot.neuron_count,
            energy_pool: snapshot.energy_pool,
            branching_ratio: dynamics.branching_ratio,
            avalanche_alpha: dynamics.alpha,
            autocorrelation_time: dynamics.autocorrelation_time,
            mean_degree: topology.mean_degree,
            clustering: topology.clustering_coefficient,
            small_world_sigma: topology.small_world_sigma,
            ei_ratio: topology.ei_ratio,
            homogeneity: response.homogeneity,
            mutual_info: information.mutual_info,
            snr_mean: reliability.snr_mean,
            fano_mean: reliability.fano_mean,
        };
        self.temporal.push(round_snap);

        let trends = self.temporal.trends();

        let report = EvalReport {
            round: self.round_count,
            dynamics,
            topology,
            response,
            information,
            reliability,
            trends,
        };

        // 重置当轮累积器
        self.dynamics.reset();
        self.round_start_tick = snapshot.tick;

        report
    }

    /// 当前轮次
    pub fn current_round(&self) -> u32 {
        self.round_count
    }

    /// 返回 HUD 摘要（一行字符串）
    pub fn hud_summary(&self) -> String {
        let hist = &self.temporal.history;
        if hist.is_empty() {
            return String::from("评估: 等待首轮数据...");
        }
        let last = hist.last().unwrap();
        let mi_str = match last.mutual_info {
            Some(v) => format!("{:.2}b", v),
            None => "⚠".to_string(),
        };
        format!(
            "L1:σ={:.2} | L2:<k>={:.1} | L3:H={:.2} | L4:I={} | L5:SNR={:.1}",
            last.branching_ratio, last.mean_degree, last.homogeneity, mi_str, last.snr_mean,
        )
    }
}

/// 评估报告（一轮的完整结果）
#[derive(Debug, Clone)]
pub struct EvalReport {
    pub round: u32,
    pub dynamics: DynamicsResult,
    pub topology: TopologyResult,
    pub response: ResponseResult,
    pub information: InformationResult,
    pub reliability: ReliabilityResult,
    pub trends: Vec<Trend>,
}

impl EvalReport {
    pub fn print(&self) {
        println!();
        println!(
            "══════════════════════ 评估报告 (第 {} 轮) ══════════════════════",
            self.round
        );
        println!();

        // Layer 1
        println!("── Layer 1: 动力学体制 ──");
        let alpha_str = match self.dynamics.alpha {
            Some(a) => format!("{:.2}", a),
            None => "⚠样本不足".to_string(),
        };
        println!(
            "  雪崩数: {} | 均值大小: {:.1} | 最大: {} | α ≈ {}",
            self.dynamics.avalanche_count,
            self.dynamics.avalanche_mean_size,
            self.dynamics.avalanche_max_size,
            alpha_str,
        );
        println!(
            "  分支比 σ = {:.2} | 自相关 τ_c = {:.0} tick | 体制: {}",
            self.dynamics.branching_ratio, self.dynamics.autocorrelation_time, self.dynamics.regime,
        );
        println!();

        // Layer 2
        println!("── Layer 2: 网络结构 ──");
        let sw_str = match self.topology.small_world_sigma {
            Some(v) => format!("{:.1}", v),
            None => "—".to_string(),
        };
        let apl_str = match self.topology.avg_path_length {
            Some(v) => format!("{:.1}", v),
            None => "—".to_string(),
        };
        println!(
            "  神经元: {} | 突触: {} | 平均度: {:.1} | E/I = {:.1}",
            self.topology.neuron_count,
            self.topology.synapse_count,
            self.topology.mean_degree,
            self.topology.ei_ratio,
        );
        println!(
            "  聚类系数 C = {:.3} | 路径长度 L = {} | 小世界 σ_SW = {}",
            self.topology.clustering_coefficient, apl_str, sw_str,
        );
        println!();

        // Layer 3
        println!("── Layer 3: 响应张量 ──");
        println!("  同质性 H = {:.3}", self.response.homogeneity);
        print!("  各数字发放率:");
        for (d, &rate) in self.response.digit_rates.iter().enumerate() {
            print!(" d{}={:.1}", d, rate);
        }
        println!();
        println!();

        // Layer 4
        println!("── Layer 4: 信息含量 ──");
        match self.information.mutual_info {
            Some(mi) => {
                println!(
                    "  I(D; R) = {:.3} bit / {:.2} bit ({:.1}%)",
                    mi,
                    self.information.max_possible,
                    self.information.percent.unwrap_or(0.0),
                );
            }
            None => {
                println!("  I(D; R) = ⚠ 样本不足（需要至少 {} 轮数据）", 10);
            }
        }
        println!();

        // Layer 5
        println!("── Layer 5: 可靠性 ──");
        println!(
            "  SNR 均值: {:.1} | Fano 均值: {:.2} | 最稳定: d={} (SNR={:.1}) | 最不稳定: d={} (SNR={:.1})",
            self.reliability.snr_mean,
            self.reliability.fano_mean,
            self.reliability.most_stable_digit,
            self.reliability.most_stable_snr,
            self.reliability.least_stable_digit,
            self.reliability.least_stable_snr,
        );
        println!();

        // 时间演化趋势
        if !self.trends.is_empty() {
            println!("── 时间演化 ──");
            for t in &self.trends {
                if t.direction == "⚠样本不足" {
                    if t.name == "I" {
                        if let Some(mi) = self.information.mutual_info {
                            print!("  I: 当前={:.3} (样本不足)", mi);
                        } else {
                            print!("  I: ⚠样本不足");
                        }
                    } else {
                        print!("  {}: ⚠样本不足", t.name);
                    }
                } else {
                    print!(
                        "  {}: {:.2} → {:.2} ({})",
                        t.name, t.first, t.last, t.direction
                    );
                }
                print!("  ");
            }
            println!();
        }

        println!("══════════════════════════════════════════════════════════════");
        println!();
    }
}
