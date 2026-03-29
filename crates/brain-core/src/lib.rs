//! # brain-core
//!
//! 核心物理引擎——组装各子系统，实现 tick 循环（LAWS §2.1）
//!
//! 纯计算 crate，零 IO。

use brain_constants::PhysicsConstants;
use brain_entity::{
    plasticity::{self, FireEvent},
    receptor, structure, DeliveryQueue, EntityStore, Neuron, NeuronId, PendingSignal, SynapseId,
};
use brain_field::{Field, Vec3, Wave};
use brain_metabolism::{MetabolicState, Metabolism};
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// 宇宙——包含所有物理实体和规则
pub struct Universe {
    /// 物理常数
    pub constants: PhysicsConstants,
    /// 场系统
    pub field: Field,
    /// 实体存储（神经元 + 突触）
    pub entities: EntityStore,
    /// 延迟投递队列
    pub delivery_queue: DeliveryQueue,
    /// 代谢系统
    pub metabolism: Metabolism,
    /// 确定性随机数生成器（LAWS §9.3）
    pub rng: ChaCha8Rng,
    /// 当前 tick
    pub current_tick: u64,
    /// 自上次重置以来的累积发放计数
    pub fire_count_accumulator: usize,
    /// 最近一次 tick 的发放事件（供评估链读取）
    pub last_fire_events: Vec<FireEvent>,
}

impl Universe {
    /// 从初始条件创建宇宙（LAWS §8）
    ///
    /// 冷启动：1 个神经元（受精卵），零突触，混沌的场。
    pub fn new(constants: PhysicsConstants, seed: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);

        // 创建场（含初始噪声）
        let field = Field::new(&constants, &mut rng);

        // 创建实体存储
        let spatial_cell_size = constants.growth_max_distance;
        let mut entities = EntityStore::new(spatial_cell_size);

        // 创建第一个神经元——受精卵（LAWS §8）
        let first_id = entities.alloc_neuron_id();
        // 在球体内均匀随机采样初始位置（拒绝采样）
        let position = loop {
            let candidate = Vec3::new(
                rng.gen_range(-constants.space_radius..constants.space_radius),
                rng.gen_range(-constants.space_radius..constants.space_radius),
                rng.gen_range(-constants.space_radius..constants.space_radius),
            );
            if candidate.length() <= constants.space_radius {
                break candidate;
            }
        };

        let transmitter_type = rng.gen_range(0..constants.n_transmitter_types);
        let excitatory = rng.gen::<f32>() < constants.excitatory_ratio;

        let first_neuron = Neuron::new(
            first_id,
            position,
            transmitter_type,
            excitatory,
            0, // birth_tick
            constants.n_transmitter_types,
            constants.resting_potential,
            constants.default_threshold,
        );
        entities.add_neuron(first_neuron);

        // 创建延迟投递队列
        let delivery_queue = DeliveryQueue::new(constants.max_delay);

        // 创建代谢系统
        let metabolism = Metabolism::new(&constants);

