//! 基于 5×5 数字图样的 `TickStimulus`（视觉模态）

use crate::digit_patterns::{
    digit_luma_row_major, perturb_pixels_additive_uniform, DIGIT_GRID,
};
use crate::visual_transducer::{VisualInput, VisualTransducer};
use brain_constants::PhysicsConstants;
use brain_field::{FieldType, Vec3, Wave};
use brain_transducer::{StimulusEmit, TickStimulus, Transducer};
use rand::seq::SliceRandom;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// 5×5 数字循环 + 像素扰动参数
#[derive(Clone, Debug)]
pub struct DigitVisualStimulusConfig {
    pub ticks_per_digit: u64,
    pub perturb_after_tick: u64,
    pub additive_noise_half_amplitude: f32,
}

impl Default for DigitVisualStimulusConfig {
    fn default() -> Self {
        Self {
            ticks_per_digit: 40,
            perturb_after_tick: 160,
            additive_noise_half_amplitude: 0.12,
        }
    }
}

/// 5×5 数字 0–9 轮换 + 可选像素噪声 → `VisualTransducer`
///
/// 每轮循环随机打乱数字呈现顺序，消除位置-数字混淆。
#[derive(Debug)]
pub struct DigitCyclingVisualStimulus {
    visual: VisualTransducer,
    config: DigitVisualStimulusConfig,
    rng: ChaCha8Rng,
    /// 当前循环的数字呈现顺序（10 个数字的排列）
    cycle_order: Vec<u8>,
    /// 当前循环编号（用于检测换轮）
    current_cycle: u64,
}

impl DigitCyclingVisualStimulus {
    pub fn new(
        constants: &PhysicsConstants,
        rng_seed: u64,
        config: DigitVisualStimulusConfig,
    ) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(rng_seed);
        let mut order: Vec<u8> = (0..10).collect();
        order.shuffle(&mut rng);
        Self {
            visual: VisualTransducer::new(DIGIT_GRID, DIGIT_GRID, constants),
            config,
            rng,
            cycle_order: order,
            current_cycle: 0,
        }
    }

    pub fn config(&self) -> &DigitVisualStimulusConfig {
        &self.config
    }
}

/// 本 tick 电场注入点的振幅加权质心（与 `VisualTransducer` 每格一波一致）
fn electrical_injection_centroid(waves: &[Wave]) -> Option<Vec3> {
    let mut wsum = 0.0f32;
    let mut acc = Vec3::zero();
    for w in waves {
        if w.field_type != FieldType::Electrical {
            continue;
        }
        let wt = w.amplitude.abs();
        if wt < 1e-9 {
            continue;
        }
        acc = acc + w.origin * wt;
        wsum += wt;
    }
    if wsum < 1e-9 {
        return None;
    }
    Some(acc * (1.0 / wsum))
}

impl TickStimulus for DigitCyclingVisualStimulus {
    fn emit_for_tick(&mut self, tick: u64, constants: &PhysicsConstants) -> StimulusEmit {
        let td = self.config.ticks_per_digit.max(1);
        let position_in_cycle = ((tick / td) % 10) as usize;
        let cycle = tick / (td * 10);

        // 新循环开始时重新打乱顺序
        if cycle != self.current_cycle {
            self.current_cycle = cycle;
            self.cycle_order.shuffle(&mut self.rng);
        }

        let digit = self.cycle_order[position_in_cycle];
        let perturb = tick >= self.config.perturb_after_tick;

        let mut pixels = digit_luma_row_major(digit).to_vec();
        if perturb {
            perturb_pixels_additive_uniform(
                &mut pixels,
                &mut self.rng,
                self.config.additive_noise_half_amplitude,
            );
        }

        let input = VisualInput {
            width: DIGIT_GRID,
            height: DIGIT_GRID,
            pixels,
        };
        let waves = self.visual.transduce(&input, tick, constants);
        let visual_injection_centroid = electrical_injection_centroid(&waves);

        let note = format!(
            "数字:{} {}",
            digit,
            if perturb { "扰动" } else { "净" }
        );

        StimulusEmit {
            waves,
            observe_note: Some(note),
            visual_injection_centroid,
        }
    }
}
