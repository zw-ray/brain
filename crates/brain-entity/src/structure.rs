//! 结构可塑性——修剪/生长/分裂/凋亡（LAWS §4）
//!
//! 阶段 8：代谢结算 + 修剪 + 生长 + 分裂 + 凋亡

use crate::neuron::{Neuron, NeuronId};
use crate::storage::EntityStore;
use crate::synapse::{Synapse, SynapseId};
use brain_constants::PhysicsConstants;
use brain_field::{Field, Vec3, Wave};
use rand::Rng;

/// 突触维护——阶段 6（LAWS §3.2, §3.3）
///
/// 活跃度衰减 + 权重衰减 + 巩固判定
pub fn maintain_synapses(entities: &mut EntityStore, constants: &PhysicsConstants) {
    let syn_ids: Vec<SynapseId> = entities.synapse_ids();

    for sid in syn_ids {
        let syn = match entities.get_synapse_mut(sid) {
            Some(s) => s,
            None => continue,
        };

        // 年龄 +1
        syn.age += 1;

        // 活跃度衰减（LAWS §3.2）
        syn.activity *= constants.activity_decay;

        // 权重衰减（LAWS §3.2）
        if syn.consolidated {
            syn.weight *= constants.consolidated_decay_rate;
        } else {
            syn.weight *= constants.weight_decay_rate;
        }

        // 权重 clamp
        syn.weight = syn.weight.clamp(constants.min_weight, constants.max_weight);

        // 巩固判定（LAWS §3.3）
        if !syn.consolidated && syn.weight > constants.consolidation_threshold {
            syn.consolidated = true;
        } else if syn.consolidated
            && syn.weight < constants.consolidation_threshold * constants.deconsolidation_factor
        {
            syn.consolidated = false;
        }
    }
}

/// 突触修剪（LAWS §4.1）
///
/// 不活跃且弱的突触被清除——资源回收是自然法则。
pub fn prune_synapses(
    entities: &mut EntityStore,
    current_tick: u64,
    constants: &PhysicsConstants,
    is_deficit: bool,
    rng: &mut impl Rng,
) {
    if current_tick % constants.prune_interval != 0 {
        return;
    }

    let syn_ids: Vec<SynapseId> = entities.synapse_ids();
    let mut to_remove = Vec::new();

    for sid in syn_ids {
        let syn = match entities.get_synapse(sid) {
            Some(s) => s,
            None => continue,
        };

        // 幼体保护
        if syn.age < constants.young_protection_age {
            continue;
        }

        // 修剪条件（LAWS §4.1）
        let should_prune = syn.activity < constants.prune_activity_threshold
            && syn.weight < constants.weight_protection_threshold;

        // 代谢赤字时额外修剪
        let deficit_prune = is_deficit
            && !syn.consolidated
            && rng.gen::<f32>() < constants.deficit_prune_probability;

        if should_prune || deficit_prune {
            to_remove.push(sid);
        }
    }

    for sid in to_remove {
        entities.remove_synapse(sid);
    }
}

