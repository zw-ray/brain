//! 入口层观测：宇宙快照 + 可选刺激附注（不属于 brain-observer 的物理快照）

use brain_metabolism::MetabolicState;
use brain_observer::UniverseSnapshot;

/// 与 `StdoutObserver` 类似，但额外打印本 tick 的 `TickStimulus::observe_note`（若有）
pub struct StdoutWithStimulusNote {
    pub interval: u64,
}

impl StdoutWithStimulusNote {
    pub fn new(interval: u64) -> Self {
        Self { interval }
    }

    pub fn print(
        &mut self,
        snapshot: &UniverseSnapshot,
        stimulus_note: Option<&str>,
        effector_note: Option<&str>,
    ) {
        if snapshot.tick % self.interval != 0 {
            return;
        }

        let state_str = match snapshot.metabolic_state {
            MetabolicState::Surplus => "盈余",
            MetabolicState::Steady => "稳态",
            MetabolicState::Deficit => "赤字",
        };

        let eff = effector_note.unwrap_or("-");

        match stimulus_note {
            Some(note) => println!(
                "[tick {:>6}] 刺激:{} | 输出:{} | 神经元: {:>4} | 突触: {:>6} | 能量池: {:>8.2} | 状态: {} | 净通量: {:>+8.4} | 波动: {:>4} | 发放: {:>3}",
                snapshot.tick,
                note,
                eff,
                snapshot.neuron_count,
                snapshot.synapse_count,
                snapshot.energy_pool,
                state_str,
                snapshot.net_flux,
                snapshot.active_waves,
                snapshot.fire_count,
            ),
            None => println!(
                "[tick {:>6}] 输出:{} | 神经元: {:>4} | 突触: {:>6} | 能量池: {:>8.2} | 状态: {} | 净通量: {:>+8.4} | 波动: {:>4} | 发放: {:>3}",
                snapshot.tick,
                eff,
                snapshot.neuron_count,
                snapshot.synapse_count,
                snapshot.energy_pool,
                state_str,
                snapshot.net_flux,
                snapshot.active_waves,
                snapshot.fire_count,
            ),
        }
    }
}