        Universe {
            constants,
            field,
            entities,
            delivery_queue,
            metabolism,
            rng,
            current_tick: 0,
            fire_count_accumulator: 0,
            last_fire_events: Vec::new(),
        }
    }

    /// 执行一个 tick（LAWS §2.1）
    ///
    /// 执行顺序不可变：
    /// 1. 场演化
    /// 2. 场→神经元耦合
    /// 3. 场吸收
    /// 4. 突触传导
    /// 5. 能量分配
    /// 6. 神经元整合与发放
    /// 7. STDP 学习
    /// 8. 突触维护
    /// 9. 受体特化
    /// 10. 突触缩放
    /// 11. 结构可塑性
    pub fn tick(&mut self) {
        // 注意：不重置 fire_count_accumulator，由外部观测器决定何时重置

        // 重置所有神经元的临时输入缓冲
        let neuron_ids: Vec<NeuronId> = self.entities.neuron_ids();
        for nid in &neuron_ids {
            if let Some(n) = self.entities.get_neuron_mut(*nid) {
                n.reset_inputs();
            }
        }

        // 短时程突触动力学：囊泡恢复 + 易化衰减（LAWS §2.5.1, §2.5.2）
        let std_tau = self.constants.std_recovery_tau;
        let stf_tau = self.constants.stf_recovery_tau;
        let stf_u = self.constants.stf_base_utilization;
        if std_tau > 0.0 || stf_tau > 0.0 {
            for syn in self.entities.synapses_mut() {
                // STD: dx/dt = (1-x)/τ_d
                if std_tau > 0.0 {
                    syn.available += (1.0 - syn.available) / std_tau;
                }
                // STF: du/dt = -u/τ_f（衰减回基线 U）
                if stf_tau > 0.0 {
                    syn.utilization += (stf_u - syn.utilization) / stf_tau;
                }
            }
        }

        // ═══ 阶段 1：场演化 ═══
        self.field
            .evolve(self.current_tick, &self.constants, &mut self.rng);

        // ═══ 阶段 2：场→神经元耦合（LAWS §2.3）═══
        self.field_to_neurons();

        // ═══ 阶段 3：场吸收（LAWS §2.3.1）═══
        self.absorb_field_energy();

        // ═══ 阶段 4：突触传导（LAWS §2.5）═══
        self.deliver_synaptic_signals();

        // ═══ 阶段 5：能量分配（LAWS §2.7.1, §5.4）═══
        self.allocate_energy();

        // ═══ 阶段 6：神经元整合与发放（LAWS §2.4）═══
        let fire_events = self.integrate_and_fire();
        self.last_fire_events = fire_events.clone();

        // ═══ 阶段 7：STDP 学习（LAWS §3.1）═══
        plasticity::stdp(
            &fire_events,
            &mut self.entities,
            self.current_tick,
            &self.constants,
        );

        // ═══ 阶段 8：突触维护（LAWS §3.2, §3.3）═══
        structure::maintain_synapses(&mut self.entities, &self.constants);

        // ═══ 阶段 9：受体特化（LAWS §3.4）═══
        receptor::specialize(&mut self.entities, &self.constants);

        // ═══ 阶段 10：突触缩放（LAWS §3.5）═══
        self.synaptic_scaling();

        // ═══ 阶段 11：结构可塑性（LAWS §4）═══
        self.structural_plasticity();

        self.current_tick += 1;
    }

    /// 阶段 2：场→神经元耦合（LAWS §2.3）
    ///
    /// 从阶段 1 演化后的场网格读取局部场值，再耦合到膜电位输入。
    ///
    /// I_field(neuron) = E(pos) × ELECTRICAL_COUPLING
    ///                 + Σ_k [ C_k(pos) × sensitivity[k] × CHEMICAL_COUPLING ]
    ///
    /// 为确保 LAWS §9.3 的确定性可复现，采用固定顺序逐神经元计算。
    fn field_to_neurons(&mut self) {
        let neuron_ids: Vec<NeuronId> = self.entities.neuron_ids();
        let k = self.constants.n_transmitter_types;

        let mut valid_ids: Vec<NeuronId> = Vec::with_capacity(neuron_ids.len());
        let mut positions: Vec<Vec3> = Vec::with_capacity(neuron_ids.len());
        let mut sens_flat: Vec<f32> = Vec::with_capacity(neuron_ids.len().saturating_mul(k));
        for &nid in &neuron_ids {
            let Some(neuron) = self.entities.get_neuron(nid) else {
                continue;
            };
            valid_ids.push(nid);
            positions.push(neuron.position);
            for j in 0..k {
                sens_flat.push(*neuron.sensitivity.get(j).unwrap_or(&0.0));
            }
        }

        let n = valid_ids.len();
        if n == 0 {
            return;
        }
        if sens_flat.len() != n * k {
            tracing::warn!("field_to_neurons: sensitivity flat buffer size mismatch");
            return;
        }

        let elec_coupling = self.constants.electrical_coupling;
        let chem_coupling = self.constants.chemical_coupling;
        let field = &self.field;

        let mut field_inputs: Vec<f32> = Vec::with_capacity(n);
        // 受体特化辅助：记录每个神经元位置化学场值最大的递质类型
        let mut dominant_type: Vec<Option<usize>> = Vec::with_capacity(n);
        for i in 0..n {
            let pos = positions[i];
            let base = i * k;
            let sensitivity = &sens_flat[base..base + k];
            let mut acc = field.electrical_at(&pos) * elec_coupling;
            let mut max_c: f32 = 0.0;
            let mut max_kt: Option<usize> = None;
            for kt in 0..k {
                let c = field.chemical_at(&pos, kt);
                let sens = sensitivity.get(kt).copied().unwrap_or(0.0);
                acc += c * sens * chem_coupling;
                if c > max_c {
                    max_c = c;
                    max_kt = Some(kt);
                }
            }
            field_inputs.push(acc);
            // 仅当化学场值有意义时（>0.01）才标记
            dominant_type.push(if max_c > 0.01 { max_kt } else { None });
        }

        for (i, &nid) in valid_ids.iter().enumerate() {
            if let Some(neuron) = self.entities.get_neuron_mut(nid) {
                neuron.field_input = field_inputs[i];
                // 场耦合也驱动受体特化（LAWS §3.4）：标记局部最强递质类型
                if let Some(kt) = dominant_type[i] {
                    if kt < neuron.received_transmitter_types.len() {
                        neuron.received_transmitter_types[kt] = true;
                    }
                }
            }
        }
    }

    /// 阶段 3：场吸收（LAWS §2.3.1 Beer-Lambert 离散化）
    ///
    /// 每个神经元所在格点的电场和化学场各乘以 (1 - FIELD_ABSORPTION_RATE)。
    /// 物质吸收场能量 → 靠近刺激源的神经元先吸收，远端神经元接收到的场值更弱。
    fn absorb_field_energy(&mut self) {
        let rate = self.constants.field_absorption_rate;
        if rate <= 0.0 {
            return;
        }
        let neuron_ids: Vec<NeuronId> = self.entities.neuron_ids();
        let k = self.constants.n_transmitter_types;
        for &nid in &neuron_ids {
            let Some(neuron) = self.entities.get_neuron(nid) else {
                continue;
            };
            let pos = neuron.position;
            self.field.electrical.dampen_at(&pos, rate);
            for kt in 0..k {
                self.field.chemical[kt].dampen_at(&pos, rate);
            }
        }
    }

    /// 阶段 4：突触传导（LAWS §2.5）
    fn deliver_synaptic_signals(&mut self) {
        let signals = self.delivery_queue.drain_current(self.current_tick);
        for signal in signals {
            if let Some(neuron) = self.entities.get_neuron_mut(signal.target) {
                neuron.synaptic_input += signal.current;
                // 标记接收到的递质类型（用于受体特化）
                if signal.transmitter_type < neuron.received_transmitter_types.len() {
                    neuron.received_transmitter_types[signal.transmitter_type] = true;
                }
            }
        }
    }

    /// 阶段 5：能量分配（LAWS §2.7.1, §5.4）
    ///
    /// 从全局能量池中按优先级竞争分配能量到每个神经元。
    /// 优先级 = 基础优先级 + 发放贡献 + 突触活跃度贡献
    fn allocate_energy(&mut self) {
        let neuron_ids: Vec<NeuronId> = self.entities.neuron_ids();
        let n = neuron_ids.len();
        if n == 0 {
            return;
        }

        // 收集每个神经元的优先级和当前能量
        let mut priorities = Vec::with_capacity(n);
        let mut current_energies = Vec::with_capacity(n);

        for &nid in &neuron_ids {
            let neuron = match self.entities.get_neuron(nid) {
                Some(n) => n,
                None => {
                    priorities.push(0.0f32);
                    current_energies.push(1.0f32);
                    continue;
                }
            };

            // 近期发放贡献（LAWS §2.7.1）
            let recent_fires = neuron.recent_fire_ticks.len() as f32;
            let fire_window = self.constants.priority_fire_window.max(1) as f32;
            let recent_fire_bonus =
                (recent_fires / fire_window).min(1.0) * self.constants.fire_priority_weight;

            // 突触活跃度贡献（LAWS §2.7.1）
            let pre_syns = self.entities.pre_synapses(nid);
            let post_syns = self.entities.post_synapses(nid);
            let total_syns = pre_syns.len() + post_syns.len();
            let avg_activity = if total_syns > 0 {
                let sum: f32 = pre_syns
                    .iter()
                    .chain(post_syns.iter())
                    .filter_map(|sid| self.entities.get_synapse(*sid))
                    .map(|s| s.activity)
                    .sum();
                sum / total_syns as f32
            } else {
                0.0
            };
            let synapse_activity_bonus = avg_activity * self.constants.synapse_priority_weight;

            // 突触连接数量贡献（LAWS §2.7.1）——连接越多，营养通道越多
            // 使用 log(1 + count) 做饱和映射，避免连接数极多时优先级爆炸
            let synapse_count_bonus =
                (1.0 + total_syns as f32).ln() * self.constants.synapse_count_priority_weight;

            let priority = self.constants.base_energy_priority
                + recent_fire_bonus
                + synapse_activity_bonus
                + synapse_count_bonus;

            priorities.push(priority);
            current_energies.push(neuron.energy);
        }

        // 调用代谢系统进行分配
        let allocations =
            self.metabolism
                .allocate_energy(&priorities, &current_energies, &self.constants);

        // 将分配的能量写回神经元
        for (i, &nid) in neuron_ids.iter().enumerate() {
            if allocations[i] > 0.0 {
                if let Some(neuron) = self.entities.get_neuron_mut(nid) {
                    neuron.energy = (neuron.energy + allocations[i]).min(1.0);
                }
            }
        }
    }

    /// 阶段 6：神经元整合与发放（LAWS §2.4）
    ///
    /// V(t+1) = V_rest + (V(t) - V_rest) × LEAK_RATE + I_field(t) + I_syn(t)
    fn integrate_and_fire(&mut self) -> Vec<FireEvent> {
        let mut fire_events = Vec::new();
        let neuron_ids: Vec<NeuronId> = self.entities.neuron_ids();

        for nid in neuron_ids {
            let fire_info = {
                let neuron = match self.entities.get_neuron_mut(nid) {
                    Some(n) => n,
                    None => continue,
                };

                // 基础代谢消耗（LAWS §2.7.4）——活着就要耗能
                neuron.energy = (neuron.energy - self.constants.neuron_basal_energy_cost).max(0.0);

                // 饥饿计数更新（LAWS §2.7.3）
                if neuron.energy < self.constants.energy_critical_threshold {
                    neuron.starvation_ticks += 1;
                } else {
                    neuron.starvation_ticks = 0;
                }

                // 清理过期的近期发放记录（LAWS §2.7.1）
                let fire_window = self.constants.priority_fire_window;
                neuron
                    .recent_fire_ticks
                    .retain(|&t| self.current_tick.saturating_sub(t) <= fire_window);

                // 能量效率衰减（LAWS §2.7.2）
                let efficiency = if neuron.energy < self.constants.energy_efficiency_threshold {
                    neuron.energy / self.constants.energy_efficiency_threshold
                } else {
                    1.0
                };

                // 阈值自适应回落（LAWS §2.6）
                let base_threshold = self.constants.default_threshold + neuron.homeostatic_offset;
                neuron.threshold = base_threshold
                    + (neuron.threshold - base_threshold) * self.constants.threshold_decay;

                // 分裂压力衰减（LAWS §4.3）
                neuron.growth_pressure *= self.constants.growth_pressure_decay;

                // 不应期检查
                if neuron.refractory_remaining > 0 {
                    neuron.refractory_remaining -= 1;
                    // 稳态内在可塑性更新（LAWS §2.8）——未发放
                    {
                        let tau = self.constants.homeostatic_tau;
                        if tau > 0.0 {
                            neuron.avg_fire_rate += (0.0 - neuron.avg_fire_rate) / tau;
                            neuron.homeostatic_offset += self.constants.homeostatic_rate
                                * (neuron.avg_fire_rate - self.constants.target_fire_rate);
                            neuron.homeostatic_offset = neuron
                                .homeostatic_offset
                                .clamp(0.0, self.constants.homeostatic_max_offset);
                        }
                    }
                    continue;
                }

                // 膜电位整合（LAWS §2.4）——能量低时场输入和突触传导效率降低
                let v_rest = self.constants.resting_potential;
                neuron.membrane_potential = v_rest
                    + (neuron.membrane_potential - v_rest) * self.constants.leak_rate
                    + neuron.field_input * efficiency
                    + neuron.synaptic_input * efficiency;

                // 膜电位下限（反转电位）——防止无限极化
                // 生物学中膜电位有物理下限（约 -70mV），这里归一化为 -2.0
                let v_min = -2.0;
                if neuron.membrane_potential < v_min {
                    neuron.membrane_potential = v_min;
                }

                // 发放条件（LAWS §2.4）
                if neuron.membrane_potential >= neuron.threshold
                    && neuron.energy >= self.constants.min_fire_energy
                {
                    // 发放！
                    let position = neuron.position;
                    let polarity = neuron.polarity();
                    let transmitter_type = neuron.transmitter_type;
                    let excitatory = neuron.excitatory;

                    // 发放后重置
                    neuron.membrane_potential = self.constants.resting_potential;
                    neuron.refractory_remaining = self.constants.refractory_period;
                    neuron.threshold += self.constants.threshold_increase;
                    neuron.energy -= self.constants.fire_energy_cost;
                    neuron.last_fire_tick = Some(self.current_tick);
                    neuron.total_fires += 1;
                    neuron.recent_fire_ticks.push(self.current_tick);
                    neuron.growth_pressure += self.constants.growth_pressure_per_fire;

                    // 稳态内在可塑性更新（LAWS §2.8）——已发放，fired=1.0
                    {
                        let tau = self.constants.homeostatic_tau;
                        if tau > 0.0 {
                            neuron.avg_fire_rate += (1.0 - neuron.avg_fire_rate) / tau;
                            neuron.homeostatic_offset += self.constants.homeostatic_rate
                                * (neuron.avg_fire_rate - self.constants.target_fire_rate);
                            neuron.homeostatic_offset = neuron
                                .homeostatic_offset
                                .clamp(0.0, self.constants.homeostatic_max_offset);
                        }
                    }

                    // 延寿（LAWS §4.4.2）
                    if neuron.longevity_extension < self.constants.max_longevity_extension {
                        neuron.longevity_extension += self.constants.fire_longevity_bonus;
                        neuron.longevity_extension = neuron
                            .longevity_extension
                            .min(self.constants.max_longevity_extension);
                    }

                    Some((nid, position, polarity, transmitter_type, excitatory))
                } else {
                    // 稳态内在可塑性更新（LAWS §2.8）——未发放
                    {
                        let tau = self.constants.homeostatic_tau;
                        if tau > 0.0 {
                            neuron.avg_fire_rate += (0.0 - neuron.avg_fire_rate) / tau;
                            neuron.homeostatic_offset += self.constants.homeostatic_rate
                                * (neuron.avg_fire_rate - self.constants.target_fire_rate);
                            neuron.homeostatic_offset = neuron
                                .homeostatic_offset
                                .clamp(0.0, self.constants.homeostatic_max_offset);
                        }
                    }
                    None
                }
            };

            if let Some((nid, position, polarity, transmitter_type, _excitatory)) = fire_info {
                // 记录发放
                self.fire_count_accumulator += 1;

                fire_events.push(FireEvent {
                    neuron_id: nid,
                    tick: self.current_tick,
                    position,
                    transmitter_type,
                });

                // 记录发放到代谢系统
                self.metabolism.record_fire();

                // 产生电场波动（LAWS §2.4）
                let e_wave = Wave::electrical(
                    position,
                    self.current_tick,
                    self.constants.fire_electrical_amplitude,
                    polarity,
                    self.constants.wave_speed_electrical,
                );
                self.field.inject_wave(e_wave);

                // 释放化学递质到化学场（LAWS §2.4）
                let c_wave = Wave::chemical(
                    position,
                    self.current_tick,
                    self.constants.fire_chemical_amplitude,
                    polarity,
                    self.constants.wave_speed_chemical,
                    transmitter_type,
                );
                self.field.inject_wave(c_wave);

                // 突触传导入队（LAWS §2.5, §2.5.1, §2.5.2）
                let stf_u = self.constants.stf_base_utilization;
                let pre_syn_ids: Vec<SynapseId> = self.entities.pre_synapses(nid).to_vec();
                for sid in pre_syn_ids {
                    let (post_id, delay, weight, syn_transmitter, available, utilization) = {
                        let syn = match self.entities.get_synapse(sid) {
                            Some(s) => s,
                            None => continue,
                        };
                        (
                            syn.post,
                            syn.delay,
                            syn.weight,
                            syn.transmitter_type,
                            syn.available,
                            syn.utilization,
                        )
                    };

                    // STF: 发放时易化跳跃 u → u + U(1-u)（LAWS §2.5.2）
                    let u_effective = utilization + stf_u * (1.0 - utilization);

                    // type_modulation: post 神经元对该递质类型的敏感度
                    let type_modulation = self
                        .entities
                        .get_neuron(post_id)
                        .and_then(|n| n.sensitivity.get(syn_transmitter).copied())
                        .unwrap_or(0.0);

                    // I_syn = weight × polarity × type_modulation × u × available（LAWS §2.5）
                    let current = weight * polarity * type_modulation * u_effective * available;

                    self.delivery_queue.enqueue(
                        self.current_tick,
                        delay,
                        PendingSignal {
                            target: post_id,
                            current,
                            transmitter_type: syn_transmitter,
                        },
                    );

                    // 突触使用时活跃度增加 + TM模型状态更新（LAWS §2.5.1, §2.5.2）
                    if let Some(syn) = self.entities.get_synapse_mut(sid) {
                        syn.activity = (syn.activity + self.constants.activity_boost).min(1.0);
                        // STF: u → u + U(1-u)
                        syn.utilization = u_effective;
                        // STD: x → x - u·x（消耗比例为 u_effective × available）
                        syn.available *= 1.0 - self.constants.std_depletion_rate * u_effective;
                    }
                }
            }
        }

        fire_events
    }

    /// 阶段 10：突触缩放（LAWS §3.5）
    ///
    /// 每 SCALING_INTERVAL tick，乘性缩放每个神经元的所有输入突触权重，
    /// 使总输入权重收敛到 SCALING_TARGET。
    fn synaptic_scaling(&mut self) {
        let interval = self.constants.scaling_interval;
        if interval == 0 || self.current_tick % interval != 0 {
            return;
        }

        let target = self.constants.scaling_target;
        let min_w = self.constants.min_weight;
        let max_w = self.constants.max_weight;

        let neuron_ids: Vec<NeuronId> = self.entities.neuron_ids();
        for nid in neuron_ids {
            let input_sids: Vec<SynapseId> = self.entities.post_synapses(nid).to_vec();
            if input_sids.is_empty() {
                continue;
            }

            // 计算总输入权重
            let w_total: f32 = input_sids
                .iter()
                .filter_map(|sid| self.entities.get_synapse(*sid))
                .map(|s| s.weight)
                .sum();

            if w_total <= 0.0 {
                continue;
            }

            let scale = target / w_total;

            // 乘性缩放
            for sid in &input_sids {
                if let Some(syn) = self.entities.get_synapse_mut(*sid) {
                    syn.weight = (syn.weight * scale).clamp(min_w, max_w);
                }
            }
        }
    }

    /// 阶段 8：结构可塑性（LAWS §4）
    fn structural_plasticity(&mut self) {
        // 计算突触布线总长度（归一化）（LAWS §5.1）
        let total_normalized_wiring_length: f64 = self
            .entities
            .synapses()
            .map(|syn| {
                let d = match (
                    self.entities.get_neuron(syn.pre),
                    self.entities.get_neuron(syn.post),
                ) {
                    (Some(pre), Some(post)) => pre.position.distance(&post.position),
                    _ => 0.0,
                };
                (d / self.constants.space_radius) as f64
            })
            .sum();

        // 代谢结算（LAWS §5.1）须先于门控，使修剪/生长/分裂使用本 tick 更新后的状态
        self.metabolism.settle(
            self.entities.neuron_count(),
            self.entities.synapse_count(),
            total_normalized_wiring_length,
            &self.constants,
        );

        let is_deficit = self.metabolism.is_deficit();
        let growth_multiplier = self.metabolism.growth_multiplier(&self.constants);

        // 突触修剪（LAWS §4.1）
        structure::prune_synapses(
            &mut self.entities,
            self.current_tick,
            &self.constants,
            is_deficit,
            &mut self.rng,
        );

        // 突触生长（LAWS §4.2）
        structure::grow_synapses(
            &mut self.entities,
            self.current_tick,
            &self.constants,
            growth_multiplier,
            &mut self.rng,
        );

        // 神经元分裂（LAWS §4.3）——赤字时完全禁止分裂，防止 boom-bust
        if !is_deficit {
            structure::neurogenesis(
                &mut self.entities,
                &mut self.field,
                self.current_tick,
                &self.constants,
                growth_multiplier,
                &mut self.rng,
            );
        }

        // 神经元凋亡（LAWS §4.4）
        structure::apoptosis(
            &mut self.entities,
            &mut self.field,
            self.current_tick,
            &self.constants,
            is_deficit,
        );

        // 新生期高敏态更新（LAWS §4.3.1）
        use brain_entity::neonate;
        neonate::update_neonate_status(&mut self.entities, &self.constants, self.current_tick);
    }

    /// 获取当前统计信息
    pub fn stats(&self) -> UniverseStats {
        UniverseStats {
            tick: self.current_tick,
            neuron_count: self.entities.neuron_count(),
            synapse_count: self.entities.synapse_count(),
            energy_pool: self.metabolism.energy_pool,
            metabolic_state: self.metabolism.state,
            net_flux: self.metabolism.net_flux(),
            active_waves: self.field.active_waves.len(),
            fire_count: self.fire_count_accumulator,
        }
    }

    /// 重置发放累积计数器（由观测器在读取后调用）
    pub fn reset_fire_counter(&mut self) {
        self.fire_count_accumulator = 0;
    }
}

