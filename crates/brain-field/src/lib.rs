//! # brain-field
//!
//! 场系统——场的空间离散化、波动传播、场值演化（LAWS §1.2, §2.2）
//!
//! 场是弥漫在整个空间中的连续量，是波动的载体，是信息传递的介质。

mod grid;
mod vec3;
mod wave;

pub use grid::SpatialGrid;
pub use vec3::Vec3;
pub use wave::{FieldType, Wave};

use brain_constants::PhysicsConstants;
use rand::Rng;

/// 场系统——包含电场、化学场和活跃波动（LAWS §1.2）
pub struct Field {
    /// 电场值的空间分布
    pub electrical: SpatialGrid,
    /// 各种化学场值的空间分布，索引 = 递质类型
    pub chemical: Vec<SpatialGrid>,
    /// 当前活跃的波动列表
    pub active_waves: Vec<Wave>,
    /// 场的空间分辨率（网格间距）
    pub grid_spacing: f32,
}

impl Field {
    /// 创建初始场状态（LAWS §8）
    /// 空间中存在低幅度的随机波动（"原始混沌"）
    pub fn new(constants: &PhysicsConstants, rng: &mut impl Rng) -> Self {
        let grid_spacing = constants.space_radius / 10.0; // Phase 1: 粗粒度网格
        let electrical = SpatialGrid::new(constants.space_radius, grid_spacing);
        let mut chemical = Vec::with_capacity(constants.n_transmitter_types);
        for _ in 0..constants.n_transmitter_types {
            chemical.push(SpatialGrid::new(constants.space_radius, grid_spacing));
        }

        let mut field = Field {
            electrical,
            chemical,
            active_waves: Vec::new(),
            grid_spacing,
        };

        // 初始场噪声（LAWS §8）——以波动形式注入"原始混沌"
        //
        // 物理含义：宇宙诞生时的随机涨落。
        // - 波动在不同时刻产生（origin_tick 错开），形成持续的刺激序列
        // - 极性正负对称随机，避免初态偏置
        let n_initial_waves = 30;
        for i in 0..n_initial_waves {
            let pos = Vec3::new(
                rng.gen_range(-constants.space_radius..constants.space_radius),
                rng.gen_range(-constants.space_radius..constants.space_radius),
                rng.gen_range(-constants.space_radius..constants.space_radius),
            )
            .clamp_to_sphere(constants.space_radius);

            let amplitude = rng.gen_range(0.5..1.0) * constants.initial_field_noise_amplitude;
            let polarity = if rng.gen::<bool>() { 1.0 } else { -1.0 };
            // 波动在不同时刻产生，错开 origin_tick，形成持续刺激
            let origin_tick = i as u64;

            // 电场波动
            field.active_waves.push(Wave::electrical(
                pos,
                origin_tick,
                amplitude,
                polarity,
                constants.wave_speed_electrical,
            ));

            // 化学场波动（随机递质类型）
            let transmitter = rng.gen_range(0..constants.n_transmitter_types);
            field.active_waves.push(Wave::chemical(
                pos,
                origin_tick,
                amplitude * 0.5,
                polarity,
                constants.wave_speed_chemical,
                transmitter,
            ));
        }

        field
    }

    /// 注入一个新波动到场中
    pub fn inject_wave(&mut self, wave: Wave) {
        self.active_waves.push(wave);
    }

