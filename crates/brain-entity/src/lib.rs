//! # brain-entity
//!
//! 神经元与突触的数据结构与局部规则（LAWS §1.3, §1.4）
//!
//! 包含：
//! - 神经元（Neuron）和突触（Synapse）的数据结构
//! - 延迟投递队列（DeliveryQueue）
//! - 实体存储与空间索引（EntityStore）
//! - STDP 学习（plasticity）
//! - 受体特化（receptor）
//! - 结构可塑性（structure）

pub mod neuron;
pub mod synapse;
pub mod delivery;
pub mod storage;
pub mod plasticity;
pub mod receptor;
pub mod structure;
pub mod neonate;

pub use neuron::{Neuron, NeuronId};
pub use synapse::{Synapse, SynapseId};
pub use delivery::{DeliveryQueue, PendingSignal};
pub use storage::EntityStore;
