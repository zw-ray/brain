//! STDP 学习——突触时序依赖可塑性（LAWS §3.1）
//!
//! 先发放的 pre 与后发放的 post 之间的突触被增强（LTP），
//! 反之被削弱（LTD）。

use crate::neuron::NeuronId;
use crate::storage::EntityStore;
use crate::synapse::SynapseId;
use brain_constants::PhysicsConstants;
use brain_field::Vec3;
use std::collections::HashSet;

/// 发放事件
#[derive(Debug, Clone)]
pub struct FireEvent {
    pub neuron_id: NeuronId,
    pub tick: u64,
    pub position: Vec3,
    pub transmitter_type: usize,
}

/// STDP 学习——阶段 5（LAWS §3.1）
///
/// 对本 tick 有发放事件的神经元相关的突触执行 STDP 更新。
pub fn stdp(
    fire_events: &[FireEvent],
    entities: &mut EntityStore,
    current_tick: u64,
    constants: &PhysicsConstants,
) {
    if fire_events.is_empty() {
        return;
    }

    // 记录本 tick 发放的神经元，确保每条突触每 tick 最多更新一次。
    let fired_now: HashSet<NeuronId> = fire_events.iter().map(|e| e.neuron_id).collect();
    let syn_ids: Vec<SynapseId> = entities.synapse_ids();

    for sid in syn_ids {
        let (pre_id, post_id, current_weight) = {
            let syn = match entities.get_synapse(sid) {
                Some(s) => s,
                None => continue,
            };
            (syn.pre, syn.post, syn.weight)
        };

        let pre_fired_now = fired_now.contains(&pre_id);
        let post_fired_now = fired_now.contains(&post_id);

        // 两端同 tick 同步发放时 dt = 0，不触发 LTP/LTD。
        if pre_fired_now == post_fired_now {
            continue;
        }

        let dt = if post_fired_now {
            let pre_last = entities.get_neuron(pre_id).and_then(|n| n.last_fire_tick);
            match pre_last {
                Some(t_pre) => current_tick as i64 - t_pre as i64,
                None => continue,
            }
        } else {
            let post_last = entities.get_neuron(post_id).and_then(|n| n.last_fire_tick);
            match post_last {
                Some(t_post) => t_post as i64 - current_tick as i64,
                None => continue,
            }
        };

        if dt == 0 || dt.unsigned_abs() as u32 > constants.stdp_window {
            continue;
        }

        let dw = if dt > 0 {
            // LTP: pre 先 post 后——乘法型，接近上限时增强减弱
            constants.a_plus
                * (constants.max_weight - current_weight)
                * (-(dt.unsigned_abs() as f32) / constants.stdp_window as f32).exp()
        } else {
            // LTD: post 先 pre 后——乘法型，接近下限时削弱减弱
            -constants.a_minus
                * current_weight
                * (-(dt.unsigned_abs() as f32) / constants.stdp_window as f32).exp()
        };

        if let Some(syn) = entities.get_synapse_mut(sid) {
            syn.weight = (syn.weight + dw).clamp(constants.min_weight, constants.max_weight);
            syn.activity = (syn.activity + constants.activity_boost).min(1.0);
        }
    }
}
