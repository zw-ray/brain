//! 受体特化（LAWS §3.4）
//!
//! 反复接收某种递质的神经元，对该递质越来越敏感——用进废退的受体版本。

use brain_constants::PhysicsConstants;
use crate::neuron::NeuronId;
use crate::storage::EntityStore;

/// 受体特化——阶段 7（LAWS §3.4）
///
/// 更新每个神经元的受体敏感度向量，然后归一化。
pub fn specialize(
    entities: &mut EntityStore,
    constants: &PhysicsConstants,
) {
    let neuron_ids: Vec<NeuronId> = entities.neuron_ids();

    for nid in neuron_ids {
        let (received, n_types) = {
            let neuron = match entities.get_neuron(nid) {
                Some(n) => n,
                None => continue,
            };
            (neuron.received_transmitter_types.clone(), neuron.sensitivity.len())
        };

        let neuron = match entities.get_neuron_mut(nid) {
            Some(n) => n,
            None => continue,
        };

        for k in 0..n_types {
            if received.get(k).copied().unwrap_or(false) {
                // 接收到了第 k 种递质：敏感度上调
                neuron.sensitivity[k] +=
                    constants.receptor_learning_rate * (1.0 - neuron.sensitivity[k]);
            } else {
                // 没有接收到：敏感度衰减
                neuron.sensitivity[k] -=
                    constants.receptor_decay_rate * neuron.sensitivity[k];
            }
            // 确保非负
            neuron.sensitivity[k] = neuron.sensitivity[k].max(1e-6);
        }

        // 归一化：保持总和为 1（LAWS §7.4 受体守恒）
        let sum: f32 = neuron.sensitivity.iter().sum();
        if sum > 0.0 {
            for s in &mut neuron.sensitivity {
                *s /= sum;
            }
        } else {
            // 所有敏感度衰减到零——重置为均匀分布
            let uniform = 1.0 / n_types as f32;
            for s in &mut neuron.sensitivity {
                *s = uniform;
            }
        }
    }
}