/// 宇宙统计信息（只读快照）
#[derive(Debug, Clone)]
pub struct UniverseStats {
    pub tick: u64,
    pub neuron_count: usize,
    pub synapse_count: usize,
    pub energy_pool: f64,
    pub metabolic_state: MetabolicState,
    pub net_flux: f64,
    pub active_waves: usize,
    pub fire_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_produces_reproducible_stats() {
        let constants = PhysicsConstants::default();
        let mut u1 = Universe::new(constants.clone(), 42);
        let mut u2 = Universe::new(constants, 42);

        for _ in 0..64 {
            u1.tick();
            u2.tick();
        }

        let s1 = u1.stats();
        let s2 = u2.stats();

        assert_eq!(s1.tick, s2.tick);
        assert_eq!(s1.neuron_count, s2.neuron_count);
        assert_eq!(s1.synapse_count, s2.synapse_count);
        assert_eq!(s1.active_waves, s2.active_waves);
        assert_eq!(s1.fire_count, s2.fire_count);
        assert!((s1.energy_pool - s2.energy_pool).abs() < 1e-9);
        assert!((s1.net_flux - s2.net_flux).abs() < 1e-12);
    }

    #[test]
    fn energy_is_allocated_before_fire_decision() {
        let mut constants = PhysicsConstants::default();
        constants.neuron_basal_energy_cost = 0.0;
        constants.min_fire_energy = 0.6;
        constants.fire_energy_cost = 0.0;
        constants.energy_pool_allocation_rate = 1.0;
        constants.base_energy_priority = 1.0;
        constants.fire_priority_weight = 0.0;
        constants.synapse_priority_weight = 0.0;
        constants.synapse_count_priority_weight = 0.0;
        constants.energy_absorption_efficiency = 1.0;
        constants.electrical_coupling = 0.0;
        constants.chemical_coupling = 0.0;
        constants.field_absorption_rate = 0.0;

        let mut u = Universe::new(constants, 7);
        let nid = u.entities.neuron_ids()[0];
        {
            let n = u.entities.get_neuron_mut(nid).expect("neuron should exist");
            n.energy = 0.0;
            n.membrane_potential = 10.0;
            n.threshold = 0.2;
            n.refractory_remaining = 0;
        }

        u.tick();

        assert_eq!(u.fire_count_accumulator, 1);
    }
}
