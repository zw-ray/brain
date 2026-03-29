//! # brain-constants
//!
//! 物理常数定义（对应 LAWS.md 附录：物理常数表）
//!
//! 所有常数集中在 `PhysicsConstants` 结构体中，通过引用传递给各子系统。
//! 提供 `Default` 实现作为基准参数集。

use rand::Rng;
use serde::{Deserialize, Serialize};

fn default_isolated_neuron_max_age() -> u64 {
    1_000_000
}

fn default_chemotaxis_strength() -> f32 {
    0.1
}

fn default_electrotaxis_strength() -> f32 {
    0.1
}

fn default_field_absorption_rate() -> f32 {
    0.05
}

fn default_wiring_distance_cost() -> f64 {
    0.02
}

/// 所有物理常数集中定义（LAWS.md 附录）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicsConstants {
    // ---- 空间常数 ----
    /// 宇宙球体半径
    pub space_radius: f32,

    // ---- 场常数 ----
    /// 神经递质类型数量
    pub n_transmitter_types: usize,
    /// 电场波传播速度（单位/tick）
    pub wave_speed_electrical: f32,
    /// 化学场扩散速度（单位/tick）
    pub wave_speed_chemical: f32,
    /// 电场波空间衰减率
    pub electrical_decay_rate: f32,
    /// 电场时间衰减率
    pub electrical_temporal_decay: f32,
    /// 化学场空间衰减率
    pub chemical_spatial_decay: f32,
    /// 化学场时间衰减率
    pub chemical_temporal_decay: f32,
    /// 化学场扩散系数
    pub diffusion_rate: f32,
    /// 电场→膜电位耦合系数
    pub electrical_coupling: f32,
    /// 化学场→膜电位耦合系数
    pub chemical_coupling: f32,
    /// 神经元发放时产生的电场波振幅（LAWS §2.4）
    pub fire_electrical_amplitude: f32,
    /// 神经元发放时释放的化学场波振幅（LAWS §2.4）
    pub fire_chemical_amplitude: f32,
    /// 初始场噪声幅度
    pub initial_field_noise_amplitude: f32,

    // ---- 神经元常数 ----
    /// 静息电位
    pub resting_potential: f32,
    /// 默认发放阈值
    pub default_threshold: f32,
    /// 膜电位泄漏系数
    pub leak_rate: f32,
    /// 不应期长度（tick）
    pub refractory_period: u32,
    /// 发放后阈值升高量
    pub threshold_increase: f32,
    /// 阈值回落速率
    pub threshold_decay: f32,
    /// 发放能量消耗
    pub fire_energy_cost: f32,
    /// 发放最低能量
    pub min_fire_energy: f32,
    /// 能量效率阈值：低于此值时工作效率按比例降低（LAWS §2.7.2）
    pub energy_efficiency_threshold: f32,
    /// 能量危急阈值：持续低于此值将触发饥饿凋亡（LAWS §2.7.3）
    pub energy_critical_threshold: f32,
    /// 能量饥饿致死所需的持续 tick 数（LAWS §2.7.3）
    pub energy_starvation_ticks: u64,
    /// 每 tick 基础代谢消耗（活着就要耗能，LAWS §2.7.4）
    pub neuron_basal_energy_cost: f32,
    /// 兴奋性比例
    pub excitatory_ratio: f32,
    /// 最大自然寿命（tick）
    pub max_neuron_age: u64,
    /// 每次发放延寿量（tick）
    pub fire_longevity_bonus: u64,
    /// 最大延寿上限（tick）
    pub max_longevity_extension: u64,

    // ---- 受体特化常数 ----
    /// 受体敏感度上调速率
    pub receptor_learning_rate: f32,
    /// 受体敏感度衰减速率
    pub receptor_decay_rate: f32,

    // ---- 突触常数 ----
    /// 最大权重
    pub max_weight: f32,
    /// 最小权重
    pub min_weight: f32,
    /// 活跃度衰减系数
    pub activity_decay: f32,
    /// 使用时活跃度增加
    pub activity_boost: f32,
    /// 普通权重衰减率
    pub weight_decay_rate: f32,
    /// 巩固后权重衰减率
    pub consolidated_decay_rate: f32,
    /// 巩固触发阈值
    pub consolidation_threshold: f32,
    /// 巩固解除系数
    pub deconsolidation_factor: f32,
    /// 幼体保护期（tick）
    pub young_protection_age: u64,
    /// 最小传导延迟（tick）
    pub min_delay: u32,
    /// 最大传导延迟（tick）
    pub max_delay: u32,
    /// 新突触初始权重
    pub new_synapse_weight: f32,
    /// 新突触初始活跃度
    pub initial_activity: f32,

    // ---- STDP 常数 ----
    /// LTP 学习率
    pub a_plus: f32,
    /// LTD 学习率
    pub a_minus: f32,
    /// 时间窗口（tick）
    pub stdp_window: u32,

    // ---- 结构常数 ----
    /// 修剪周期（tick）
    pub prune_interval: u64,
    /// 修剪活跃度阈值
    pub prune_activity_threshold: f32,
    /// 权重保护阈值
    pub weight_protection_threshold: f32,
    /// 赤字期额外修剪概率
    pub deficit_prune_probability: f32,
    /// 突触生长周期（tick）
    pub growth_interval: u64,
    /// 活跃判定窗口（tick）
    pub growth_fire_recency: u64,
    /// 生长最大距离
    pub growth_max_distance: f32,
    /// 每次最多新突触数
    pub max_new_synapses_per_growth: u32,
    /// 新突触为反馈连接的概率
    pub feedback_ratio: f32,
    /// 轴突探索性生长概率：活跃神经元向不活跃的空间邻居建立试探性连接的概率（LAWS §4.2）
    pub exploration_growth_probability: f32,
    /// 每次发放增加的分裂压力
    pub growth_pressure_per_fire: f32,
    /// 分裂压力每 tick 衰减率
    pub growth_pressure_decay: f32,
    /// 触发分裂的压力阈值
    pub division_threshold: f32,
    /// 分裂所需的最低能量（母体能量低于此值时不允许分裂）
    pub division_min_energy: f32,
    /// 分裂放置半径
    pub neurogenesis_placement_radius: f32,
    /// 化学趋化偏移权重（LAWS §4.3）：0 为纯随机放置，1 为完全沿梯度方向
    #[serde(default = "default_chemotaxis_strength")]
    pub chemotaxis_strength: f32,
    /// 电趋化偏移权重（LAWS §4.3 galvanotaxis）：新生细胞沿电场梯度正方向迁移的强度
    #[serde(default = "default_electrotaxis_strength")]
    pub electrotaxis_strength: f32,
    /// 场吸收率（LAWS §2.3.1）：神经元耦合场时衰减该格点场值的比例（Beer-Lambert 离散化）
    #[serde(default = "default_field_absorption_rate")]
    pub field_absorption_rate: f32,
    /// 凋亡扫描周期（tick）
    pub neuron_cull_interval: u64,
    /// 幼体保护期（tick）
    pub neuron_young_ticks: u64,
    /// 沉默凋亡阈值（tick）
    pub silence_death_threshold: u64,
    /// 凋亡保护发放数
    pub death_protection_fires: u64,
    /// 孤立神经元沉默凋亡阈值（tick）：孤立神经元不占用网络资源，沉默回收阈值更长（LAWS §4.4.1）
    pub isolated_silence_threshold: u64,
    /// 新生期高敏态持续时长（tick）：期间神经元更易建立突触（LAWS §4.3.1）
    pub neonate_sensitive_period: u64,
    /// 新生期探索性生长概率倍率（LAWS §4.3.1）
    pub neonate_growth_multiplier: f32,
    /// 神经发生信号振幅：新神经元诞生时释放的化学场脉冲强度
    pub neurogenesis_signal_amplitude: f32,
    /// 遁去的一适用时的自然衰老上限（tick），叠加 longevity_extension（LAWS §4.4.4）
    #[serde(default = "default_isolated_neuron_max_age")]
    pub isolated_neuron_max_age: u64,
    /// 每 tick 最大新生神经元数（防冷启动暴涨）
    pub max_neurogenesis_per_tick: usize,
    /// 已废弃：LAWS §7.1 要求网络规模由能量收支自然约束，不设硬编码上限。
    /// 保留字段仅为序列化兼容，不再用于神经发生限制。
    pub max_neuron_count: usize,

    // ---- 代谢常数 ----
    /// 每 tick 恒定注入能量池的纯能量供给
    pub external_power_input: f64,
    /// 每神经元每 tick 维持成本
    pub neuron_cost: f64,
    /// 每突触每 tick 维持成本
    pub synapse_cost: f64,
    /// 突触布线距离成本系数（LAWS §5.1）——每条突触的额外维持成本与 distance/SPACE_RADIUS 成正比
    #[serde(default = "default_wiring_distance_cost")]
    pub wiring_distance_cost: f64,
    /// 每次发放代谢成本
    pub fire_cost: f64,
    /// 能量池每 tick 保留比例（略小于 1）
    pub energy_dissipation_rate: f64,
    /// 初始代谢储备
    pub initial_energy_reserve: f64,
    /// 盈余/赤字判定阈值
    pub surplus_threshold: f64,
    /// 储备危急阈值
    pub reserve_critical: f64,
    /// 盈余时生长倍率
    pub surplus_growth_multiplier: f32,
    /// 赤字时生长倍率
    pub deficit_growth_multiplier: f32,
    /// 早期生长支持窗口（tick）（LAWS §5.3）
    pub early_growth_ticks: u64,
    /// 早期生长倍率（LAWS §5.3）
    pub early_growth_multiplier: f32,
    /// 每 tick 从能量池提取的可分配比例（LAWS §5.4）
    pub energy_pool_allocation_rate: f64,
    /// 所有神经元的基础能量获取优先级（LAWS §5.4）
    pub base_energy_priority: f32,
    /// 发放贡献对优先级的权重（LAWS §5.4）
    pub fire_priority_weight: f32,
    /// 突触活跃度对优先级的权重（LAWS §5.4）
    pub synapse_priority_weight: f32,
    /// 突触连接数量对优先级的权重（LAWS §5.4）——连接越多，营养通道越多
    pub synapse_count_priority_weight: f32,
    /// 计算发放贡献的时间窗口（tick）（LAWS §5.4）
    pub priority_fire_window: u64,
    /// 能量吸收效率（< 1.0，分配过程中的热力学损耗）（LAWS §5.4）
    pub energy_absorption_efficiency: f32,

    // ---- 短时程突触抑制常数（LAWS §2.5.1）----
    /// 每次传导的囊泡消耗比例（0–1）
    pub std_depletion_rate: f32,
    /// 囊泡恢复时间常数（tick）
    pub std_recovery_tau: f32,

    // ---- 短时程突触易化常数（LAWS §2.5.2）----
    /// 基础释放概率 U（0–1）
    pub stf_base_utilization: f32,
    /// 易化恢复时间常数（tick）
    pub stf_recovery_tau: f32,

    // ---- 稳态内在可塑性常数（LAWS §2.8）----
    /// 目标发放率（每 tick 发放概率）
    pub target_fire_rate: f32,
    /// 稳态时间常数（tick）
    pub homeostatic_tau: f32,
    /// 阈值调节速率
    pub homeostatic_rate: f32,
    /// 阈值偏移上限
    pub homeostatic_max_offset: f32,

    // ---- 突触缩放常数（LAWS §3.5）----
    /// 目标总输入权重
    pub scaling_target: f32,
    /// 缩放执行周期（tick）
    pub scaling_interval: u64,

    // ---- 场热涨落常数（LAWS §2.2.1）----
    /// 热涨落注入间隔（tick）
    pub field_noise_interval: u64,
    /// 热涨落波动振幅（远小于初始噪声）
    pub field_noise_amplitude: f32,

    // ---- 视觉转导器常数 ----
    /// 视觉电流缩放系数
    pub visual_current_scale: f32,
}

