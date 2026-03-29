//! 神经元——宇宙的基本粒子（LAWS §1.3）

use brain_field::Vec3;

/// 神经元 ID（新类型模式，防止与其他整数混淆）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NeuronId(pub u64);

/// 神经元——宇宙的基本粒子（LAWS §1.3）
///
/// 有身份、有位置、有内部状态、有生死、有偏好。
#[derive(Debug, Clone)]
pub struct Neuron {
    // ---- 固有属性（诞生时确定，不可变）----
    /// 唯一 ID
    pub id: NeuronId,
    /// 三维坐标（不可移动）
    pub position: Vec3,
    /// 递质类型
    pub transmitter_type: usize,
    /// 极性：true = 兴奋性，false = 抑制性
    pub excitatory: bool,
    /// 诞生时刻
    pub birth_tick: u64,

    // ---- 动态状态 ----
    /// 膜电位
    pub membrane_potential: f32,
    /// 发放阈值
    pub threshold: f32,
    /// 能量 [0, 1]
    pub energy: f32,
    /// 受体敏感度向量（长度 = N_TRANSMITTER_TYPES）
    pub sensitivity: Vec<f32>,
    /// 上次发放时刻；`None` 表示从未发放（与 tick 0 区分，LAWS §1.3）
    pub last_fire_tick: Option<u64>,
    /// 累计发放次数
    pub total_fires: u64,
    /// 近期发放记录（用于能量竞争优先级计算，LAWS §2.7.1）
    pub recent_fire_ticks: Vec<u64>,
    /// 能量持续低于危急阈值的 tick 计数（LAWS §2.7.3）
    pub starvation_ticks: u64,
    /// 是否曾作为任意突触的端点（不可逆，LAWS §4.4.4）
    pub had_synaptic_contact: bool,
    /// 累积刺激压力（驱动分裂）
    pub growth_pressure: f32,
    /// 延寿累积量
    pub longevity_extension: u64,
    /// 不应期剩余 tick 数
    pub refractory_remaining: u32,

    // ---- 稳态内在可塑性状态（LAWS §2.8）----
    /// 指数移动平均发放率
    pub avg_fire_rate: f32,
    /// 稳态阈值偏移
    pub homeostatic_offset: f32,

    // ---- 本 tick 的临时输入缓冲 ----
    /// 来自场的输入电流（每 tick 重置）
    pub field_input: f32,
    /// 来自突触的输入电流（每 tick 重置）
    pub synaptic_input: f32,
    /// 本 tick 接收到的各递质类型标记（用于受体特化）
    pub received_transmitter_types: Vec<bool>,
    
    // ---- 新生期高敏态标记 ----
    /// 是否处于新生期高敏态（诞生后 `NEONATE_SENSITIVE_PERIOD` tick 内）
    pub is_neonate: bool,
}

impl Neuron {
    /// 创建新神经元（LAWS §1.3）
    pub fn new(
        id: NeuronId,
        position: Vec3,
        transmitter_type: usize,
        excitatory: bool,
        birth_tick: u64,
        n_transmitter_types: usize,
        resting_potential: f32,
        default_threshold: f32,
    ) -> Self {
        let initial_sensitivity = 1.0 / n_transmitter_types as f32;
        Neuron {
            id,
            position,
            transmitter_type,
            excitatory,
            birth_tick,
            membrane_potential: resting_potential,
            threshold: default_threshold,
            energy: 1.0,
            sensitivity: vec![initial_sensitivity; n_transmitter_types],
            last_fire_tick: None,
            total_fires: 0,
            recent_fire_ticks: Vec::new(),
            starvation_ticks: 0,
            had_synaptic_contact: false,
            growth_pressure: 0.0,
            longevity_extension: 0,
            refractory_remaining: 0,
            avg_fire_rate: 0.0,
            homeostatic_offset: 0.0,
            field_input: 0.0,
            synaptic_input: 0.0,
            received_transmitter_types: vec![false; n_transmitter_types],
            is_neonate: true, // 新诞生的神经元默认处于新生期
        }
    }

    /// 重置本 tick 的临时输入缓冲
    pub fn reset_inputs(&mut self) {
        self.field_input = 0.0;
        self.synaptic_input = 0.0;
        for v in &mut self.received_transmitter_types {
            *v = false;
        }
    }

    /// 极性值：兴奋性 → +1.0，抑制性 → -1.0
    pub fn polarity(&self) -> f32 {
        if self.excitatory { 1.0 } else { -1.0 }
    }

    /// 神经元年龄
    pub fn age(&self, current_tick: u64) -> u64 {
        current_tick.saturating_sub(self.birth_tick)
    }

    /// 有效最大寿命（含延寿）（LAWS §4.4.2）
    pub fn effective_max_age(&self, max_neuron_age: u64) -> u64 {
        max_neuron_age + self.longevity_extension
    }

    /// 遁去的一状态下的有效最大寿命（LAWS §4.4.4）
    pub fn effective_isolated_max_age(&self, isolated_cap: u64) -> u64 {
        isolated_cap + self.longevity_extension
    }
}
