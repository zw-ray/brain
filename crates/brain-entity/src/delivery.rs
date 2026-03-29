//! 延迟投递队列（LAWS §2.5 因果性）
//!
//! 当 pre 神经元发放时，信号不是立即到达 post，
//! 而是经过 delay tick 后才投递。

use crate::neuron::NeuronId;

/// 待投递的突触信号
#[derive(Debug, Clone)]
pub struct PendingSignal {
    /// 目标神经元
    pub target: NeuronId,
    /// 突触电流 = weight × polarity × type_modulation
    pub current: f32,
    /// 递质类型（用于受体特化追踪）
    pub transmitter_type: usize,
}

/// 突触信号的延迟投递队列
///
/// 使用环形缓冲区实现，索引 = tick % capacity
pub struct DeliveryQueue {
    /// 环形缓冲区
    buffer: Vec<Vec<PendingSignal>>,
    /// 缓冲区容量（= MAX_DELAY + 1）
    capacity: usize,
}

impl DeliveryQueue {
    /// 创建新的延迟投递队列
    pub fn new(max_delay: u32) -> Self {
        let capacity = max_delay as usize + 1;
        let mut buffer = Vec::with_capacity(capacity);
        for _ in 0..capacity {
            buffer.push(Vec::new());
        }
        DeliveryQueue { buffer, capacity }
    }

    /// 入队一个延迟信号
    /// 在 current_tick + delay 时投递
    pub fn enqueue(&mut self, current_tick: u64, delay: u32, signal: PendingSignal) {
        let target_tick = current_tick + delay as u64;
        let slot = (target_tick % self.capacity as u64) as usize;
        self.buffer[slot].push(signal);
    }

    /// 取出当前 tick 应投递的所有信号
    pub fn drain_current(&mut self, current_tick: u64) -> Vec<PendingSignal> {
        let slot = (current_tick % self.capacity as u64) as usize;
        std::mem::take(&mut self.buffer[slot])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_delivery_queue() {
        let mut queue = DeliveryQueue::new(10);
        let signal = PendingSignal {
            target: NeuronId(1),
            current: 0.5,
            transmitter_type: 0,
        };
        queue.enqueue(0, 3, signal);

        // tick 0, 1, 2 应该没有信号
        assert!(queue.drain_current(0).is_empty());
        assert!(queue.drain_current(1).is_empty());
        assert!(queue.drain_current(2).is_empty());

        // tick 3 应该有信号
        let signals = queue.drain_current(3);
        assert_eq!(signals.len(), 1);
        assert!((signals[0].current - 0.5).abs() < 1e-6);
    }
}