impl Default for PhysicsConstants {
    /// 基准参数集——经验性初始值，需通过实验迭代调优
    fn default() -> Self {
        Self {
            // ---- 空间 ----
            space_radius: 100.0,

            // ---- 场 ----
            n_transmitter_types: 4,
            wave_speed_electrical: 10.0,
            wave_speed_chemical: 0.5,
            electrical_decay_rate: 0.15,
            electrical_temporal_decay: 0.85,
            chemical_spatial_decay: 0.10,
            chemical_temporal_decay: 0.85,
            diffusion_rate: 0.05,
            electrical_coupling: 0.5,
            chemical_coupling: 2.0,
            fire_electrical_amplitude: 0.1,
            fire_chemical_amplitude: 0.5,
            initial_field_noise_amplitude: 10.0,

            // ---- 神经元 ----
            resting_potential: 0.0,
            default_threshold: 1.0,
            leak_rate: 0.95,
            refractory_period: 12,
            threshold_increase: 2.0,
            threshold_decay: 0.95,
            fire_energy_cost: 0.1,
            min_fire_energy: 0.2,
            energy_efficiency_threshold: 0.5,
            energy_critical_threshold: 0.1,
            energy_starvation_ticks: 200,
            neuron_basal_energy_cost: 0.001,
            excitatory_ratio: 0.8,
            max_neuron_age: 100_000,
            fire_longevity_bonus: 10,
            max_longevity_extension: 50_000,

            // ---- 受体特化 ----
            receptor_learning_rate: 0.05,
            receptor_decay_rate: 0.01,

            // ---- 突触 ----
            max_weight: 1.0,
            min_weight: 0.0,
            activity_decay: 0.995,
            activity_boost: 0.1,
            weight_decay_rate: 0.9999,
            consolidated_decay_rate: 0.999999,
            consolidation_threshold: 0.7,
            deconsolidation_factor: 0.5,
            young_protection_age: 100,
            min_delay: 1,
            max_delay: 10,
            new_synapse_weight: 0.1,
            initial_activity: 0.5,

            // ---- STDP ----
            a_plus: 0.01,
            a_minus: 0.012,
            stdp_window: 20,

            // ---- 结构 ----
            prune_interval: 100,
            prune_activity_threshold: 0.01,
            weight_protection_threshold: 0.3,
            deficit_prune_probability: 0.1,
            growth_interval: 5,
            growth_fire_recency: 2,
            growth_max_distance: 3.0,
            max_new_synapses_per_growth: 5,
            feedback_ratio: 0.2,
            exploration_growth_probability: 0.1,
            growth_pressure_per_fire: 0.3,
            growth_pressure_decay: 0.995,
            division_threshold: 2.0,
            division_min_energy: 0.3,
            neurogenesis_placement_radius: 20.0,
            chemotaxis_strength: 0.1,
            electrotaxis_strength: 0.4,
            field_absorption_rate: 0.15,
            neuron_cull_interval: 200,
            neuron_young_ticks: 500,
            silence_death_threshold: 1000,
            isolated_silence_threshold: 5000,
            death_protection_fires: 5,
            neonate_sensitive_period: 1000,
            neonate_growth_multiplier: 3.0,
            neurogenesis_signal_amplitude: 5.0,
            isolated_neuron_max_age: 1_000_000,
            max_neurogenesis_per_tick: 3,
            max_neuron_count: 200,

            // ---- 代谢 ----
            external_power_input: 12.0,
            neuron_cost: 0.01,
            synapse_cost: 0.001,
            wiring_distance_cost: 0.02,
            fire_cost: 0.005,
            energy_dissipation_rate: 0.998,
            initial_energy_reserve: 200.0,
            surplus_threshold: 0.15,
            reserve_critical: 3.0,
            surplus_growth_multiplier: 2.0,
            deficit_growth_multiplier: 0.1,
            early_growth_ticks: 1000,
            early_growth_multiplier: 1.5,
            energy_pool_allocation_rate: 0.05,
            base_energy_priority: 0.01,
            fire_priority_weight: 0.5,
            synapse_priority_weight: 0.2,
            synapse_count_priority_weight: 0.3,
            priority_fire_window: 50,
            energy_absorption_efficiency: 0.9,

            // ---- 短时程突触抑制（LAWS §2.5.1）----
            std_depletion_rate: 0.3,
            std_recovery_tau: 50.0,

            // ---- 短时程突触易化（LAWS §2.5.2）----
            stf_base_utilization: 0.2,
            stf_recovery_tau: 200.0,

            // ---- 稳态内在可塑性（LAWS §2.8）----
            target_fire_rate: 0.02,
            homeostatic_tau: 1000.0,
            homeostatic_rate: 0.001,
            homeostatic_max_offset: 2.0,

            // ---- 突触缩放（LAWS §3.5）----
            scaling_target: 2.0,
            scaling_interval: 200,

            // ---- 场热涨落（LAWS §2.2.1）----
            field_noise_interval: 10,
            field_noise_amplitude: 0.5,

            // ---- 视觉转导器 ----
            visual_current_scale: 8.0,
        }
    }
}