/// 突触生长（LAWS §4.2）
///
/// 近期活跃的神经元之间，在空间邻域内萌出新突触——活动驱动连接。
pub fn grow_synapses(
    entities: &mut EntityStore,
    current_tick: u64,
    constants: &PhysicsConstants,
    growth_multiplier: f32,
    rng: &mut impl Rng,
) {
    if current_tick % constants.growth_interval != 0 {
        return;
    }

    let max_new = (constants.max_new_synapses_per_growth as f32 * growth_multiplier) as u32;
    if max_new == 0 {
        return;
    }

    // 收集近期活跃的神经元（包括新生期高敏态神经元）
    let active_neurons: Vec<(NeuronId, Vec3, bool)> = entities
        .neuron_ids()
        .into_iter()
        .filter_map(|nid| {
            let n = entities.get_neuron(nid)?;

            // 检查是否处于新生期高敏态（LAWS §4.3.1）
            let age = current_tick.saturating_sub(n.birth_tick);
            let is_neonate = age < constants.neonate_sensitive_period;

            // 检查近期是否发放过
            let recent_fire = match n.last_fire_tick {
                Some(last) => current_tick.saturating_sub(last) <= constants.growth_fire_recency,
                None => false,
            };

            // 新生期神经元被视为"等效活跃"
            if is_neonate || recent_fire {
                Some((nid, n.position, is_neonate))
            } else {
                None
            }
        })
        .collect();

    let mut new_count = 0u32;

    for &(pre_id, pre_pos, pre_is_neonate) in &active_neurons {
        if new_count >= max_new {
            break;
        }

        // 查找空间邻域内的活跃神经元
        let neighbors = entities.neurons_in_radius(&pre_pos, constants.growth_max_distance);

        for post_id in neighbors {
            if new_count >= max_new {
                break;
            }
            if post_id == pre_id {
                continue;
            }

            // 检查 post 是否也是活跃的（包括新生期高敏态）
            let (post_active, post_pos) = {
                let post = match entities.get_neuron(post_id) {
                    Some(n) => n,
                    None => continue,
                };

                // 检查是否处于新生期高敏态
                let age = current_tick.saturating_sub(post.birth_tick);
                let is_neonate = age < constants.neonate_sensitive_period;

                // 检查近期是否发放过
                let recent_fire = match post.last_fire_tick {
                    Some(last) => {
                        current_tick.saturating_sub(last) <= constants.growth_fire_recency
                    }
                    None => false,
                };

                // 新生期神经元被视为"等效活跃"
                let active = is_neonate || recent_fire;
                (active, post.position)
            };

            // 轴突探索性生长（LAWS §4.2）：
            // 双方都活跃时正常建立连接；
            // post 不活跃时，以较低概率建立试探性连接（轴突探索）。
            if !post_active {
                let exploration_prob = if pre_is_neonate {
                    // LAWS §4.3.1：当新生神经元作为 pre 发起探索性生长时，概率提升。
                    constants.exploration_growth_probability * constants.neonate_growth_multiplier
                } else {
                    constants.exploration_growth_probability
                }
                .min(1.0);

                if rng.gen::<f32>() >= exploration_prob {
                    continue;
                }
            }

            // 不允许重复连接
            if entities.has_connection(pre_id, post_id) {
                continue;
            }

            // 获取 pre 的递质类型
            let transmitter_type = match entities.get_neuron(pre_id) {
                Some(n) => n.transmitter_type,
                None => continue,
            };

            // 计算延迟
            let distance = pre_pos.distance(&post_pos);
            let delay = Synapse::compute_delay(
                distance,
                constants.space_radius,
                constants.min_delay,
                constants.max_delay,
            );

            // 决定前馈/反馈
            let feedforward = rng.gen::<f32>() >= constants.feedback_ratio;

            let syn_id = entities.alloc_synapse_id();
            let synapse = Synapse::new(
                syn_id,
                pre_id,
                post_id,
                constants.new_synapse_weight,
                delay,
                transmitter_type,
                feedforward,
                constants.initial_activity,
            );
            entities.add_synapse(synapse);
            new_count += 1;
        }
    }
}

/// 神经元分裂（神经发生）（LAWS §4.3）
///
/// 持续高刺激的神经元积累分裂压力，压力超过阈值时分裂出新细胞。
pub fn neurogenesis(
    entities: &mut EntityStore,
    field: &mut Field,
    current_tick: u64,
    constants: &PhysicsConstants,
    growth_multiplier: f32,
    rng: &mut impl Rng,
) {
    // 生长支持对分裂阈值采用次线性调制，避免早期在高倍率下出现分裂过冲。
    let growth_factor = growth_multiplier.max(0.01).sqrt();
    let effective_threshold = constants.division_threshold / growth_factor;

    let neuron_ids: Vec<NeuronId> = entities.neuron_ids();

    // LAWS §7.1: 网络规模由能量收支自然约束，不设硬编码数量上限。
    // 能量饥饿凋亡（§2.7.3）+ 分裂能量门槛（§4.3）共同形成负反馈。

    let mut new_neurons: Vec<(Neuron, NeuronId)> = Vec::new(); // (子神经元, 母体ID)

    for nid in neuron_ids {
        let (should_divide, mother_pos, mother_transmitter, _mother_excitatory, mother_energy) = {
            let neuron = match entities.get_neuron(nid) {
                Some(n) => n,
                None => continue,
            };
            (
                neuron.growth_pressure > effective_threshold
                    && neuron.energy >= constants.division_min_energy,
                neuron.position,
                neuron.transmitter_type,
                neuron.excitatory,
                neuron.energy,
            )
        };

        if !should_divide {
            continue;
        }

        // 重置母体压力，母体能量减半（分裂是高能耗过程）
        if let Some(neuron) = entities.get_neuron_mut(nid) {
            neuron.growth_pressure = 0.0;
            neuron.energy *= 0.5;
        }

        // 化学趋化 + 电趋化放置（LAWS §4.3）
        let random_dir = Vec3::new(
            rng.gen_range(-1.0..1.0),
            rng.gen_range(-1.0..1.0),
            rng.gen_range(-1.0..1.0),
        )
        .normalized();

        let direction = {
            let alpha_chem = constants.chemotaxis_strength;
            let alpha_elec = constants.electrotaxis_strength;

            // 化学趋化——向低浓度迁移（梯度反方向）
            let chem_component = if alpha_chem > 1e-6 {
                let grad = field.chemical_gradient_at(&mother_pos, mother_transmitter);
                let neg_grad = grad * -1.0;
                let neg_grad_len = neg_grad.length();
                if neg_grad_len > 1e-6 {
                    neg_grad * (1.0 / neg_grad_len) * alpha_chem
                } else {
                    Vec3::zero()
                }
            } else {
                Vec3::zero()
            };

            // 电趋化（galvanotaxis）——向电场梯度正方向迁移（LAWS §4.3）
            let elec_component = if alpha_elec > 1e-6 {
                let elec_grad = field.electrical_gradient_at(&mother_pos);
                let elec_grad_len = elec_grad.length();
                if elec_grad_len > 1e-6 {
                    elec_grad * (1.0 / elec_grad_len) * alpha_elec
                } else {
                    Vec3::zero()
                }
            } else {
                Vec3::zero()
            };

            let random_weight = (1.0 - alpha_chem - alpha_elec).max(0.0);
            (random_dir * random_weight + chem_component + elec_component).normalized()
        };

        let offset = direction * (rng.gen::<f32>() * constants.neurogenesis_placement_radius);
        let child_pos = (mother_pos + offset).clamp_to_sphere(constants.space_radius);

        // 新神经元继承母体的递质类型（LAWS §4.3）
        // 极性随机分配
        let child_excitatory = rng.gen::<f32>() < constants.excitatory_ratio;

        let child_id = entities.alloc_neuron_id();
        let mut child = Neuron::new(
            child_id,
            child_pos,
            mother_transmitter,
            child_excitatory,
            current_tick,
            constants.n_transmitter_types,
            constants.resting_potential,
            constants.default_threshold,
        );
        // 子体继承母体减半后的能量（而非凭空获得满能量）
        child.energy = mother_energy * 0.5;

        new_neurons.push((child, nid));

        // 每 tick 限制新生数量，防止冷启动暴涨
        if new_neurons.len() >= constants.max_neurogenesis_per_tick {
            break;
        }
    }

    // 添加新神经元，并建立母体→子体初始突触（LAWS §4.3）
    for (child, mother_id) in new_neurons {
        let child_id = child.id;
        let child_pos = child.position;
        entities.add_neuron(child);

        // 母体→子体自动建立一条初始突触
        let mother_pos = entities
            .get_neuron(mother_id)
            .map(|n| n.position)
            .unwrap_or(Vec3::zero());
        let mother_transmitter = entities
            .get_neuron(mother_id)
            .map(|n| n.transmitter_type)
            .unwrap_or(0);

        let distance = mother_pos.distance(&child_pos);
        let delay = Synapse::compute_delay(
            distance,
            constants.space_radius,
            constants.min_delay,
            constants.max_delay,
        );

        let syn_id = entities.alloc_synapse_id();
        let synapse = Synapse::new(
            syn_id,
            mother_id,
            child_id,
            constants.new_synapse_weight,
            delay,
            mother_transmitter,
            true, // 前馈
            constants.initial_activity,
        );
        entities.add_synapse(synapse);
    }
}