    /// 场演化——阶段 1（LAWS §2.2）
    /// 所有波动向前传播一步，场值更新（扩散 + 衰减）
    pub fn evolve(&mut self, current_tick: u64, constants: &PhysicsConstants, rng: &mut impl Rng) {
        // 0. 场的热涨落（LAWS §2.2.1）——有限温度系统的随机扰动
        if constants.field_noise_interval > 0 && current_tick % constants.field_noise_interval == 0
        {
            let pos = Vec3::new(
                rng.gen_range(-constants.space_radius..constants.space_radius),
                rng.gen_range(-constants.space_radius..constants.space_radius),
                rng.gen_range(-constants.space_radius..constants.space_radius),
            )
            .clamp_to_sphere(constants.space_radius);

            // 热涨落极性随机：正或负（对称涨落）
            let polarity: f32 = if rng.gen::<bool>() { 1.0 } else { -1.0 };

            self.active_waves.push(Wave::electrical(
                pos,
                current_tick,
                constants.field_noise_amplitude,
                polarity,
                constants.wave_speed_electrical,
            ));
        }

        // 1. 电场时间衰减
        self.electrical.decay(constants.electrical_temporal_decay);

        // 2. 化学场时间衰减 + 离散拉普拉斯扩散（LAWS §2.2）
        for chem in &mut self.chemical {
            chem.decay(constants.chemical_temporal_decay);
            chem.diffuse(constants.diffusion_rate);
        }

        // 3. 波前推进——每个活跃波动对场的贡献
        for wave in &self.active_waves {
            let elapsed = current_tick.saturating_sub(wave.origin_tick) as f32;
            let wave_front_radius = wave.speed * elapsed;
            let wave_front_radius_next = wave.speed * (elapsed + 1.0);

            match wave.field_type {
                FieldType::Electrical => {
                    // 电场波：amplitude(r) = A₀ × exp(-r × ELECTRICAL_DECAY_RATE)（LAWS §1.2.1）
                    self.electrical.apply_wave_front(
                        &wave.origin,
                        wave_front_radius,
                        wave_front_radius_next,
                        wave.amplitude * wave.polarity,
                        constants.electrical_decay_rate,
                    );
                }
                FieldType::Chemical(transmitter_type) => {
                    if transmitter_type < self.chemical.len() {
                        // 化学波：concentration(r, t) = C₀ × exp(-r × SPATIAL_DECAY) × exp(-t × TEMPORAL_DECAY)（LAWS §1.2.2）
                        // 时间衰减因子：chemical_temporal_decay 是乘法衰减率（每 tick × 0.95），
                        // 等价于 exp(t × ln(0.95))，即 0.95^elapsed
                        let temporal_factor = constants.chemical_temporal_decay.powf(elapsed);
                        self.chemical[transmitter_type].apply_wave_front(
                            &wave.origin,
                            wave_front_radius,
                            wave_front_radius_next,
                            wave.amplitude * wave.polarity * temporal_factor,
                            constants.chemical_spatial_decay,
                        );
                    }
                }
            }
        }

        // 4. 波动自然消亡（LAWS §1.5 能量耗散）
        //
        // 电场波：A_eff = A₀ × exp(-r × ELECTRICAL_DECAY_RATE)
        // 化学波：A_eff = C₀ × exp(-r × SPATIAL_DECAY) × TEMPORAL_DECAY^t
        // 当有效振幅衰减到可忽略（< 1e-3）时，波自然消亡。
        // 同时保留边界检查作为兜底。
        let space_radius = constants.space_radius;
        let elec_decay = constants.electrical_decay_rate;
        let chem_spatial_decay = constants.chemical_spatial_decay;
        let chem_temporal_decay = constants.chemical_temporal_decay;
        self.active_waves.retain(|wave| {
            let elapsed = current_tick.saturating_sub(wave.origin_tick) as f32;
            let front_radius = wave.speed * elapsed;

            // 规则 1：波前飞出球体边界
            if front_radius >= space_radius * 2.0 {
                return false;
            }

            // 规则 2：振幅衰减到可忽略——波的能量耗散殆尽
            // 几何扩散 1/(1+r) × 介质吸收 exp(-r×α)
            let effective_amplitude = match wave.field_type {
                FieldType::Electrical => {
                    wave.amplitude / (1.0 + front_radius) * (-front_radius * elec_decay).exp()
                }
                FieldType::Chemical(_) => {
                    // 空间衰减（几何+介质）× 时间衰减（LAWS §1.2.2）
                    wave.amplitude / (1.0 + front_radius)
                        * (-front_radius * chem_spatial_decay).exp()
                        * chem_temporal_decay.powf(elapsed)
                }
            };
            effective_amplitude > 1e-3
        });
    }

    /// 查询某位置的电场值
    pub fn electrical_at(&self, pos: &Vec3) -> f32 {
        self.electrical.value_at(pos)
    }

    /// 查询某位置的第 k 种化学场值
    pub fn chemical_at(&self, pos: &Vec3, transmitter_type: usize) -> f32 {
        if transmitter_type < self.chemical.len() {
            self.chemical[transmitter_type].value_at(pos)
        } else {
            0.0
        }
    }

    /// 查询某位置的第 k 种化学场梯度（LAWS §4.3 趋化）
    pub fn chemical_gradient_at(&self, pos: &Vec3, transmitter_type: usize) -> Vec3 {
        if transmitter_type < self.chemical.len() {
            self.chemical[transmitter_type].gradient_at(pos)
        } else {
            Vec3::zero()
        }
    }

    /// 查询某位置的电场梯度（LAWS §4.3 电趋化 galvanotaxis）
    pub fn electrical_gradient_at(&self, pos: &Vec3) -> Vec3 {
        self.electrical.gradient_at(pos)
    }
}