impl PhysicsConstants {
    /// 在基准值附近随机扰动，生成一组新的宇宙常数。
    ///
    /// 每个参数在 `[default × lo_ratio, default × hi_ratio]` 范围内均匀采样，
    /// 然后 clamp 到物理合法范围。离散量（usize/u32/u64）取整。
    /// 部分结构性约束（如 min_delay ≤ max_delay）在随机后修正。
    pub fn randomize<R: Rng>(rng: &mut R) -> Self {
        let d = Self::default();

        // 辅助：f32 在 [lo, hi] 范围内均匀
        let rf = |rng: &mut R, base: f32, lo_r: f32, hi_r: f32| -> f32 {
            rng.gen_range(base * lo_r..=base * hi_r)
        };
        // 辅助：f64
        let rf64 = |rng: &mut R, base: f64, lo_r: f64, hi_r: f64| -> f64 {
            rng.gen_range(base * lo_r..=base * hi_r)
        };
        // 辅助：u64
        let ru64 = |rng: &mut R, base: u64, lo_r: f64, hi_r: f64| -> u64 {
            rng.gen_range((base as f64 * lo_r) as u64..=(base as f64 * hi_r) as u64)
        };
        // 辅助：u32
        let ru32 = |rng: &mut R, base: u32, lo_r: f64, hi_r: f64| -> u32 {
            rng.gen_range((base as f64 * lo_r) as u32..=(base as f64 * hi_r) as u32)
        };

        // ---- 空间 ----
        let space_radius = rf(rng, d.space_radius, 0.5, 2.0);

        // ---- 场 ----
        let n_transmitter_types = rng.gen_range(2..=8usize);
        let wave_speed_electrical = rf(rng, d.wave_speed_electrical, 0.5, 2.0);
        let wave_speed_chemical = rf(rng, d.wave_speed_chemical, 0.3, 3.0);
        let electrical_decay_rate = rf(rng, d.electrical_decay_rate, 0.5, 2.0);
        let electrical_temporal_decay = rng.gen_range(0.85..=0.99);
        let chemical_spatial_decay = rf(rng, d.chemical_spatial_decay, 0.3, 3.0);
        let chemical_temporal_decay = rng.gen_range(0.85..=0.99);
        let diffusion_rate = rf(rng, d.diffusion_rate, 0.3, 3.0);
        let electrical_coupling = rf(rng, d.electrical_coupling, 0.3, 3.0);
        let chemical_coupling = rf(rng, d.chemical_coupling, 0.3, 3.0);
        let fire_electrical_amplitude = rf(rng, d.fire_electrical_amplitude, 0.3, 3.0);
        let fire_chemical_amplitude = rf(rng, d.fire_chemical_amplitude, 0.3, 3.0);
        let initial_field_noise_amplitude = rf(rng, d.initial_field_noise_amplitude, 0.5, 2.0);

        // ---- 神经元 ----
        let resting_potential = d.resting_potential; // 保持 0
        let default_threshold = rf(rng, d.default_threshold, 0.5, 2.0);
        let leak_rate = rng.gen_range(0.85..=0.99);
        let refractory_period = ru32(rng, d.refractory_period, 0.5, 2.0);
        let threshold_increase = rf(rng, d.threshold_increase, 0.5, 2.0);
        let threshold_decay = rng.gen_range(0.85..=0.99);
        let fire_energy_cost = rf(rng, d.fire_energy_cost, 0.3, 3.0);
        let min_fire_energy = rf(rng, d.min_fire_energy, 0.5, 2.0);
        let energy_efficiency_threshold = rng.gen_range(0.2..=0.8);
        let energy_critical_threshold = rng.gen_range(0.05..=0.3);
        let energy_starvation_ticks = ru64(rng, d.energy_starvation_ticks, 0.5, 2.0);
        let neuron_basal_energy_cost = rf(rng, d.neuron_basal_energy_cost, 0.3, 3.0);
        let excitatory_ratio = rng.gen_range(0.6..=0.9);
        let max_neuron_age = ru64(rng, d.max_neuron_age, 0.5, 2.0);
        let fire_longevity_bonus = ru64(rng, d.fire_longevity_bonus, 0.5, 2.0);
        let max_longevity_extension = ru64(rng, d.max_longevity_extension, 0.5, 2.0);

        // ---- 受体特化 ----
        let receptor_learning_rate = rf(rng, d.receptor_learning_rate, 0.3, 3.0);
        let receptor_decay_rate = rf(rng, d.receptor_decay_rate, 0.3, 3.0);

        // ---- 突触 ----
        let max_weight = d.max_weight; // 保持 1.0
        let min_weight = d.min_weight; // 保持 0.0
        let activity_decay = rng.gen_range(0.98..=0.999);
        let activity_boost = rf(rng, d.activity_boost, 0.5, 2.0);
        let weight_decay_rate = rng.gen_range(0.999..=0.99999);
        let consolidated_decay_rate = rng.gen_range(0.99999..=0.9999999);
        let consolidation_threshold = rng.gen_range(0.5..=0.9);
        let deconsolidation_factor = rng.gen_range(0.3..=0.7);
        let young_protection_age = ru64(rng, d.young_protection_age, 0.5, 2.0);
        let min_delay = ru32(rng, d.min_delay, 0.5, 2.0).max(1);
        let max_delay_raw = ru32(rng, d.max_delay, 0.5, 2.0);
        let max_delay = max_delay_raw.max(min_delay + 1);
        let new_synapse_weight =
            rf(rng, d.new_synapse_weight, 0.5, 2.0).clamp(min_weight, max_weight);
        let initial_activity = rng.gen_range(0.2..=0.8);

        // ---- STDP ----
        let a_plus = rf(rng, d.a_plus, 0.3, 3.0);
        let a_minus = rf(rng, d.a_minus, 0.3, 3.0);
        let stdp_window = ru32(rng, d.stdp_window, 0.5, 2.0).max(5);

        // ---- 结构 ----
        let prune_interval = ru64(rng, d.prune_interval, 0.5, 2.0).max(10);
        let prune_activity_threshold = rf(rng, d.prune_activity_threshold, 0.3, 3.0);
        let weight_protection_threshold =
            rf(rng, d.weight_protection_threshold, 0.5, 2.0).clamp(0.0, max_weight);
        let deficit_prune_probability = rng.gen_range(0.05..=0.3);
        let growth_interval = ru64(rng, d.growth_interval, 0.5, 2.0).max(1);
        let growth_fire_recency = ru64(rng, d.growth_fire_recency, 0.5, 3.0).max(1);
        let growth_max_distance = rf(rng, d.growth_max_distance, 0.5, 3.0);
        let max_new_synapses_per_growth = ru32(rng, d.max_new_synapses_per_growth, 0.5, 2.0).max(1);
        let feedback_ratio = rng.gen_range(0.05..=0.4);
        let exploration_growth_probability = rng.gen_range(0.03..=0.3);
        let growth_pressure_per_fire = rf(rng, d.growth_pressure_per_fire, 0.5, 2.0);
        let growth_pressure_decay = rng.gen_range(0.98..=0.999);
        let division_threshold = rf(rng, d.division_threshold, 0.5, 2.0);
        let division_min_energy = rng.gen_range(0.15..=0.5);
        let neurogenesis_placement_radius = rf(rng, d.neurogenesis_placement_radius, 0.5, 2.0);
        let chemotaxis_strength = rng.gen_range(0.0..=0.5);
        let electrotaxis_strength = rng.gen_range(0.0..=0.5);
        let field_absorption_rate = rng.gen_range(0.01..=0.2);
        let neuron_cull_interval = ru64(rng, d.neuron_cull_interval, 0.5, 2.0).max(50);
        let neuron_young_ticks = ru64(rng, d.neuron_young_ticks, 0.5, 2.0);
        let silence_death_threshold = ru64(rng, d.silence_death_threshold, 0.5, 2.0);
        let death_protection_fires = ru64(rng, d.death_protection_fires, 0.5, 2.0).max(1);
        let isolated_silence_threshold = ru64(rng, d.isolated_silence_threshold, 0.5, 2.0);
        let neonate_sensitive_period = ru64(rng, d.neonate_sensitive_period, 0.5, 2.0);
        let neonate_growth_multiplier = rf(rng, d.neonate_growth_multiplier, 0.5, 2.0);
        let neurogenesis_signal_amplitude = rf(rng, d.neurogenesis_signal_amplitude, 0.5, 2.0);
        let isolated_neuron_max_age = ru64(rng, d.isolated_neuron_max_age, 0.5, 2.0);
        let max_neurogenesis_per_tick = rng.gen_range(1..=4usize);
        let max_neuron_count = rng.gen_range(100..=400usize);

        // ---- 代谢 ----
        let external_power_input = rf64(rng, d.external_power_input, 0.5, 2.0);
        let neuron_cost = rf64(rng, d.neuron_cost, 0.3, 3.0);
        let synapse_cost = rf64(rng, d.synapse_cost, 0.3, 3.0);
        let wiring_distance_cost = rf64(rng, d.wiring_distance_cost, 0.3, 3.0);
        let fire_cost = rf64(rng, d.fire_cost, 0.3, 3.0);
        let energy_dissipation_rate = rng.gen_range(0.99..=0.999);
        let initial_energy_reserve = rf64(rng, d.initial_energy_reserve, 0.5, 2.0);
        let surplus_threshold = rf64(rng, d.surplus_threshold, 0.5, 2.0);
        let reserve_critical = rf64(rng, d.reserve_critical, 0.5, 2.0);
        let surplus_growth_multiplier = rf(rng, d.surplus_growth_multiplier, 0.5, 2.0);
        let deficit_growth_multiplier =
            rf(rng, d.deficit_growth_multiplier, 0.5, 2.0).clamp(0.01, 0.5);
        let early_growth_ticks = ru64(rng, d.early_growth_ticks, 0.5, 2.0);
        let early_growth_multiplier = rf(rng, d.early_growth_multiplier, 0.5, 2.0);
        let energy_pool_allocation_rate = rng.gen_range(0.02..=0.1);
        let base_energy_priority = rf(rng, d.base_energy_priority, 0.3, 3.0);
        let fire_priority_weight = rf(rng, d.fire_priority_weight, 0.5, 2.0);
        let synapse_priority_weight = rf(rng, d.synapse_priority_weight, 0.5, 2.0);
        let synapse_count_priority_weight = rf(rng, d.synapse_count_priority_weight, 0.5, 2.0);
        let priority_fire_window = ru64(rng, d.priority_fire_window, 0.5, 2.0).max(10);
        let energy_absorption_efficiency = rng.gen_range(0.7..=0.99);

        // ---- 短时程突触抑制（LAWS §2.5.1）----
        let std_depletion_rate = rng.gen_range(0.1..=0.5);
        let std_recovery_tau = rf(rng, d.std_recovery_tau, 0.5, 2.0).max(5.0);

        // ---- 短时程突触易化（LAWS §2.5.2）----
        let stf_base_utilization = rng.gen_range(0.1..=0.5);
        let stf_recovery_tau = rf(rng, d.stf_recovery_tau, 0.5, 2.0).max(20.0);

        // ---- 稳态内在可塑性（LAWS §2.8）----
        let target_fire_rate = rng.gen_range(0.005..=0.05);
        let homeostatic_tau = rf(rng, d.homeostatic_tau, 0.5, 2.0).max(100.0);
        let homeostatic_rate = rf(rng, d.homeostatic_rate, 0.3, 3.0);
        let homeostatic_max_offset = rf(rng, d.homeostatic_max_offset, 0.5, 2.0);

        // ---- 突触缩放（LAWS §3.5）----
        let scaling_target = rf(rng, d.scaling_target, 0.5, 2.0);
        let scaling_interval = ru64(rng, d.scaling_interval, 0.5, 2.0).max(50);

        // ---- 场热涨落 ----
        let field_noise_interval = ru64(rng, d.field_noise_interval, 0.5, 2.0).max(1);
        let field_noise_amplitude = rf(rng, d.field_noise_amplitude, 0.3, 3.0);

        // ---- 视觉 ----
        let visual_current_scale = rf(rng, d.visual_current_scale, 0.5, 2.0);

        Self {
            space_radius,
            n_transmitter_types,
            wave_speed_electrical,
            wave_speed_chemical,
            electrical_decay_rate,
            electrical_temporal_decay,
            chemical_spatial_decay,
            chemical_temporal_decay,
            diffusion_rate,
            electrical_coupling,
            chemical_coupling,
            fire_electrical_amplitude,
            fire_chemical_amplitude,
            initial_field_noise_amplitude,
            resting_potential,
            default_threshold,
            leak_rate,
            refractory_period,
            threshold_increase,
            threshold_decay,
            fire_energy_cost,
            min_fire_energy,
            energy_efficiency_threshold,
            energy_critical_threshold,
            energy_starvation_ticks,
            neuron_basal_energy_cost,
            excitatory_ratio,
            max_neuron_age,
            fire_longevity_bonus,
            max_longevity_extension,
            receptor_learning_rate,
            receptor_decay_rate,
            max_weight,
            min_weight,
            activity_decay,
            activity_boost,
            weight_decay_rate,
            consolidated_decay_rate,
            consolidation_threshold,
            deconsolidation_factor,
            young_protection_age,
            min_delay,
            max_delay,
            new_synapse_weight,
            initial_activity,
            a_plus,
            a_minus,
            stdp_window,
            prune_interval,
            prune_activity_threshold,
            weight_protection_threshold,
            deficit_prune_probability,
            growth_interval,
            growth_fire_recency,
            growth_max_distance,
            max_new_synapses_per_growth,
            feedback_ratio,
            exploration_growth_probability,
            growth_pressure_per_fire,
            growth_pressure_decay,
            division_threshold,
            division_min_energy,
            neurogenesis_placement_radius,
            chemotaxis_strength,
            electrotaxis_strength,
            field_absorption_rate,
            neuron_cull_interval,
            neuron_young_ticks,
            silence_death_threshold,
            death_protection_fires,
            isolated_silence_threshold,
            neonate_sensitive_period,
            neonate_growth_multiplier,
            neurogenesis_signal_amplitude,
            isolated_neuron_max_age,
            max_neurogenesis_per_tick,
            max_neuron_count,
            external_power_input,
            neuron_cost,
            synapse_cost,
            wiring_distance_cost,
            fire_cost,
            energy_dissipation_rate,
            initial_energy_reserve,
            surplus_threshold,
            reserve_critical,
            surplus_growth_multiplier,
            deficit_growth_multiplier,
            early_growth_ticks,
            early_growth_multiplier,
            energy_pool_allocation_rate,
            base_energy_priority,
            fire_priority_weight,
            synapse_priority_weight,
            synapse_count_priority_weight,
            priority_fire_window,
            energy_absorption_efficiency,
            std_depletion_rate,
            std_recovery_tau,
            stf_base_utilization,
            stf_recovery_tau,
            target_fire_rate,
            homeostatic_tau,
            homeostatic_rate,
            homeostatic_max_offset,
            scaling_target,
            scaling_interval,
            field_noise_interval,
            field_noise_amplitude,
            visual_current_scale,
        }
    }

