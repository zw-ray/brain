//! 实体存储与空间索引
//!
//! 使用 HashMap 存储神经元和突触，
//! 使用简单的网格哈希实现空间索引。

use crate::neuron::{Neuron, NeuronId};
use crate::synapse::{Synapse, SynapseId};
use brain_field::Vec3;
use std::collections::HashMap;

/// 宇宙中所有实体的存储
pub struct EntityStore {
    /// 神经元存储：ID → Neuron
    neurons: HashMap<NeuronId, Neuron>,
    /// 突触存储：ID → Synapse
    synapses: HashMap<SynapseId, Synapse>,
    /// 前突触索引：NeuronId → Vec<SynapseId>
    pre_index: HashMap<NeuronId, Vec<SynapseId>>,
    /// 后突触索引：NeuronId → Vec<SynapseId>
    post_index: HashMap<NeuronId, Vec<SynapseId>>,
    /// 空间索引：网格哈希
    spatial_index: SpatialIndex,
    /// 下一个神经元 ID
    next_neuron_id: u64,
    /// 下一个突触 ID
    next_synapse_id: u64,
}

/// 简单的网格哈希空间索引
struct SpatialIndex {
    /// 网格间距
    cell_size: f32,
    /// 网格 → 神经元 ID 列表
    cells: HashMap<(i32, i32, i32), Vec<NeuronId>>,
}

impl SpatialIndex {
    fn new(cell_size: f32) -> Self {
        SpatialIndex {
            cell_size,
            cells: HashMap::new(),
        }
    }

    fn cell_key(&self, pos: &Vec3) -> (i32, i32, i32) {
        (
            (pos.x / self.cell_size).floor() as i32,
            (pos.y / self.cell_size).floor() as i32,
            (pos.z / self.cell_size).floor() as i32,
        )
    }

    fn insert(&mut self, id: NeuronId, pos: &Vec3) {
        let key = self.cell_key(pos);
        self.cells.entry(key).or_default().push(id);
    }

    fn remove(&mut self, id: NeuronId, pos: &Vec3) {
        let key = self.cell_key(pos);
        if let Some(cell) = self.cells.get_mut(&key) {
            cell.retain(|&nid| nid != id);
            if cell.is_empty() {
                self.cells.remove(&key);
            }
        }
    }

    /// 查找某位置附近 max_distance 内的所有神经元
    fn query_radius(&self, pos: &Vec3, max_distance: f32) -> Vec<NeuronId> {
        let mut result = Vec::new();
        let cells_range = (max_distance / self.cell_size).ceil() as i32;
        let center = self.cell_key(pos);

        for dz in -cells_range..=cells_range {
            for dy in -cells_range..=cells_range {
                for dx in -cells_range..=cells_range {
                    let key = (center.0 + dx, center.1 + dy, center.2 + dz);
                    if let Some(cell) = self.cells.get(&key) {
                        for &id in cell {
                            result.push(id);
                        }
                    }
                }
            }
        }
        result
    }
}

impl EntityStore {
    /// 创建空的实体存储
    pub fn new(spatial_cell_size: f32) -> Self {
        EntityStore {
            neurons: HashMap::new(),
            synapses: HashMap::new(),
            pre_index: HashMap::new(),
            post_index: HashMap::new(),
            spatial_index: SpatialIndex::new(spatial_cell_size),
            next_neuron_id: 0,
            next_synapse_id: 0,
        }
    }

    /// 分配下一个神经元 ID
    pub fn alloc_neuron_id(&mut self) -> NeuronId {
        let id = NeuronId(self.next_neuron_id);
        self.next_neuron_id += 1;
        id
    }

    /// 分配下一个突触 ID
    pub fn alloc_synapse_id(&mut self) -> SynapseId {
        let id = SynapseId(self.next_synapse_id);
        self.next_synapse_id += 1;
        id
    }

    /// 添加神经元
    pub fn add_neuron(&mut self, neuron: Neuron) {
        let id = neuron.id;
        let pos = neuron.position;
        self.spatial_index.insert(id, &pos);
        self.neurons.insert(id, neuron);
    }

    /// 移除神经元及其所有关联突触
    pub fn remove_neuron(&mut self, id: NeuronId) -> Option<Neuron> {
        if let Some(neuron) = self.neurons.remove(&id) {
            self.spatial_index.remove(id, &neuron.position);

            // 移除所有以该神经元为 pre 的突触
            if let Some(syn_ids) = self.pre_index.remove(&id) {
                for sid in &syn_ids {
                    if let Some(syn) = self.synapses.remove(sid) {
                        // 从 post_index 中移除
                        if let Some(post_syns) = self.post_index.get_mut(&syn.post) {
                            post_syns.retain(|s| s != sid);
                        }
                    }
                }
            }

            // 移除所有以该神经元为 post 的突触
            if let Some(syn_ids) = self.post_index.remove(&id) {
                for sid in &syn_ids {
                    if let Some(syn) = self.synapses.remove(sid) {
                        // 从 pre_index 中移除
                        if let Some(pre_syns) = self.pre_index.get_mut(&syn.pre) {
                            pre_syns.retain(|s| s != sid);
                        }
                    }
                }
            }

            Some(neuron)
        } else {
            None
        }
    }

