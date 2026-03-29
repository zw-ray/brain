//! 按 tick 统一的外部刺激接口（LAWS §6.1）
//!
//! 模态无关：具体「每 tick 呈现什么」由各 `brain-transducer-*` 实现。

use brain_constants::PhysicsConstants;
use brain_field::{Vec3, Wave};

/// 单 tick 刺激产物：波动 + 可选观测附注（非物理状态）
#[derive(Debug)]
pub struct StimulusEmit {
    pub waves: Vec<Wave>,
    pub observe_note: Option<String>,
    /// 本 tick 电场注入点的亮度加权质心，供可视化（非物理状态）
    pub visual_injection_centroid: Option<Vec3>,
}

/// 外部输入的统一抽象——每 tick 产生注入场的波动（LAWS §6.1）
pub trait TickStimulus {
    /// `tick` 须与当前 `Universe::current_tick` 一致（作为波动 `origin_tick`）
    fn emit_for_tick(&mut self, tick: u64, constants: &PhysicsConstants) -> StimulusEmit;
}

/// 无外部刺激（对照实验；与模态无关）
#[derive(Debug, Clone, Default)]
pub struct NullStimulus;

impl TickStimulus for NullStimulus {
    fn emit_for_tick(&mut self, _tick: u64, _constants: &PhysicsConstants) -> StimulusEmit {
        StimulusEmit {
            waves: Vec::new(),
            observe_note: None,
            visual_injection_centroid: None,
        }
    }
}
