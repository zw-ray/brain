//! # brain-runner
//!
//! **入口编排层**：把 LAWS §6.1 的边界（`TickStimulus`）与 §2.1 的宇宙步进（`Universe::tick`）连成一步。
//! 不引入任何物理定律；仅保证顺序：**先** `emit_for_tick` + `inject_wave`，**再** `tick`。
//!
//! `brain-sim`、`brain-viz` 等可执行入口应通过本 crate 调用，避免各处手写四行注入逻辑。

use brain_core::Universe;
use brain_effector::{NullEffector, TickEffector};
use brain_transducer::TickStimulus;

/// 单步编排的 harness 元数据（不参与场方程）
#[derive(Debug, Clone, Default)]
pub struct UniverseStepMeta {
    pub observe_note: Option<String>,
    /// 视觉模态：本 tick 电场注入加权质心（世界坐标），无则 `None`
    pub visual_injection_centroid: Option<[f32; 3]>,
    /// 输出器官读回附注
    pub effector_output_note: Option<String>,
    /// 输出器官置信度
    pub effector_confidence: Option<f32>,
}

/// 执行一个完整宇宙步：在 `current_tick` 上产生外部波动、注入场、再推进 tick。
///
/// 返回的 `observe_note` 来自 `StimulusEmit`，仅供 HUD / 日志。
pub fn advance_universe(
    universe: &mut Universe,
    stimulus: &mut impl TickStimulus,
) -> UniverseStepMeta {
    let mut effector = NullEffector;
    advance_universe_with_effector(universe, stimulus, &mut effector)
}

/// 执行一个完整宇宙步（带输出器官）：
/// 先输入转导注入，再推进 tick，最后做输出读回。
pub fn advance_universe_with_effector<E: TickEffector>(
    universe: &mut Universe,
    stimulus: &mut impl TickStimulus,
    effector: &mut E,
) -> UniverseStepMeta {
    let t = universe.current_tick;
    let emit = stimulus.emit_for_tick(t, &universe.constants);
    let observe_note = emit.observe_note;
    let visual_injection_centroid = emit
        .visual_injection_centroid
        .map(|v| [v.x, v.y, v.z]);
    for w in emit.waves {
        universe.field.inject_wave(w);
    }
    universe.tick();

    let mut effector_emit = effector.extract_for_tick(
        universe.current_tick.saturating_sub(1),
        &universe.last_fire_events,
        observe_note.as_deref(),
    );
    for mut w in effector_emit.feedback_waves.drain(..) {
        // 输出反馈在下一 tick 生效，确保 origin_tick 与当前 tick 一致（LAWS §1.5）。
        w.origin_tick = universe.current_tick;
        universe.field.inject_wave(w);
    }

    UniverseStepMeta {
        observe_note,
        visual_injection_centroid,
        effector_output_note: effector_emit.output_note,
        effector_confidence: effector_emit.confidence,
    }
}
