//! # brain-metabolism
//!
//! 代谢系统——能量收支的全局账本（LAWS §5）
//!
//! 外部输入的功率是有限的，这是神经系统规模的根本约束。

use brain_constants::PhysicsConstants;

/// 代谢状态（LAWS §5.2）
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MetabolicState {
    /// 盈余：允许加速生长
    Surplus,
    /// 稳态：基准速率
    Steady,
    /// 赤字：限制生长，加速修剪
    Deficit,
}

/// 代谢系统——能量收支的全局账本（LAWS §5）
#[derive(Debug, Clone)]
pub struct Metabolism {
    /// 能量储备池
    pub energy_pool: f64,
    /// 当前 tick 的收入
    pub income: f64,
    /// 当前 tick 的支出
    pub expenditure: f64,
    /// 当前 tick 的耗散
    pub dissipation: f64,
    /// 当前代谢状态
    pub state: MetabolicState,
    /// 当前 tick 的发放计数
    pub fire_count: usize,
    /// 当前 tick（用于早期生长支持判断）
    pub current_tick: u64,
    /// 神经元的优先级计算缓存，用于能量分配（§2.7.1）
    pub neuron_priorities: Vec<f32>,
    /// 本 tick 通过“当期流入直配通道”已消耗的能量（用于结算时扣除，防双计）
    pub direct_inflow_consumed: f64,
}

impl Metabolism {
    /// 创建初始代谢系统（LAWS §5.1）
    pub fn new(constants: &PhysicsConstants) -> Self {
        Metabolism {
            energy_pool: constants.initial_energy_reserve,
            income: 0.0,
            expenditure: 0.0,
            dissipation: 0.0,
            state: MetabolicState::Surplus,
            fire_count: 0,
            current_tick: 0,
            neuron_priorities: Vec::new(),
            direct_inflow_consumed: 0.0,
        }
    }

    /// 每 tick 结算（LAWS §5.1）
    pub fn settle(
        &mut self,
        neuron_count: usize,
        synapse_count: usize,
        total_normalized_wiring_length: f64,
        constants: &PhysicsConstants,
    ) {
        // 收入：当期流入中，未被阶段5“直配通道”先行消耗的剩余部分
        self.income = (constants.external_power_input - self.direct_inflow_consumed).max(0.0);

        // 支出（LAWS §5.1）
        // 布线成本：Σ (distance_i / SPACE_RADIUS) × WIRING_DISTANCE_COST
        self.expenditure = neuron_count as f64 * constants.neuron_cost
            + synapse_count as f64 * constants.synapse_cost
            + total_normalized_wiring_length * constants.wiring_distance_cost
            + self.fire_count as f64 * constants.fire_cost;

        // 耗散（LAWS §5.1）
        // energy_pool × (1 - ENERGY_DISSIPATION_RATE)
        self.dissipation = self.energy_pool * (1.0 - constants.energy_dissipation_rate);

        // 更新储备
        self.energy_pool += self.income - self.expenditure;
        self.energy_pool -= self.dissipation;
        self.energy_pool = self.energy_pool.max(0.0);

        // 判定状态（反映真实代谢收支）
        let net = self.income - self.expenditure - self.dissipation;
        self.state = if net > constants.surplus_threshold {
            MetabolicState::Surplus
        } else if net < -constants.surplus_threshold
            || self.energy_pool < constants.reserve_critical
        {
            MetabolicState::Deficit
        } else {
            MetabolicState::Steady
        };

        // 重置发放计数
        self.fire_count = 0;
        self.direct_inflow_consumed = 0.0;
        // 更新当前 tick
        self.current_tick += 1;
    }

    /// 记录一次发放
    pub fn record_fire(&mut self) {
        self.fire_count += 1;
    }

    /// 获取生长倍率（LAWS §5.2, §5.3）
    pub fn growth_multiplier(&self, constants: &PhysicsConstants) -> f32 {
        // 早期生长支持（LAWS §5.3）
        // 仅在储备未跌破危急阈值时放大生长；
        // 储备见底时必须回到真实代谢门控，避免在能量耗尽期继续加速扩张。
        if self.current_tick < constants.early_growth_ticks
            && self.energy_pool >= constants.reserve_critical
            && self.state != MetabolicState::Deficit
        {
            return constants.early_growth_multiplier;
        }

        match self.state {
            MetabolicState::Surplus => constants.surplus_growth_multiplier,
            MetabolicState::Steady => 1.0,
            MetabolicState::Deficit => constants.deficit_growth_multiplier,
        }
    }

    /// 是否处于赤字状态
    pub fn is_deficit(&self) -> bool {
        self.state == MetabolicState::Deficit
    }

    /// 净通量
    pub fn net_flux(&self) -> f64 {
        self.income - self.expenditure - self.dissipation
    }

