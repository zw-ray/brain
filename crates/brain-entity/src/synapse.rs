//! 突触——神经元之间的有向力（LAWS §1.4）

use crate::neuron::NeuronId;

/// 突触 ID
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SynapseId(pub u64);

/// 突触——神经元之间的有向力（LAWS §1.4）
///
/// 携带权重、延迟、递质类型，有生有死。
/// 突触是波的"导管"，增强定向传播。
#[derive(Debug, Clone)]
pub struct Synapse {
    /// 突触 ID
    pub id: SynapseId,
    /// 前突触神经元 ID
    pub pre: NeuronId,
    /// 后突触神经元 ID
    pub post: NeuronId,
    /// 权重 [MIN_WEIGHT, MAX_WEIGHT]
    pub weight: f32,
    /// 传导延迟（tick）
    pub delay: u32,
    /// 递质类型（继承自 pre）
    pub transmitter_type: usize,
    /// 类型：true = 前馈，false = 反馈
    pub feedforward: bool,
    /// 活跃度 [0, 1]
    pub activity: f32,
    /// 是否已巩固
    pub consolidated: bool,
    /// 年龄（tick）
    pub age: u64,
    /// 可用资源（短时程突触抑制，LAWS §2.5.1）[0, 1]
    pub available: f32,
    /// 释放概率（短时程突触易化，LAWS §2.5.2）[0, 1]
    pub utilization: f32,
}

impl Synapse {
    /// 创建新突触
    pub fn new(
        id: SynapseId,
        pre: NeuronId,
        post: NeuronId,
        weight: f32,
        delay: u32,
        transmitter_type: usize,
        feedforward: bool,
        initial_activity: f32,
    ) -> Self {
        Synapse {
            id,
            pre,
            post,
            weight,
            delay,
            transmitter_type,
            feedforward,
            activity: initial_activity,
            consolidated: false,
            age: 0,
            available: 1.0,
            utilization: 0.0,
        }
    }

    /// 计算突触延迟（LAWS §1.4）
    /// delay = ⌊dist / SPACE_RADIUS × (MAX_DELAY - MIN_DELAY)⌋ + MIN_DELAY
    pub fn compute_delay(distance: f32, space_radius: f32, min_delay: u32, max_delay: u32) -> u32 {
        let ratio = (distance / space_radius).min(1.0);
        let delay = (ratio * (max_delay - min_delay) as f32).floor() as u32 + min_delay;
        delay.clamp(min_delay, max_delay)
    }
}