    /// 添加突触
    ///
    /// `pre` / `post` 的 `had_synaptic_contact` 置为真且不可逆（LAWS §4.4.4）。
    pub fn add_synapse(&mut self, synapse: Synapse) {
        let id = synapse.id;
        let pre = synapse.pre;
        let post = synapse.post;
        self.pre_index.entry(pre).or_default().push(id);
        self.post_index.entry(post).or_default().push(id);
        self.synapses.insert(id, synapse);
        if let Some(n) = self.neurons.get_mut(&pre) {
            n.had_synaptic_contact = true;
        }
        if let Some(n) = self.neurons.get_mut(&post) {
            n.had_synaptic_contact = true;
        }
    }

    /// 移除突触
    pub fn remove_synapse(&mut self, id: SynapseId) -> Option<Synapse> {
        if let Some(synapse) = self.synapses.remove(&id) {
            if let Some(pre_syns) = self.pre_index.get_mut(&synapse.pre) {
                pre_syns.retain(|s| *s != id);
            }
            if let Some(post_syns) = self.post_index.get_mut(&synapse.post) {
                post_syns.retain(|s| *s != id);
            }
            Some(synapse)
        } else {
            None
        }
    }

    /// 获取神经元（不可变引用）
    pub fn get_neuron(&self, id: NeuronId) -> Option<&Neuron> {
        self.neurons.get(&id)
    }

    /// 获取神经元（可变引用）
    pub fn get_neuron_mut(&mut self, id: NeuronId) -> Option<&mut Neuron> {
        self.neurons.get_mut(&id)
    }

    /// 获取突触（不可变引用）
    pub fn get_synapse(&self, id: SynapseId) -> Option<&Synapse> {
        self.synapses.get(&id)
    }

    /// 获取突触（可变引用）
    pub fn get_synapse_mut(&mut self, id: SynapseId) -> Option<&mut Synapse> {
        self.synapses.get_mut(&id)
    }

    /// 获取所有神经元 ID
    pub fn neuron_ids(&self) -> Vec<NeuronId> {
        let mut ids: Vec<NeuronId> = self.neurons.keys().copied().collect();
        ids.sort();
        ids
    }

    /// 获取所有突触 ID
    pub fn synapse_ids(&self) -> Vec<SynapseId> {
        let mut ids: Vec<SynapseId> = self.synapses.keys().copied().collect();
        ids.sort();
        ids
    }

    /// 神经元数量
    pub fn neuron_count(&self) -> usize {
        self.neurons.len()
    }

    /// 突触数量
    pub fn synapse_count(&self) -> usize {
        self.synapses.len()
    }

    /// 获取某神经元作为 pre 的所有突触 ID
    pub fn pre_synapses(&self, neuron_id: NeuronId) -> &[SynapseId] {
        self.pre_index.get(&neuron_id).map_or(&[], |v| v.as_slice())
    }

    /// 获取某神经元作为 post 的所有突触 ID
    pub fn post_synapses(&self, neuron_id: NeuronId) -> &[SynapseId] {
        self.post_index
            .get(&neuron_id)
            .map_or(&[], |v| v.as_slice())
    }

    /// 查找某位置附近 max_distance 内的所有神经元
    pub fn neurons_in_radius(&self, pos: &Vec3, max_distance: f32) -> Vec<NeuronId> {
        let candidates = self.spatial_index.query_radius(pos, max_distance);
        candidates
            .into_iter()
            .filter(|&id| {
                if let Some(n) = self.neurons.get(&id) {
                    n.position.distance(pos) <= max_distance
                } else {
                    false
                }
            })
            .collect()
    }

    /// 检查两个神经元之间是否已有突触连接
    pub fn has_connection(&self, pre: NeuronId, post: NeuronId) -> bool {
        if let Some(syn_ids) = self.pre_index.get(&pre) {
            syn_ids
                .iter()
                .any(|sid| self.synapses.get(sid).map_or(false, |s| s.post == post))
        } else {
            false
        }
    }

    /// 遍历所有神经元（不可变）
    pub fn neurons(&self) -> impl Iterator<Item = &Neuron> {
        self.neurons.values()
    }

    /// 遍历所有突触（不可变）
    pub fn synapses(&self) -> impl Iterator<Item = &Synapse> {
        self.synapses.values()
    }

    /// 遍历所有突触（可变）
    pub fn synapses_mut(&mut self) -> impl Iterator<Item = &mut Synapse> {
        self.synapses.values_mut()
    }
}
