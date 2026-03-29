//! 新生期高敏态机制（LAWS §4.3.1）
//!
//! 刚诞生的神经元处于高敏态，更容易与邻域建立连接——这是发育期的生理特征。
//!
//! 新生神经元的突触生长遵循与普通生长相同的规则（LAWS §4.2），
//! 但在诞生后 `NEONATE_SENSITIVE_PERIOD` tick 内具有以下特征：
//!
//! - **被视为等效活跃**：在突触生长的活跃性判定中，新生神经元被视为"近期发放过"，
//!   从而更容易成为突触连接的目标。
//! - **生长概率加成**：当新神经元作为 pre 端发起生长时，
//!   探索性生长概率提升为 `EXPLORATION_GROWTH_PROBABILITY × NEONATE_GROWTH_MULTIPLIER`。
//!
//! 物理含义：新生神经元的轴突和树突处于快速延展期，细胞骨架活跃，
//! 更容易与周围神经元建立接触。这是发育生物学中可观察的现象——年轻神经元具有更高的可塑性。

use brain_constants::PhysicsConstants;
use crate::neuron::Neuron;
use crate::storage::EntityStore;
use rand::Rng;

/// 更新新生神经元的高敏态状态
pub fn update_neonate_status(neurons: &mut EntityStore, constants: &PhysicsConstants, current_tick: u64) {
    for nid in neurons.neuron_ids() {
        if let Some(neuron) = neurons.get_neuron_mut(nid) {
            let age = current_tick.saturating_sub(neuron.birth_tick);
            neuron.is_neonate = age < constants.neonate_sensitive_period;
        }
    }
}

/// 检查神经元是否处于新生期高敏态
pub fn is_neonate(neuron: &Neuron, constants: &PhysicsConstants, current_tick: u64) -> bool {
    let age = current_tick.saturating_sub(neuron.birth_tick);
    age < constants.neonate_sensitive_period
}

/// 在突触生长中考虑新生期高敏态
///
/// 返回 `true` 表示可以建立连接（考虑了新生期的高生长概率）
pub fn can_grow_synapse_to_neonate(
    _pre_neuron: &Neuron,
    post_neuron: &Neuron,
    constants: &PhysicsConstants,
    current_tick: u64,
    rng: &mut impl Rng,
) -> bool {
    // 检查 post 神经元是否处于新生期
    if is_neonate(post_neuron, constants, current_tick) {
        // 新生神经元被视为"等效活跃"，更容易成为连接目标
        // 探索性生长概率提升
        let exploration_prob = constants.exploration_growth_probability
            * constants.neonate_growth_multiplier;
        
        return rng.gen_bool(exploration_prob as f64);
    }
    
    false
}

/// 在突触生长活跃性判定中考虑新生期高敏态
///
/// 如果神经元处于新生期，则被视为"近期发放过"，从而更容易成为突触连接的目标
pub fn is_effectively_active_for_growth(
    neuron: &Neuron,
    constants: &PhysicsConstants,
    current_tick: u64,
    growth_fire_recency: u64,
) -> bool {
    // 如果神经元处于新生期，被视为等效活跃
    if is_neonate(neuron, constants, current_tick) {
        return true;
    }
    
    // 否则检查实际发放记录
    match neuron.last_fire_tick {
        Some(last_fire) => current_tick.saturating_sub(last_fire) <= growth_fire_recency,
        None => false,
    }
}

/// 获取新生期状态描述
pub fn neonate_status_description(neuron: &Neuron, constants: &PhysicsConstants, current_tick: u64) -> String {
    let age = current_tick.saturating_sub(neuron.birth_tick);
    if age < constants.neonate_sensitive_period {
        let remaining = constants.neonate_sensitive_period - age;
        format!("新生期高敏态 (剩余 {} tick)", remaining)
    } else {
        "普通期".to_string()
    }
}