/// 神经元凋亡（LAWS §4.4）
///
/// 沉默致死 + 自然衰老 + 能量饥饿凋亡。
pub fn apoptosis(
    entities: &mut EntityStore,
    field: &mut Field,
    current_tick: u64,
    constants: &PhysicsConstants,
    is_deficit: bool,
) {
    if current_tick % constants.neuron_cull_interval != 0 {
        return;
    }

    let neuron_ids: Vec<NeuronId> = entities.neuron_ids();
    let mut to_remove = Vec::new();

    for nid in neuron_ids {
        let (should_die, position, transmitter_type) = {
            let neuron = match entities.get_neuron(nid) {
                Some(n) => n,
                None => continue,
            };

            let age = neuron.age(current_tick);

            // 幼体保护
            if age < constants.neuron_young_ticks {
                continue;
            }

            // 自然衰老（LAWS §4.4.2）
            let max_age = neuron.effective_max_age(constants.max_neuron_age);

            if age > max_age {
                (true, neuron.position, neuron.transmitter_type)
            } else {
                // 能量饥饿凋亡（LAWS §4.4.3）
                let starved = neuron.starvation_ticks >= constants.energy_starvation_ticks;

                if starved {
                    (true, neuron.position, neuron.transmitter_type)
                } else {
                    // 沉默致死（LAWS §4.4.1）
                    let isolated = entities.pre_synapses(nid).is_empty()
                        && entities.post_synapses(nid).is_empty();
                    let base_threshold = if isolated {
                        constants.isolated_silence_threshold
                    } else {
                        constants.silence_death_threshold
                    };
                    let silence_threshold = if is_deficit {
                        (base_threshold / 2).max(1)
                    } else {
                        base_threshold
                    };
                    let silence_duration = match neuron.last_fire_tick {
                        Some(t) => current_tick.saturating_sub(t),
                        None => current_tick.saturating_sub(neuron.birth_tick),
                    };
                    let is_silent = neuron.total_fires < constants.death_protection_fires
                        && silence_duration > silence_threshold;

                    (is_silent, neuron.position, neuron.transmitter_type)
                }
            }
        };

        if should_die {
            to_remove.push((nid, position, transmitter_type));
        }
    }

    // 执行凋亡（LAWS §4.4.4）
    for (nid, position, transmitter_type) in to_remove {
        entities.remove_neuron(nid);

        // 死亡信号：在其位置释放一次化学场脉冲
        let death_wave = Wave::chemical(
            position,
            current_tick,
            0.5, // 死亡信号振幅
            1.0,
            constants.wave_speed_chemical,
            transmitter_type,
        );
        field.inject_wave(death_wave);
    }
}
