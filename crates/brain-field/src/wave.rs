//! 波动——场的局部扰动在空间中的传播（LAWS §1.5）

use crate::Vec3;

/// 场类型
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldType {
    /// 电场——快速、短程
    Electrical,
    /// 化学场——慢速、长程，索引对应递质类型
    Chemical(usize),
}

/// 波动——场的局部扰动在空间中的传播（LAWS §1.5）
///
/// 波动在途中不可修改。波前到达某个位置时，
/// 该位置的场值发生变化，进而影响该位置附近的神经元。
#[derive(Debug, Clone)]
pub struct Wave {
    /// 源位置
    pub origin: Vec3,
    /// 产生时刻
    pub origin_tick: u64,
    /// 初始振幅
    pub amplitude: f32,
    /// 场类型
    pub field_type: FieldType,
    /// 传播速度（由场类型决定）
    pub speed: f32,
    /// 极性：+1（兴奋）或 -1（抑制）
    pub polarity: f32,
}

impl Wave {
    /// 创建电场波动
    pub fn electrical(origin: Vec3, origin_tick: u64, amplitude: f32, polarity: f32, speed: f32) -> Self {
        Self {
            origin,
            origin_tick,
            amplitude,
            field_type: FieldType::Electrical,
            speed,
            polarity,
        }
    }

    /// 创建化学场波动
    pub fn chemical(
        origin: Vec3,
        origin_tick: u64,
        amplitude: f32,
        polarity: f32,
        speed: f32,
        transmitter_type: usize,
    ) -> Self {
        Self {
            origin,
            origin_tick,
            amplitude,
            field_type: FieldType::Chemical(transmitter_type),
            speed,
            polarity,
        }
    }
}