    /// 能量分配（LAWS §5.4）——从全局池按优先级竞争分配能量到个体神经元
    ///
    /// 参数：
    /// - `priorities`: 每个神经元的优先级（与返回值一一对应）
    /// - `current_energies`: 每个神经元当前的能量水平
    /// - `constants`: 物理常数
    ///
    /// 返回：每个神经元实际获得的能量增量
    pub fn allocate_energy(
        &mut self,
        priorities: &[f32],
        current_energies: &[f32],
        constants: &PhysicsConstants,
    ) -> Vec<f32> {
        let n = priorities.len();
        if n == 0 {
            return Vec::new();
        }

        // 1. 计算本 tick 可分配预算
        // 来自两部分：
        // - 池内可分配份额
        // - 当期流入的可分配份额（直配通道）
        // 直配通道的消耗会在 settle() 中从收入里扣除，避免双计。
        let pool_budget = self.energy_pool * constants.energy_pool_allocation_rate;
        let direct_inflow_budget =
            constants.external_power_input * constants.energy_pool_allocation_rate;
        let budget = pool_budget + direct_inflow_budget;
        if budget <= 0.0 {
            return vec![0.0; n];
        }

        // 2. 计算优先级总和
        let total_priority: f32 = priorities.iter().sum();
        if total_priority <= 0.0 {
            return vec![0.0; n];
        }

        // 3. 按优先级比例分配
        let mut allocations = Vec::with_capacity(n);
        let mut total_consumed = 0.0f64;

        for i in 0..n {
            let share = budget * (priorities[i] as f64 / total_priority as f64);
            let actual_absorbed = (share * constants.energy_absorption_efficiency as f64)
                .min((1.0 - current_energies[i] as f64).max(0.0));
            allocations.push(actual_absorbed as f32);

            // 从池中扣除（含热力学损耗）
            let consumed = if constants.energy_absorption_efficiency > 0.0 {
                actual_absorbed / constants.energy_absorption_efficiency as f64
            } else {
                0.0
            };
            total_consumed += consumed;
        }

        // 4. 扣减来源：先扣池内预算，不足部分记入当期流入直配消耗
        let from_pool = total_consumed.min(self.energy_pool);
        self.energy_pool = (self.energy_pool - from_pool).max(0.0);
        self.direct_inflow_consumed = (total_consumed - from_pool).max(0.0);

        allocations
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metabolism_creation() {
        let constants = PhysicsConstants::default();
        let metabolism = Metabolism::new(&constants);
        assert_eq!(metabolism.energy_pool, constants.initial_energy_reserve);
    }

    #[test]
    fn test_energy_conservation() {
        let constants = PhysicsConstants::default();
        let mut metabolism = Metabolism::new(&constants);
        let initial_pool = metabolism.energy_pool;

        metabolism.settle(1, 0, 0.0, &constants);

        // 验证能量守恒：pool_new = pool_old + income - expenditure - dissipation
        let expected = initial_pool + metabolism.income
            - (1.0 * constants.neuron_cost)
            - initial_pool * (1.0 - constants.energy_dissipation_rate);
        assert!((metabolism.energy_pool - expected.max(0.0)).abs() < 1e-10);
    }

    #[test]
    fn test_early_window_does_not_force_surplus_state() {
        let mut constants = PhysicsConstants::default();
        constants.early_growth_ticks = 10_000;
        constants.reserve_critical = 3.0;

        let mut metabolism = Metabolism::new(&constants);
        metabolism.energy_pool = 0.0;
        metabolism.fire_count = 0;

        metabolism.settle(10_000, 20_000, 0.0, &constants);

        assert_eq!(metabolism.state, MetabolicState::Deficit);
    }

    #[test]
    fn test_early_growth_support_stops_when_reserve_critical() {
        let mut constants = PhysicsConstants::default();
        constants.early_growth_ticks = 10_000;
        constants.reserve_critical = 3.0;
        constants.early_growth_multiplier = 2.0;
        constants.deficit_growth_multiplier = 0.1;

        let mut metabolism = Metabolism::new(&constants);
        metabolism.energy_pool = 0.0;
        metabolism.state = MetabolicState::Deficit;
        metabolism.current_tick = 100;

        assert!(
            (metabolism.growth_multiplier(&constants) - constants.deficit_growth_multiplier).abs()
                < f32::EPSILON
        );
    }

    #[test]
    fn test_early_growth_support_disabled_in_deficit_state() {
        let mut constants = PhysicsConstants::default();
        constants.early_growth_ticks = 10_000;
        constants.reserve_critical = 3.0;
        constants.early_growth_multiplier = 2.0;
        constants.deficit_growth_multiplier = 0.1;

        let mut metabolism = Metabolism::new(&constants);
        metabolism.energy_pool = 10.0;
        metabolism.state = MetabolicState::Deficit;
        metabolism.current_tick = 100;

        assert!(
            (metabolism.growth_multiplier(&constants) - constants.deficit_growth_multiplier).abs()
                < f32::EPSILON
        );
    }

    #[test]
    fn test_direct_inflow_allocation_is_accounted_in_settle() {
        let constants = PhysicsConstants::default();
        let mut metabolism = Metabolism::new(&constants);
        metabolism.energy_pool = 0.0;

        let allocations = metabolism.allocate_energy(&[1.0, 1.0], &[0.0, 0.0], &constants);

        assert!(allocations[0] >= 0.0);
        assert!(allocations[1] >= 0.0);
        let direct_spent = metabolism.direct_inflow_consumed;
        assert!(direct_spent >= 0.0);

        metabolism.settle(0, 0, 0.0, &constants);
        assert!(
            (metabolism.income - (constants.external_power_input - direct_spent).max(0.0)).abs()
                < 1e-10
        );
        assert!(metabolism.energy_pool >= 0.0);
    }
}