    /// 将所有常数以表格形式打印到控制台
    pub fn print_table(&self, seed: u64) {
        println!("╔══════════════════════════════════════════════════════════════════════╗");
        println!(
            "║              宇宙常数表  (seed: {:>20})              ║",
            seed
        );
        println!("╠══════════════════════════════════════╦═══════════════════════════════╣");
        println!("║ 常数名                               ║ 值                            ║");
        println!("╠══════════════════════════════════════╬═══════════════════════════════╣");

        let rows: Vec<(&str, String)> = vec![
            // ---- 空间 ----
            ("space_radius", format!("{:.1}", self.space_radius)),
            // ---- 场 ----
            (
                "n_transmitter_types",
                format!("{}", self.n_transmitter_types),
            ),
            (
                "wave_speed_electrical",
                format!("{:.2}", self.wave_speed_electrical),
            ),
            (
                "wave_speed_chemical",
                format!("{:.3}", self.wave_speed_chemical),
            ),
            (
                "electrical_decay_rate",
                format!("{:.4}", self.electrical_decay_rate),
            ),
            (
                "electrical_temporal_decay",
                format!("{:.4}", self.electrical_temporal_decay),
            ),
            (
                "chemical_spatial_decay",
                format!("{:.4}", self.chemical_spatial_decay),
            ),
            (
                "chemical_temporal_decay",
                format!("{:.4}", self.chemical_temporal_decay),
            ),
            ("diffusion_rate", format!("{:.4}", self.diffusion_rate)),
            (
                "electrical_coupling",
                format!("{:.2}", self.electrical_coupling),
            ),
            (
                "chemical_coupling",
                format!("{:.2}", self.chemical_coupling),
            ),
            (
                "fire_electrical_amplitude",
                format!("{:.2}", self.fire_electrical_amplitude),
            ),
            (
                "fire_chemical_amplitude",
                format!("{:.2}", self.fire_chemical_amplitude),
            ),
            (
                "initial_field_noise_amp",
                format!("{:.2}", self.initial_field_noise_amplitude),
            ),
            // ---- 神经元 ----
            (
                "resting_potential",
                format!("{:.2}", self.resting_potential),
            ),
            (
                "default_threshold",
                format!("{:.3}", self.default_threshold),
            ),
            ("leak_rate", format!("{:.4}", self.leak_rate)),
            ("refractory_period", format!("{}", self.refractory_period)),
            (
                "threshold_increase",
                format!("{:.3}", self.threshold_increase),
            ),
            ("threshold_decay", format!("{:.4}", self.threshold_decay)),
            ("fire_energy_cost", format!("{:.4}", self.fire_energy_cost)),
            ("min_fire_energy", format!("{:.3}", self.min_fire_energy)),
            (
                "energy_efficiency_thresh",
                format!("{:.3}", self.energy_efficiency_threshold),
            ),
            (
                "energy_critical_thresh",
                format!("{:.3}", self.energy_critical_threshold),
            ),
            (
                "energy_starvation_ticks",
                format!("{}", self.energy_starvation_ticks),
            ),
            (
                "neuron_basal_energy_cost",
                format!("{:.5}", self.neuron_basal_energy_cost),
            ),
            ("excitatory_ratio", format!("{:.3}", self.excitatory_ratio)),
            ("max_neuron_age", format!("{}", self.max_neuron_age)),
            (
                "fire_longevity_bonus",
                format!("{}", self.fire_longevity_bonus),
            ),
            (
                "max_longevity_extension",
                format!("{}", self.max_longevity_extension),
            ),
            // ---- 受体特化 ----
            (
                "receptor_learning_rate",
                format!("{:.5}", self.receptor_learning_rate),
            ),
            (
                "receptor_decay_rate",
                format!("{:.5}", self.receptor_decay_rate),
            ),
            // ---- 突触 ----
            ("max_weight", format!("{:.2}", self.max_weight)),
            ("min_weight", format!("{:.2}", self.min_weight)),
            ("activity_decay", format!("{:.5}", self.activity_decay)),
            ("activity_boost", format!("{:.4}", self.activity_boost)),
            (
                "weight_decay_rate",
                format!("{:.6}", self.weight_decay_rate),
            ),
            (
                "consolidated_decay_rate",
                format!("{:.7}", self.consolidated_decay_rate),
            ),
            (
                "consolidation_threshold",
                format!("{:.3}", self.consolidation_threshold),
            ),
            (
                "deconsolidation_factor",
                format!("{:.3}", self.deconsolidation_factor),
            ),
            (
                "young_protection_age",
                format!("{}", self.young_protection_age),
            ),
            ("min_delay", format!("{}", self.min_delay)),
            ("max_delay", format!("{}", self.max_delay)),
            (
                "new_synapse_weight",
                format!("{:.4}", self.new_synapse_weight),
            ),
            ("initial_activity", format!("{:.3}", self.initial_activity)),
            // ---- STDP ----
            ("a_plus", format!("{:.5}", self.a_plus)),
            ("a_minus", format!("{:.5}", self.a_minus)),
            ("stdp_window", format!("{}", self.stdp_window)),
            // ---- 结构 ----
            ("prune_interval", format!("{}", self.prune_interval)),
            (
                "prune_activity_threshold",
                format!("{:.5}", self.prune_activity_threshold),
            ),
            (
                "weight_protection_thresh",
                format!("{:.4}", self.weight_protection_threshold),
            ),
            (
                "deficit_prune_probability",
                format!("{:.3}", self.deficit_prune_probability),
            ),
            ("growth_interval", format!("{}", self.growth_interval)),
            (
                "growth_fire_recency",
                format!("{}", self.growth_fire_recency),
            ),
            (
                "growth_max_distance",
                format!("{:.2}", self.growth_max_distance),
            ),
            (
                "max_new_syn_per_growth",
                format!("{}", self.max_new_synapses_per_growth),
            ),
            ("feedback_ratio", format!("{:.3}", self.feedback_ratio)),
            (
                "exploration_growth_prob",
                format!("{:.4}", self.exploration_growth_probability),
            ),
            (
                "growth_pressure_per_fire",
                format!("{:.3}", self.growth_pressure_per_fire),
            ),
            (
                "growth_pressure_decay",
                format!("{:.5}", self.growth_pressure_decay),
            ),
            (
                "division_threshold",
                format!("{:.3}", self.division_threshold),
            ),
            (
                "division_min_energy",
                format!("{:.3}", self.division_min_energy),
            ),
            (
                "neurogenesis_place_radius",
                format!("{:.2}", self.neurogenesis_placement_radius),
            ),
            (
                "chemotaxis_strength",
                format!("{:.3}", self.chemotaxis_strength),
            ),
            (
                "electrotaxis_strength",
                format!("{:.3}", self.electrotaxis_strength),
            ),
            (
                "field_absorption_rate",
                format!("{:.3}", self.field_absorption_rate),
            ),
            (
                "neuron_cull_interval",
                format!("{}", self.neuron_cull_interval),
            ),
            ("neuron_young_ticks", format!("{}", self.neuron_young_ticks)),
            (
                "silence_death_threshold",
                format!("{}", self.silence_death_threshold),
            ),
            (
                "death_protection_fires",
                format!("{}", self.death_protection_fires),
            ),
            (
                "isolated_silence_thresh",
                format!("{}", self.isolated_silence_threshold),
            ),
            (
                "neonate_sensitive_period",
                format!("{}", self.neonate_sensitive_period),
            ),
            (
                "neonate_growth_multiplier",
                format!("{:.2}", self.neonate_growth_multiplier),
            ),
            (
                "neurogenesis_signal_amp",
                format!("{:.2}", self.neurogenesis_signal_amplitude),
            ),
            (
                "isolated_neuron_max_age",
                format!("{}", self.isolated_neuron_max_age),
            ),
            (
                "max_neurogenesis_per_tick",
                format!("{}", self.max_neurogenesis_per_tick),
            ),
            ("max_neuron_count", format!("{}", self.max_neuron_count)),
            // ---- 代谢 ----
            (
                "external_power_input",
                format!("{:.3}", self.external_power_input),
            ),
            ("neuron_cost", format!("{:.5}", self.neuron_cost)),
            ("synapse_cost", format!("{:.5}", self.synapse_cost)),
            (
                "wiring_distance_cost",
                format!("{:.5}", self.wiring_distance_cost),
            ),
            ("fire_cost", format!("{:.5}", self.fire_cost)),
            (
                "energy_dissipation_rate",
                format!("{:.5}", self.energy_dissipation_rate),
            ),
            (
                "initial_energy_reserve",
                format!("{:.2}", self.initial_energy_reserve),
            ),
            (
                "surplus_threshold",
                format!("{:.4}", self.surplus_threshold),
            ),
            ("reserve_critical", format!("{:.2}", self.reserve_critical)),
            (
                "surplus_growth_multiplier",
                format!("{:.2}", self.surplus_growth_multiplier),
            ),
            (
                "deficit_growth_multiplier",
                format!("{:.3}", self.deficit_growth_multiplier),
            ),
            ("early_growth_ticks", format!("{}", self.early_growth_ticks)),
            (
                "early_growth_multiplier",
                format!("{:.2}", self.early_growth_multiplier),
            ),
            (
                "energy_pool_alloc_rate",
                format!("{:.4}", self.energy_pool_allocation_rate),
            ),
            (
                "base_energy_priority",
                format!("{:.4}", self.base_energy_priority),
            ),
            (
                "fire_priority_weight",
                format!("{:.3}", self.fire_priority_weight),
            ),
            (
                "synapse_priority_weight",
                format!("{:.3}", self.synapse_priority_weight),
            ),
            (
                "syn_count_priority_weight",
                format!("{:.3}", self.synapse_count_priority_weight),
            ),
            (
                "priority_fire_window",
                format!("{}", self.priority_fire_window),
            ),
            (
                "energy_absorb_efficiency",
                format!("{:.3}", self.energy_absorption_efficiency),
            ),
            // ---- 短时程突触抑制 ----
            (
                "std_depletion_rate",
                format!("{:.3}", self.std_depletion_rate),
            ),
            ("std_recovery_tau", format!("{:.1}", self.std_recovery_tau)),
            // ---- 短时程突触易化 ----
            (
                "stf_base_utilization",
                format!("{:.3}", self.stf_base_utilization),
            ),
            ("stf_recovery_tau", format!("{:.1}", self.stf_recovery_tau)),
            // ---- 稳态内在可塑性 ----
            ("target_fire_rate", format!("{:.4}", self.target_fire_rate)),
            ("homeostatic_tau", format!("{:.1}", self.homeostatic_tau)),
            ("homeostatic_rate", format!("{:.5}", self.homeostatic_rate)),
            (
                "homeostatic_max_offset",
                format!("{:.3}", self.homeostatic_max_offset),
            ),
            // ---- 突触缩放 ----
            ("scaling_target", format!("{:.3}", self.scaling_target)),
            ("scaling_interval", format!("{}", self.scaling_interval)),
            // ---- 场热涨落 ----
            (
                "field_noise_interval",
                format!("{}", self.field_noise_interval),
            ),
            (
                "field_noise_amplitude",
                format!("{:.4}", self.field_noise_amplitude),
            ),
            // ---- 视觉 ----
            (
                "visual_current_scale",
                format!("{:.3}", self.visual_current_scale),
            ),
        ];

        for (name, val) in &rows {
            println!("║ {:<36} ║ {:>29} ║", name, val);
        }
        println!("╚══════════════════════════════════════╩═══════════════════════════════╝");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_constants_valid() {
        let c = PhysicsConstants::default();
        assert!(c.space_radius > 0.0);
        assert!(c.n_transmitter_types > 0);
        assert!(c.excitatory_ratio >= 0.0 && c.excitatory_ratio <= 1.0);
        assert!(c.min_weight <= c.max_weight);
        assert!(c.min_delay <= c.max_delay);
        assert!(c.energy_dissipation_rate > 0.0 && c.energy_dissipation_rate <= 1.0);
        assert!(c.leak_rate >= 0.0 && c.leak_rate <= 1.0);
    }
}
