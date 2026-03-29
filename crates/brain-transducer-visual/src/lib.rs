//! # brain-transducer-visual
//!
//! **视觉模态**转导实现（LAWS §6.2）：灰度帧 → 感受野网格 → 场波动。
//!
//! 抽象 trait（`Transducer`、`TickStimulus`）定义在 `brain-transducer` crate（`brain_transducer`）中；本 crate 仅提供视觉相关类型。
//!
//! 未来听觉等模态应使用并列 crate（如 `brain-transducer-audio`），保持依赖方向：`brain-transducer-visual` → `brain-transducer`。

mod digit_patterns;
mod digit_stimulus;
mod visual_transducer;

pub use digit_patterns::{
    digit_luma_row_major, perturb_pixels_additive_uniform, DIGIT_GRID, LUMA_BACKGROUND, LUMA_INK,
};
pub use digit_stimulus::{DigitCyclingVisualStimulus, DigitVisualStimulusConfig};
pub use visual_transducer::{VisualInput, VisualTransducer};

/// 常用抽象再导出，便于入口只依赖本 crate
pub use brain_transducer::{NullStimulus, StimulusEmit, TickStimulus, Transducer};
