//! # brain-transducer
//!
//! **抽象转导层**（LAWS §6.1）：只定义「外界 → 场波动」的接口，**不包含**任何具体感官模态。
//!
//! 具体实现放在独立 crate 中，例如：
//! - `brain_transducer_visual` — 视觉（灰度图 → 感受野 → 波，LAWS §6.2）
//! - 未来：`brain-transducer-audio` — 听觉模态

mod tick_stimulus;

pub use tick_stimulus::{NullStimulus, StimulusEmit, TickStimulus};

use brain_constants::PhysicsConstants;
use brain_field::Wave;

/// 帧级转导器——将**某一模态**的一帧输入映射为待注入的波动（LAWS §6.1）
///
/// 每种模态实现本 trait 并指定关联类型 `Input`（如视觉 crate 中的 `VisualInput`）。
pub trait Transducer {
    /// 该转导器接受的输入类型（由具体模态 crate 定义）
    type Input;
    /// 将外部输入转换为一组波动；`origin_tick` 须与注入当刻 `Universe::current_tick` 一致（LAWS §1.5）
    fn transduce(
        &self,
        input: &Self::Input,
        origin_tick: u64,
        constants: &PhysicsConstants,
    ) -> Vec<Wave>;
}
