# Brain 软件架构文档

> **本文档是 LAWS.md v2（物理定律）到 Rust 代码的映射蓝图。**
>
> 设计原则：代码结构应当**镜像物理结构**——每个 crate 对应一个物理概念域，
> 每个数据结构对应一个物理实体，每个函数对应一条物理定律。
> 代码中不应出现任何 LAWS.md 中没有对应物的逻辑。
>
> English summary: [docs/en/ARCHITECTURE.md](docs/en/ARCHITECTURE.md)
>
> **本架构已根据 LAWS.md v2 更新，主要变化：**
> - 能量系统：从无条件恢复改为全局池竞争分配（LAWS §2.7.1, §5.4）
> - 新陈代谢：引入能量饥饿凋亡机制（LAWS §4.4.3）
> - 结构可塑性：新增新生期高敏态（LAWS §4.3.1）
> - 场演化：添加热涨落机制（LAWS §2.2.1）
> - 初始条件：完善冷启动演化路径（LAWS §8）

---

## 一、总体架构

### 1.1 Workspace 结构

```
brain/
├── Cargo.toml                  # workspace 根配置
├── LAWS.md                     # 物理定律（设计圣经）
├── CONSTRAINTS.md              # 开发约束（修改准则）
├── VISION.md                   # 愿景、阶段目标与验收标准
├── ARCHITECTURE.md             # 本文档
│
├── crates/
│   ├── brain-core/             # 核心物理引擎（纯计算，零 IO）
│   ├── brain-runner/           # 入口编排：TickStimulus 注入 + tick（无新定律）
│   ├── brain-field/            # 场的离散化与演化
│   ├── brain-entity/           # 神经元与突触的数据结构与局部规则
│   ├── brain-metabolism/       # 代谢系统（能量收支）
│   ├── brain-transducer/       # 转导抽象：Transducer / TickStimulus（无具体感官）
│   ├── brain-transducer-visual/ # 视觉模态实现（LAWS §6.2）
│   ├── brain-effector/          # 输出器官抽象：Effector / TickEffector（LAWS §6.5, §6.6）
│   ├── brain-effector-digit/    # 数字阶段输出器官实现（动力学签名→数字读回）
│   ├── brain-observer/         # 观测接口（只读，不修改宇宙）
│   ├── brain-constants/        # 物理常数定义
│   ├── brain-sim/              # CLI 可执行入口
│   └── brain-viz/              # 可视化可执行入口（同样经 brain-runner）
│
└── tests/
    └── integration/            # 集成测试（物理定律的验证实验）
```

### 1.2 依赖关系图

```mermaid
graph TD
    SIM[brain-sim<br/>可执行入口] --> CORE[brain-core<br/>核心引擎]
    SIM --> RUN[brain-runner<br/>注入+tick 编排]
    SIM --> OBS[brain-observer<br/>观测接口]
    SIM --> TRANS[brain-transducer<br/>转导抽象]
    SIM --> TVIS[brain-transducer-visual<br/>视觉实现]
    SIM --> EFFD[brain-effector-digit<br/>数字输出器官]

    RUN --> CORE
    RUN --> TRANS
    RUN --> EFF[brain-effector<br/>输出抽象]

    VIZ[brain-viz<br/>可视化入口] --> CORE
    VIZ --> RUN
    VIZ --> TVIS

    TVIS --> TRANS
    TVIS --> FIELD

    EFFD --> EFF
    EFFD --> CONST

    CORE --> FIELD[brain-field<br/>场系统]
    CORE --> ENTITY[brain-entity<br/>实体系统]
    CORE --> META[brain-metabolism<br/>代谢系统]

    FIELD --> CONST[brain-constants<br/>物理常数]
    ENTITY --> CONST
    META --> CONST

    TRANS --> FIELD
    TRANS --> CONST

    OBS --> ENTITY
    OBS --> FIELD
    OBS --> META
```

**关键约束**：
- `brain-core` 是纯计算 crate，不依赖任何 IO / 文件系统 / 网络。
- `brain-observer` 只持有不可变引用，保证"观测不改变宇宙"；**`UniverseSnapshot` 仅描述宇宙内部可观测量**，不得混入「当前呈现的是哪个数字」等 harness 专有字段（见 §4.5、§4.6）。
- **`brain-transducer`** 仅为抽象 trait（`Transducer`、`TickStimulus`），**不得**包含具体感官实现；视觉等模态在 **`brain-transducer-visual`** 等并列 crate 中实现。具体实现仍只能通过场注入波动，不能直接操作 `brain-entity`。
- 模拟入口通过 **`TickStimulus`**（§4.5）统一获取每 tick 待注入波动；入口通常依赖某一模态 crate（如 `brain-transducer-visual`）提供具体 `TickStimulus` 类型。

### 1.3 愿景与当前阶段边界

项目的长期目标与阶段划分见 [VISION.md](VISION.md)。

当前架构的工作边界是：

- 长期目标：构建一个可持续演化、可学习、可记忆、可输出的完整人工智能系统
- 当前阶段：先验证系统能否在简单输入下稳定运行，并形成可验证输出
- 因此，现阶段 `brain-observer` 与未来读出边界的职责要严格区分：observer 负责只读评估，不直接等价于系统已经“识别”

此外，统一认知公理（见 [VISION.md](VISION.md) §5.1）在架构层面的约束是：

- 输入必须经 transducer 注入场扰动，不得绕过宇宙直接写入语义结果
- 结果形成应由系统内部动力学收敛完成，不得在读出阶段引入外置认知求解流水线
- 输出边界负责“测量与映射”，不负责“替系统推理”

---

## 二、核心数据结构

### 2.1 空间与坐标（brain-field）

```rust
/// 三维空间坐标
#[derive(Clone, Copy, Debug)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    /// 欧氏距离（LAWS §1.1）
    pub fn distance(&self, other: &Vec3) -> f32;

    /// 投影回球面（坐标超出球面时，LAWS §1.1）
    pub fn clamp_to_sphere(&self, radius: f32) -> Vec3;
}
```

### 2.2 波动（brain-field）

```rust
/// 波动——场的局部扰动在空间中的传播（LAWS §1.5）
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

/// 场类型
pub enum FieldType {
    /// 电场——快速、短程
    Electrical,
    /// 化学场——慢速、长程，索引对应递质类型
    Chemical(usize),
}
```

### 2.3 场（brain-field）

```rust
/// 场的空间离散化表示
///
/// 设计决策：采用自适应八叉树（Octree）离散化球体空间。
/// 理由：
/// - 神经元分布不均匀（活跃区域密集，空旷区域稀疏）
/// - 八叉树天然支持多分辨率：密集区域细分，稀疏区域粗粒度
/// - 扩散算子可在八叉树上高效实现
/// - 球体边界通过叶节点裁剪自然处理
pub struct Field {
    /// 电场值的空间分布
    pub electrical: SpatialGrid,
    /// 各种化学场值的空间分布，索引 = 递质类型
    pub chemical: Vec<SpatialGrid>,
    /// 当前活跃的波动列表
    pub active_waves: Vec<Wave>,
}

/// 空间网格——八叉树实现
/// 每个叶节点存储该区域的场值
pub struct SpatialGrid {
    // 八叉树根节点
    root: OctreeNode,
    // 球体半径
    radius: f32,
}

/// 八叉树节点
enum OctreeNode {
    /// 叶节点：存储该区域的场值
    Leaf {
        center: Vec3,
        half_size: f32,
        value: f32,
    },
    /// 内部节点：8 个子节点
    Internal {
        center: Vec3,
        half_size: f32,
        children: Box<[OctreeNode; 8]>,
    },
}
```

> **替代方案讨论**：
> - **均匀网格**：实现简单，但浪费内存（球体空间中大量网格点在球外）。
> - **粒子法（SPH）**：以神经元位置为采样点，无需独立网格，但扩散算子实现复杂。
> - **八叉树**（选定）：在空间利用率、扩散计算效率、自适应分辨率之间取得平衡。
>
> 初期可先用**均匀网格**快速验证物理定律正确性，后续再迁移到八叉树优化性能。

### 2.4 神经元（brain-entity）

```rust
/// 神经元——宇宙的基本粒子（LAWS §1.3）
pub struct Neuron {
    // ---- 固有属性（诞生时确定，不可变）----
    /// 唯一 ID
    pub id: NeuronId,
    /// 三维坐标（不可移动）
    pub position: Vec3,
    /// 递质类型
    pub transmitter_type: usize,
    /// 极性：true = 兴奋性，false = 抑制性
    pub excitatory: bool,
    /// 诞生时刻
    pub birth_tick: u64,

    // ---- 动态状态 ----
    /// 膜电位
    pub membrane_potential: f32,
    /// 发放阈值
    pub threshold: f32,
    /// 能量 [0, 1]
    pub energy: f32,
    /// 受体敏感度向量（长度 = N_TRANSMITTER_TYPES）
    pub sensitivity: Vec<f32>,
    /// 上次发放时刻（`Option`：未发放为 `None`，与 tick 0 区分）
    pub last_fire_tick: Option<u64>,
    /// 是否曾作为突触端点（不可逆，LAWS §4.4.4）
    pub had_synaptic_contact: bool,
    /// 累计发放次数
    pub total_fires: u64,
    /// 累积刺激压力（驱动分裂）
    pub growth_pressure: f32,
    /// 延寿累积量
    pub longevity_extension: u64,

    // ---- 本 tick 的临时输入缓冲 ----
    /// 来自场的输入电流（每 tick 重置）
    pub field_input: f32,
    /// 来自突触的输入电流（每 tick 重置）
    pub synaptic_input: f32,
    /// 能量饥饿计时器：能量持续低于危急阈值的 tick 数
    pub energy_starvation_ticks: u32,
}

/// 神经元 ID（新类型模式，防止与其他整数混淆）
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NeuronId(pub u64);
```

### 2.5 突触（brain-entity）

```rust
/// 突触——神经元之间的有向力（LAWS §1.4）
pub struct Synapse {
    /// 前突触神经元 ID
    pub pre: NeuronId,
    /// 后突触神经元 ID
    pub post: NeuronId,
    /// 权重 [MIN_WEIGHT, MAX_WEIGHT]
    pub weight: f32,
    /// 传导延迟（tick）
    pub delay: u32,
    /// 递质类型（继承自 pre）
    pub transmitter_type: usize,
    /// 类型：true = 前馈，false = 反馈
    pub feedforward: bool,
    /// 活跃度 [0, 1]
    pub activity: f32,
    /// 是否已巩固
    pub consolidated: bool,
    /// 年龄（tick）
    pub age: u64,
}

/// 突触 ID
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SynapseId(pub u64);
```

### 2.6 延迟投递队列（brain-entity）

```rust
/// 突触信号的延迟投递队列
/// 当 pre 神经元发放时，信号不是立即到达 post，
/// 而是经过 delay tick 后才投递（LAWS §2.5 因果性）
pub struct DeliveryQueue {
    /// 环形缓冲区，索引 = tick % MAX_DELAY
    /// 每个槽位存储该 tick 需要投递的信号列表
    buffer: Vec<Vec<PendingSignal>>,
}

pub struct PendingSignal {
    pub target: NeuronId,
    pub current: f32,  // weight × polarity × type_modulation
}
```

### 2.7 代谢系统（brain-metabolism）

```rust
/// 代谢系统——能量收支的全局账本（LAWS §5）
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
    /// 当前 tick（用于早期生长支持判断）
    pub current_tick: u64,
    /// 神经元的优先级计算缓存，用于能量分配（§2.7.1）
    pub neuron_priorities: HashMap<NeuronId, f32>,
}

pub enum MetabolicState {
    /// 盈余：允许加速生长
    Surplus,
    /// 稳态：基准速率
    Steady,
    /// 赤字：限制生长，加速修剪
    Deficit,
}
```

---

## 三、核心引擎循环

### 3.1 Tick 执行流水线

严格遵循 LAWS §2.1 定义的执行顺序：

```rust
/// brain-core 的核心循环
/// 每个 tick 的 8 个阶段，顺序不可变
pub fn tick(universe: &mut Universe) {
    // 阶段 1：场演化——所有波动向前传播一步，场值更新
    field::evolve(&mut universe.field, universe.current_tick);

    // 阶段 2：场→神经元耦合——每个神经元感受其位置的场值
    coupling::field_to_neurons(&universe.field, &mut universe.neurons);

    // 阶段 3：突触传导——到达的突触信号投递到目标神经元
    synapse::deliver(&mut universe.delivery_queue, &mut universe.neurons);

    // 阶段 3.5：能量分配——从全局池按贡献竞争分配到每个神经元（LAWS §5.4）
    energy::allocate_energy(&mut universe.neurons, &mut universe.metabolism, universe.constants);
   
   // 阶段 4：神经元整合与发放——膜电位整合，超阈值则发放
    let fire_events = neuron::integrate_and_fire(
        &mut universe.neurons,
        &mut universe.field,
        &mut universe.delivery_queue,
        universe.current_tick,
    );

    // 阶段 5：STDP 学习——调整突触权重
    plasticity::stdp(&fire_events, &mut universe.synapses, universe.current_tick);

    // 阶段 6：突触维护——衰减 + 巩固
    synapse::maintain(&mut universe.synapses, universe.current_tick);

    // 阶段 7：受体特化——更新受体敏感度向量
    receptor::specialize(&mut universe.neurons, &universe.synapses, universe.current_tick);

    // 阶段 8：结构可塑性——代谢结算 + 修剪 + 生长 + 分裂 + 凋亡 + 饥饿检测
    structure::structural_plasticity(
        &mut universe.neurons,
        &mut universe.synapses,
        &mut universe.metabolism,
        &mut universe.field,
        &mut universe.rng,
        universe.current_tick,
    );
    // 新生期高敏态更新
    neonate::update_neonate_status(&mut universe.neurons, universe.current_tick);
    // 能量饥饿检测
    energy::detect_starvation(&mut universe.neurons, universe.current_tick, universe.constants);

    universe.current_tick += 1;
}
```

### 3.2 Tick 流水线时序图

```mermaid
sequenceDiagram
    participant F as 场(Field)
    participant N as 神经元(Neurons)
    participant S as 突触(Synapses)
    participant M as 代谢(Metabolism)

    Note over F,M: ═══ Tick 开始 ═══

    rect rgb(230, 245, 255)
        Note over F: 阶段1: 场演化
        F->>F: 波前推进 + 扩散 + 衰减
    end

    rect rgb(255, 245, 230)
        Note over F,N: 阶段2: 场→神经元耦合
        F->>N: 场值 → 输入电流 (I_field)
    end

    rect rgb(255, 230, 230)
        Note over S,N: 阶段3: 突触传导
        S->>N: 延迟信号投递 (I_syn)
    end

    rect rgb(255, 230, 245)
        Note over M,N: 阶段3.5: 能量分配
        M->>N: 计算优先级 → 从池中竞争分配能量
    end

    rect rgb(230, 255, 230)
        Note over N,F: 阶段4: 整合与发放
        N->>N: V(t+1) = V_rest + (V-V_rest)×leak + I_field + I_syn
        N->>F: 发放 → 产生新波动
        N->>S: 发放 → 入队延迟信号
        N->>M: 发放 → 消耗能量
    end

    rect rgb(245, 230, 255)
        Note over S: 阶段5: STDP学习
        S->>S: 根据 pre/post 发放时序调整权重
    end

    rect rgb(255, 255, 230)
        Note over S: 阶段6: 突触维护
        S->>S: 活跃度衰减 + 权重衰减 + 巩固判定
    end

    rect rgb(230, 255, 245)
        Note over N: 阶段7: 受体特化
        N->>N: 更新 sensitivity 向量 + 归一化
    end

    rect rgb(240, 240, 240)
        Note over N,M: 阶段8: 结构可塑性
        M->>M: 代谢结算 (收入-支出-耗散)
        M->>N: 代谢状态门控
        N->>N: 修剪 / 生长 / 分裂 / 凋亡
    end

    Note over F,M: ═══ Tick 结束, current_tick += 1 ═══
```

---

## 四、各 Crate 详细设计

### 4.1 brain-constants

**职责**：定义 LAWS.md 附录中所有物理常数。

```rust
/// 所有物理常数集中定义
/// 对应 LAWS.md 附录：物理常数表
pub struct PhysicsConstants {
    // ---- 空间常数 ----
    pub space_radius: f32,

    // ---- 场常数 ----
    pub n_transmitter_types: usize,
    pub wave_speed_electrical: f32,
    pub wave_speed_chemical: f32,
    pub electrical_decay_rate: f32,
    pub electrical_temporal_decay: f32,
    pub chemical_spatial_decay: f32,
    pub chemical_temporal_decay: f32,
    pub diffusion_rate: f32,
    pub electrical_coupling: f32,
    pub chemical_coupling: f32,
    pub initial_field_noise_amplitude: f32,
    // 场的热涨落常数（LAWS §2.2.1）
    pub field_noise_interval: u64,
    pub field_noise_amplitude: f32,

    // ---- 神经元常数 ----
    pub resting_potential: f32,
    pub default_threshold: f32,
    pub leak_rate: f32,
    pub refractory_period: u32,
    pub threshold_increase: f32,
    pub threshold_decay: f32,
    pub fire_energy_cost: f32,
    pub min_fire_energy: f32,
    pub energy_efficiency_threshold: f32,
    pub energy_critical_threshold: f32,
    pub energy_starvation_ticks: u32,
    pub excitatory_ratio: f32,
    pub max_neuron_age: u64,
    pub fire_longevity_bonus: u64,
    pub max_longevity_extension: u64,

    // ---- 受体特化常数 ----
    pub receptor_learning_rate: f32,
    pub receptor_decay_rate: f32,

    // ---- 突触常数 ----
    pub max_weight: f32,
    pub min_weight: f32,
    pub activity_decay: f32,
    pub activity_boost: f32,
    pub weight_decay_rate: f32,
    pub consolidated_decay_rate: f32,
    pub consolidation_threshold: f32,
    pub deconsolidation_factor: f32,
    pub young_protection_age: u64,
    pub min_delay: u32,
    pub max_delay: u32,
    pub new_synapse_weight: f32,
    pub initial_activity: f32,

    // ---- STDP 常数 ----
    pub a_plus: f32,
    pub a_minus: f32,
    pub stdp_window: u32,

    // ---- 结构常数 ----
    pub prune_interval: u64,
    pub prune_activity_threshold: f32,
    pub weight_protection_threshold: f32,
    pub deficit_prune_probability: f32,
    pub growth_interval: u64,
    pub growth_fire_recency: u64,
    pub growth_max_distance: f32,
    pub max_new_synapses_per_growth: u32,
    pub feedback_ratio: f32,
    pub exploration_growth_probability: f32,
    pub growth_pressure_per_fire: f32,
    pub growth_pressure_decay: f32,
    pub division_threshold: f32,
    pub division_min_energy: f32,
    pub neurogenesis_placement_radius: f32,
    pub neuron_cull_interval: u64,
    pub neuron_young_ticks: u64,
    pub silence_death_threshold: u64,
    pub death_protection_fires: u64,
    pub isolated_silence_threshold: u64,
    pub neonate_sensitive_period: u64,
    pub neonate_growth_multiplier: f32,
    pub neurogenesis_signal_amplitude: f32,

    // ---- 代谢常数 ----
    pub external_power_input: f64,
    pub neuron_cost: f64,
    pub synapse_cost: f64,
    pub fire_cost: f64,
    pub energy_dissipation_rate: f64,
    pub initial_energy_reserve: f64,
    pub surplus_threshold: f64,
    pub reserve_critical: f64,
    pub surplus_growth_multiplier: f32,
    pub deficit_growth_multiplier: f32,
    pub early_growth_ticks: u64,
    pub early_growth_multiplier: f32,
    // 能量分配常数（§2.7.1 + §5.4）
    pub energy_pool_allocation_rate: f64,
    pub base_energy_priority: f32,
    pub fire_priority_weight: f32,
    pub synapse_priority_weight: f32,
    pub synapse_count_priority_weight: f32,
    pub priority_fire_window: u64,
    pub energy_absorption_efficiency: f32,
}
```

**设计要点**：
- 所有常数集中在一个结构体中，通过引用传递给各子系统。
- 支持从配置文件（TOML/JSON）加载，方便实验调参。
- 提供 `PhysicsConstants::default()` 作为基准参数集。

### 4.2 brain-field

**职责**：场的空间离散化、波动传播、场值演化。

#### 核心模块

```
brain-field/src/
├── lib.rs          # 公开 API
├── vec3.rs         # 三维向量
├── wave.rs         # 波动定义与传播
├── grid.rs         # 空间网格（初期均匀网格，后续八叉树）
├── electrical.rs   # 电场演化（LAWS §2.2）
├── chemical.rs     # 化学场演化（LAWS §2.2）
├── noise.rs        # 初始场噪声与热涨落（LAWS §2.2.1, §8）
└── thermal.rs      # 场热涨落注入（LAWS §2.2.1）
```

#### 关键算法

**波前推进**：
```
每个 tick：
  对每个活跃波动 w：
    当前波前半径 = w.speed × (current_tick - w.origin_tick)
    波前影响的网格点：距离 w.origin 在 [r - dr, r + dr] 范围内的点
    对每个受影响的网格点 p：
      衰减后振幅 = w.amplitude × exp(-distance × decay_rate) × w.polarity
      field_value[p] += 衰减后振幅
  
  移除已传播出球体边界的波动
```

**化学场扩散**（离散拉普拉斯算子）：
```
C_k(x, t+1) = C_k(x, t) × temporal_decay
             + diffusion_rate × (邻域均值 - C_k(x, t))
             + 新释放的递质贡献
```

### 4.3 brain-entity

**职责**：神经元与突触的存储、局部规则执行。

#### 核心模块

```
brain-entity/src/
├── lib.rs          # 公开 API
├── neuron.rs       # 神经元数据结构与动力学（LAWS §2.4）
├── synapse.rs      # 突触数据结构与维护（LAWS §1.4, §3.2, §3.3）
├── delivery.rs     # 延迟投递队列（LAWS §2.5）
├── plasticity.rs   # STDP 学习（LAWS §3.1）
├── receptor.rs     # 受体特化（LAWS §3.4）
├── structure.rs    # 结构可塑性：修剪/生长/分裂/凋亡/能量饥饿（LAWS §4）
├── neonate.rs      # 新生期高敏态机制（LAWS §4.3.1）
├── energy.rs       # 能量分配与饥饿检测（LAWS §2.7.1, §4.4.3）
├── storage.rs      # 实体存储与索引
```

#### 能量分配算法（LAWS §2.7.1）

```rust
/// 计算神经元的优先级（能量分配的基础）
pub fn compute_priority(
    neuron: &Neuron,
    synapse_activity: f32,
    synapse_count: usize,
    constants: &PhysicsConstants,
) -> f32 {
    let base = constants.base_energy_priority;
    
    // 近期发放贡献
    let recent_fire_bonus = {
        let recent_fires = neuron.recent_fires(constants.priority_fire_window);
        (recent_fires as f32 / constants.priority_fire_window as f32)
            .min(1.0)
            * constants.fire_priority_weight
    };
    
    // 突触活跃度贡献
    let synaptic_activity_bonus = synapse_activity * constants.synapse_priority_weight;
    
    // 突触数量贡献（对数关系，边际收益递减）
    let synapse_count_bonus = 
        ((1.0 + synapse_count as f32).ln()) * constants.synapse_count_priority_weight;
    
    base + recent_fire_bonus + synaptic_activity_bonus + synapse_count_bonus
}
```

#### 能量分配流程（LAWS §5.4）

```rust
/// 从全局能量池分配能量到各个神经元
pub fn allocate_energy(
    neurons: &mut EntityStore,
    metabolism: &mut Metabolism,
    constants: &PhysicsConstants,
) {
    // 计算可分配预算
    let budget = metabolism.energy_pool * constants.energy_pool_allocation_rate
        + metabolism.income * constants.energy_pool_allocation_rate;
    
    // 计算每个神经元的优先级
    let mut total_priority = 0.0;
    let mut priorities = HashMap::new();
    
    for (id, neuron) in neurons.iter() {
        let synapse_activity = compute_synapse_activity(neurons, id);
        let synapse_count = neurons.synapse_count_for_neuron(id);
        
        let priority = compute_priority(
            neuron,
            synapse_activity,
            synapse_count,
            constants,
        );
        
        priorities.insert(id, priority);
        total_priority += priority;
    }
    
    metabolism.neuron_priorities = priorities;
    
    // 按优先级比例分配
    for (id, priority) in metabolism.neuron_priorities.iter() {
        let share = budget * (priority / total_priority);
        let allocated = share * constants.energy_absorption_efficiency;
        
        if let Some(neuron) = neurons.get_mut(*id) {
            neuron.energy = (neuron.energy + allocated).min(1.0);
        }
    }
    
    // 从能量池扣除实际消耗
    let total_allocated = budget * constants.energy_absorption_efficiency;
    metabolism.energy_pool -= total_allocated / constants.energy_absorption_efficiency;
}
```

#### 神经元分裂算法（LAWS §4.3）

```rust
/// 检查并执行神经元分裂
pub fn check_and_perform_division(
    neuron: &mut Neuron,
    neurons: &mut EntityStore,
    field: &mut Field,
    rng: &mut impl Rng,
    constants: &PhysicsConstants,
) -> Option<NeuronId> {
    // 检查分裂条件
    if neuron.growth_pressure <= constants.division_threshold {
        return None;
    }
    if neuron.energy < constants.division_min_energy {
        return None;
    }
    
    // 分裂过程
    // 1. 在母体附近生成新神经元
    let new_pos = find_placement_position(neuron.position, constants, rng);
    let mut child = create_child_neuron(new_pos, neuron, constants);
    
    // 2. 能量分配：母体能量减半，子体继承一半（LAWS §4.3）
    let half_energy = neuron.energy * 0.5;
    neuron.energy = half_energy;
    child.energy = half_energy;
    
    // 3. 重置母体的分裂压力
    neuron.growth_pressure = 0.0;
    
    // 4. 建立母体→子体突触
    let synapse_id = create_mother_child_synapse(neuron.id, child.id, constants);
    
    // 5. 插入新神经元和突触
    let child_id = neurons.insert(child);
    neurons.insert_synapse(synapse_id);
    
    // 6. 新神经元出生时产生化学场脉冲（类似"出生信号"）
    field.inject_wave(Wave {
        origin: new_pos,
        origin_tick: neurons.current_tick(),
        amplitude: constants.neurogenesis_signal_amplitude,
        field_type: FieldType::Chemical(neuron.transmitter_type),
        speed: constants.wave_speed_chemical,
        polarity: 1.0,
    });
    
    Some(child_id)
}
```

#### 新生期高敏态机制（LAWS §4.3.1）

```rust
/// 更新新生神经元的高敏态状态
pub fn update_neonate_status(neurons: &mut EntityStore, constants: &PhysicsConstants, current_tick: u64) {
    for (id, neuron) in neurons.iter_mut() {
        let age = current_tick - neuron.birth_tick;
        neuron.is_neonate = age < constants.neonate_sensitive_period;
    }
}

/// 在突触生长中考虑新生期高敏态
pub fn can_grow_synapse_to_neonate(
    pre_neuron: &Neuron,
    post_neuron: &Neuron,
    constants: &PhysicsConstants,
    rng: &mut impl Rng,
) -> bool {
    // 新生神经元被视为"等效活跃"，更容易成为连接目标
    if post_neuron.is_neonate {
        // 探索性生长概率提升
        let exploration_prob = constants.exploration_growth_probability
            * constants.neonate_growth_multiplier;
        return rng.gen_bool(exploration_prob as f64);
    }
    false
}
```

#### 能量饥饿凋亡（LAWS §4.4.3）

```rust
/// 检测并执行能量饥饿凋亡
pub fn detect_starvation(
    neurons: &mut EntityStore,
    current_tick: u64,
    constants: &PhysicsConstants,
) -> Vec<NeuronId> {
    let mut to_remove = Vec::new();
    
    for (id, neuron) in neurons.iter() {
        // 跳过幼体
        let age = current_tick - neuron.birth_tick;
        if age < constants.neuron_young_ticks {
            continue;
        }
        
        // 检查能量饥饿条件
        if neuron.energy < constants.energy_critical_threshold {
            neuron.energy_starvation_ticks += 1;
            
            if neuron.energy_starvation_ticks >= constants.energy_starvation_ticks {
                to_remove.push(*id);
                
                // 死亡信号：在位置释放化学场脉冲
                // （由调用方处理场注入）
            }
        } else {
            // 能量恢复，重置饥饿计时器
            neuron.energy_starvation_ticks = 0;
        }
    }
    
    to_remove
}
```

#### 存储策略

```rust
/// 宇宙中所有实体的存储
pub struct EntityStore {
    /// 神经元存储：ID → Neuron
    /// 使用 SlotMap 实现 O(1) 插入/删除/查找
    neurons: SlotMap<NeuronId, Neuron>,

    /// 突触存储：ID → Synapse
    synapses: SlotMap<SynapseId, Synapse>,

    /// 空间索引：用于快速查找某位置附近的神经元
    /// 使用 R-tree 或网格哈希实现
    spatial_index: SpatialIndex,

    /// 前突触索引：NeuronId → Vec<SynapseId>
    /// 某神经元作为 pre 的所有突触
    pre_index: HashMap<NeuronId, Vec<SynapseId>>,

    /// 后突触索引：NeuronId → Vec<SynapseId>
    /// 某神经元作为 post 的所有突触
    post_index: HashMap<NeuronId, Vec<SynapseId>>,
}
```

**空间索引**的选择：
- **网格哈希**（Grid Hash）：将空间划分为固定大小的格子，每个格子存储其中的神经元列表。查询邻域时只需检查相邻格子。
  - 优点：实现简单，O(1) 查询。
  - 缺点：神经元分布不均时效率下降。
- **R-tree**：自适应空间索引。
  - 优点：对不均匀分布更友好。
  - 缺点：实现复杂，插入/删除有额外开销。
- **推荐**：初期使用网格哈希，后续按需切换。

### 4.4 brain-metabolism

**职责**：能量收支计算、代谢状态判定。

#### 核心模块

```
brain-metabolism/src/
├── lib.rs          # 公开 API
├── accounting.rs   # 能量收支计算（LAWS §5.1）
├── state.rs        # 代谢状态判定（LAWS §5.2）
├── allocation.rs   # 能量分配（LAWS §5.4）
└── early_growth.rs # 早期生长支持（LAWS §5.3）
```

#### 每 tick 结算流程

```rust
pub fn settle(
    metabolism: &mut Metabolism,
    neuron_count: usize,
    synapse_count: usize,
    fire_count: usize,
    constants: &PhysicsConstants,
) {
    // 收入
    metabolism.income = constants.external_power_input;

    // 支出
    metabolism.expenditure =
        neuron_count as f64 * constants.neuron_cost
        + synapse_count as f64 * constants.synapse_cost
        + fire_count as f64 * constants.fire_cost;

    // 耗散
    metabolism.dissipation =
        metabolism.energy_pool * (1.0 - constants.energy_dissipation_rate);

    // 更新储备
    metabolism.energy_pool += metabolism.income - metabolism.expenditure;
    metabolism.energy_pool -= metabolism.dissipation;
    metabolism.energy_pool = metabolism.energy_pool.max(0.0);

    // 判定状态（考虑早期生长支持）
    let net = metabolism.income - metabolism.expenditure - metabolism.dissipation;
    if metabolism.current_tick < constants.early_growth_ticks {
        // 早期生长支持窗口内，总是允许生长（LAWS §5.3）
        metabolism.state = MetabolicState::Surplus;
    } else {
        metabolism.state = if net > constants.surplus_threshold {
            MetabolicState::Surplus
        } else if net < -constants.surplus_threshold
            || metabolism.energy_pool < constants.reserve_critical
        {
            MetabolicState::Deficit
        } else {
            MetabolicState::Steady
        };
    }
    
    metabolism.current_tick += 1;
}
```

### 4.5 brain-transducer（抽象）

**职责**：仅定义边界律下的**类型与 trait**（LAWS §6.1），**不包含**任何具体感官（视觉、听觉等）实现。

| 类型               | 含义                                                         | 对应定律 |
| ------------------ | ------------------------------------------------------------ | -------- |
| **`Transducer`**   | 关联类型 `Input`：把**某一模态的一帧**输入映射为 `Vec<Wave>` | §6.1     |
| **`TickStimulus`** | 模拟入口统一边界：按 tick 产出 `StimulusEmit`                | §6.1     |
| **`StimulusEmit`** | `waves` + 可选 `observe_note`（非物理）                      | §6.1     |
| **`NullStimulus`** | 无外部刺激的 `TickStimulus`（对照；与模态无关）              | §6.1     |

```rust
pub trait Transducer {
    type Input;
    fn transduce(
        &self,
        input: &Self::Input,
        origin_tick: u64,
        constants: &PhysicsConstants,
    ) -> Vec<Wave>;
}

pub trait TickStimulus {
    fn emit_for_tick(&mut self, tick: u64, constants: &PhysicsConstants) -> StimulusEmit;
}
```

**规范**：与先前相同——只经 `inject_wave` 入场；`origin_tick == Universe::current_tick`；`observe_note` 不进 `UniverseSnapshot`；新模态用**新 crate** `brain-transducer-<modality>` 实现 `Transducer` / `TickStimulus`，勿在本 crate 堆枚举或具体结构体。

```
brain-transducer/src/
├── lib.rs           # Transducer trait
└── tick_stimulus.rs # TickStimulus、StimulusEmit、NullStimulus
```

#### 4.5.1 brain-transducer-visual（视觉模态）

**职责**：LAWS §6.2 的视觉通路——灰度帧 → 感受野网格 → 电场 / 化学场波动。

```
brain-transducer-visual/src/
├── lib.rs
├── visual_transducer.rs  # VisualInput、VisualTransducer、impl Transducer
├── digit_patterns.rs     # 5×5 数字图样、像素扰动（初始条件）
└── digit_stimulus.rs     # DigitCyclingVisualStimulus、DigitVisualStimulusConfig
```

- **`VisualInput`**：`width`、`height`、行优先 `pixels`（luma ∈ [0,1]）。
- **`VisualTransducer`**：`impl Transducer<Input = VisualInput>`；`luma → (2×luma-1)×VISUAL_CURRENT_SCALE`。
- **`DigitCyclingVisualStimulus`**：`impl TickStimulus`，内部使用 `VisualTransducer` + `digit_luma_row_major` + 可选 **`perturb_pixels_additive_uniform`**。

依赖：`brain-transducer` → `brain-field`、`brain-constants`。未来 **`brain-transducer-audio`** 等应与之并列，共同依赖抽象 crate。

### 4.6 brain-observer

**职责**：只读观测接口，不修改宇宙状态（LAWS §6.3）。

**规范**：`UniverseSnapshot` **只包含**从 `Universe` / 场 / 代谢可直接汇总的量。实验 harness 的说明（例如「当前显示的数字」）应留在 **`brain-sim` / `brain-viz`** 与 `StimulusEmit::observe_note`（经 `brain_runner::advance_universe` 返回的 `UniverseStepMeta`）侧，避免观测类型被特定实验污染。

```rust
/// 宇宙快照——某一时刻的完整状态（只读）
pub struct UniverseSnapshot {
    pub tick: u64,
    pub neuron_count: usize,
    pub synapse_count: usize,
    pub energy_pool: f64,
    pub metabolic_state: MetabolicState,
    pub net_flux: f64,
    pub active_waves: usize,
    pub fire_count: usize,
}

pub trait Observer {
    fn observe(&mut self, snapshot: &UniverseSnapshot);
}
```

**可实现的观测器**：
- `StdoutObserver`：按间隔打印快照关键指标
- （计划中）`CsvObserver`、`FieldVisualizer`、`NetworkGraphObserver` 等

**入口层打印**：若需在终端同时显示「刺激说明」，在 `brain-sim` 内使用独立辅助类型（例如 `StdoutWithStimulusNote`），在调用 `Observer` 或并行打印时传入 `observe_note`，**不**扩展 `UniverseSnapshot`。

### 4.7 brain-core

**职责**：组装各子系统，实现 tick 循环。

```rust
/// 宇宙——包含所有物理实体和规则
pub struct Universe {
    /// 物理常数
    pub constants: PhysicsConstants,
    /// 场系统
    pub field: Field,
    /// 实体存储（神经元 + 突触）
    pub entities: EntityStore,
    /// 延迟投递队列
    pub delivery_queue: DeliveryQueue,
    /// 代谢系统
    pub metabolism: Metabolism,
    /// 确定性随机数生成器（LAWS §9.3）
    pub rng: ChaCha8Rng,
    /// 当前 tick
    pub current_tick: u64,
}

impl Universe {
    pub fn new(constants: PhysicsConstants, seed: u64) -> Self;
    pub fn tick(&mut self);
    /// 只读统计，供入口组装 `UniverseSnapshot`（本 crate 不依赖 brain-observer）
    pub fn stats(&self) -> UniverseStats;
    pub fn reset_fire_counter(&mut self);
}
```

### 4.8 brain-runner

**职责**：把「每步先注入外部波动、再 `Universe::tick`」固化为**唯一推荐编排**（LAWS §6.1 + §2.1），避免各入口重复手写四行逻辑。不引入新物理。

```rust
pub fn advance_universe(
    universe: &mut Universe,
    stimulus: &mut impl TickStimulus,
) -> UniverseStepMeta { /* observe_note 供 HUD / 日志 */ }
```

依赖：`brain-core`、`brain-transducer`。入口若使用视觉刺激，另依赖 **`brain-transducer-visual`**（或他模态 crate），与 `brain-sim` / `brain-viz` 共用 `advance_universe` 编排。

### 4.9 brain-sim

**职责**：可执行入口，组装宇宙 + **`brain_runner::advance_universe`** + 观测。

**主循环**：对每个目标 tick 调用 `advance_universe(&mut universe, &mut stimulus)`，再用 `universe.stats()` 填 `UniverseSnapshot`；刺激说明来自返回的 `UniverseStepMeta::observe_note`，在 bin 层打印（如 `stimulus_stdout.rs`）。

```rust
for _ in 0..total_ticks {
    let meta = advance_universe(&mut universe, &mut stimulus);
    let stats = universe.stats();
    let snapshot = UniverseSnapshot { /* 仅宇宙量 */ };
    // 打印 snapshot + meta.observe_note
}
```

---

## 五、关键设计决策

### 5.1 ECS vs 面向对象

| 方案                               | 优点                                  | 缺点                       |
| ---------------------------------- | ------------------------------------- | -------------------------- |
| **ECS（Entity-Component-System）** | 缓存友好、批量处理高效、组件可组合    | 概念映射不直观、过度工程化 |
| **面向对象（Struct + Method）**    | 与 LAWS.md 概念一一对应、代码可读性强 | 大规模时缓存不友好         |
| **SoA（Structure of Arrays）**     | 极致缓存友好、SIMD 友好               | 代码可读性差、索引管理复杂 |

**选择**：**面向对象 + 局部 SoA 优化**。

理由：
1. 代码结构应镜像物理结构（CONSTRAINTS.md 的核心要求）。
2. 初期规模不大（从 1 个神经元开始），性能不是首要瓶颈。
3. 在热点路径（如场演化、膜电位更新）可局部使用 SoA 布局优化。

### 5.2 并发策略

```mermaid
graph LR
    subgraph "Tick 内部（顺序执行）"
        A[阶段1: 场演化] --> B[阶段2: 耦合]
        B --> C[阶段3: 突触传导]
        C --> D[阶段4: 整合发放]
        D --> E[阶段5: STDP]
        E --> F[阶段6: 突触维护]
        F --> G[阶段7: 受体特化]
        G --> H[阶段8: 结构可塑性]
    end

    subgraph "阶段内部（可并行）"
        B1[神经元 0..N/4] -.-> B2[神经元 N/4..N/2]
        B2 -.-> B3[神经元 N/2..3N/4]
        B3 -.-> B4[神经元 3N/4..N]
    end
```

**策略**：
- **Tick 间**：严格顺序（物理因果性要求）。
- **阶段间**：严格顺序（LAWS §2.1 定义的不可变顺序）。
- **阶段内**：可并行。使用 `rayon` 对神经元/突触进行数据并行：
  - 阶段 2（耦合）：每个神经元独立读取场值，天然并行。
  - 阶段 4（整合）：每个神经元独立计算膜电位，发放事件收集后统一处理。
  - 阶段 5（STDP）：每条突触独立更新权重。
  - 阶段 6（维护）：每条突触独立衰减。
  - 阶段 7（受体）：每个神经元独立更新。

### 5.3 内存管理

- **SlotMap**：用于神经元和突触的存储，支持 O(1) 插入/删除，无碎片化。
- **Arena 分配**：波动列表使用 arena 分配器，每 tick 批量回收。
- **预分配**：延迟投递队列预分配 `MAX_DELAY` 个槽位，避免运行时分配。

### 5.4 可复现性保证（LAWS §9.3）

```rust
/// 所有随机决策通过同一个确定性 RNG
/// 给定相同的 seed + 相同的输入序列 → 完全相同的演化轨迹
pub struct Universe {
    pub rng: StdRng,  // 确定性 PRNG，由 seed 初始化
    // ...
}
```

- 禁止使用 `thread_rng()` 或任何非确定性随机源。
- 并行化时使用 `rng.clone()` + 分区种子，保证确定性。
- 浮点运算使用 `#[cfg(target_feature = "...")]` 控制精度一致性。

---

## 六、性能考量与优化路径

### 6.1 性能瓶颈预测

| 瓶颈                 | 原因                               | 优化方向                         |
| -------------------- | ---------------------------------- | -------------------------------- |
| 场演化（波前推进）   | 每个波动需扫描其波前上的所有网格点 | 八叉树加速、波前稀疏表示         |
| 场→神经元耦合        | 每个神经元需查询其位置的场值       | 空间局部性优化、缓存预取         |
| 突触生长（邻域搜索） | 需查找空间邻域内的活跃神经元       | 空间索引（网格哈希 / R-tree）    |
| 大规模突触 STDP      | 每条突触需检查 pre/post 发放时序   | 仅对本 tick 有发放事件的突触执行 |

### 6.2 分阶段优化策略

```
Phase 1（正确性优先）：
  - 均匀网格 + 暴力搜索
  - 单线程顺序执行
  - 验证所有物理定律的正确实现

Phase 2（基础优化）：
  - 引入 rayon 数据并行
  - 空间索引（网格哈希）
  - 仅对活跃突触执行 STDP

Phase 3（高级优化）：
  - 八叉树场表示
  - SoA 布局热点路径
  - SIMD 向量化膜电位更新
  - GPU 加速场演化（wgpu compute shader）
```

---

## 七、测试策略

### 7.1 单元测试（物理定律验证）

每条物理定律对应一组单元测试：

| 测试                           | 验证的定律                            |
| ------------------------------ | ------------------------------------- |
| `test_wave_propagation_speed`  | 波动以指定速度传播（§1.2）            |
| `test_wave_amplitude_decay`    | 振幅随距离指数衰减（§1.2.1）          |
| `test_field_superposition`     | 多个波动线性叠加（§1.2.3）            |
| `test_lif_resting_state`       | 无输入时膜电位趋向静息值（§2.4）      |
| `test_lif_fire_and_reset`      | 超阈值发放后重置（§2.4）              |
| `test_refractory_period`       | 不应期内不发放（§2.4）                |
| `test_stdp_ltp`                | pre 先 post 后 → 权重增加（§3.1）     |
| `test_stdp_ltd`                | post 先 pre 后 → 权重减少（§3.1）     |
| `test_synapse_consolidation`   | 权重超阈值自动巩固（§3.3）            |
| `test_receptor_specialization` | 反复同种递质 → 敏感度上升（§3.4）     |
| `test_receptor_normalization`  | 敏感度总和始终为 1（§7.4）            |
| `test_energy_conservation`     | 收入 - 支出 - 耗散 = 储备变化（§5.1） |
| `test_cold_start_bootstrap`    | 从 1 个神经元能启动演化（§8）         |
| `test_deterministic_replay`    | 相同种子 → 相同轨迹（§9.3）           |

### 7.2 集成测试（涌现行为验证）

| 测试                         | 验证的涌现行为                |
| ---------------------------- | ----------------------------- |
| `test_network_growth`        | 从 1 个神经元能自发生长出网络 |
| `test_metabolic_equilibrium` | 系统最终达到代谢稳态          |
| `test_stimulus_response`     | 外部刺激能引起神经元响应      |
| `test_pruning_under_deficit` | 代谢赤字时网络收缩            |
| `test_silence_death`         | 长期沉默的神经元被清除        |

### 7.3 不变量断言

在每个 tick 结束后可选地检查以下不变量：

```rust
#[cfg(debug_assertions)]
fn assert_invariants(universe: &Universe) {
    // 所有神经元位置在球体内
    for neuron in universe.entities.neurons() {
        assert!(neuron.position.length() <= universe.constants.space_radius);
    }

    // 受体敏感度总和 ≈ 1.0
    for neuron in universe.entities.neurons() {
        let sum: f32 = neuron.sensitivity.iter().sum();
        assert!((sum - 1.0).abs() < 1e-5);
    }

    // 突触权重在合法范围内
    for synapse in universe.entities.synapses() {
        assert!(synapse.weight >= universe.constants.min_weight);
        assert!(synapse.weight <= universe.constants.max_weight);
    }

    // 能量池非负
    assert!(universe.metabolism.energy_pool >= 0.0);
}
```

---

## 八、外部依赖

| 依赖                   | 用途                        | 必要性             |
| ---------------------- | --------------------------- | ------------------ |
| `rand` + `rand_chacha` | 确定性随机数生成            | 必须               |
| `slotmap`              | 高效实体存储（O(1) 增删查） | 推荐               |
| `rayon`                | 数据并行（阶段内并行）      | Phase 2            |
| `serde` + `toml`       | 物理常数配置文件序列化      | 推荐               |
| `nalgebra` 或手写      | 三维向量运算                | 可选（手写更轻量） |
| `tracing`              | 结构化日志                  | 推荐               |

---

## 九、文件命名与代码规范

### 9.1 命名映射

| LAWS.md 概念            | Rust 类型/模块                                 | 文件                                               |
| ----------------------- | ---------------------------------------------- | -------------------------------------------------- |
| 空间                    | `Vec3`, `SpatialGrid`                          | `brain-field/src/vec3.rs`, `grid.rs`               |
| 电场                    | `Field::electrical`                            | `brain-field/src/electrical.rs`                    |
| 化学场                  | `Field::chemical`                              | `brain-field/src/chemical.rs`                      |
| 波动                    | `Wave`                                         | `brain-field/src/wave.rs`                          |
| 神经元                  | `Neuron`                                       | `brain-entity/src/neuron.rs`                       |
| 突触                    | `Synapse`                                      | `brain-entity/src/synapse.rs`                      |
| STDP                    | `plasticity::stdp()`                           | `brain-entity/src/plasticity.rs`                   |
| 受体特化                | `receptor::specialize()`                       | `brain-entity/src/receptor.rs`                     |
| 修剪/生长/分裂/凋亡     | `structure::*`                                 | `brain-entity/src/structure.rs`                    |
| 代谢                    | `Metabolism`                                   | `brain-metabolism/src/`                            |
| 转导器抽象（帧→波）     | `Transducer` trait                             | `brain-transducer/src/lib.rs`                      |
| 外部刺激抽象（tick→波） | `TickStimulus`、`StimulusEmit`、`NullStimulus` | `brain-transducer/src/tick_stimulus.rs`            |
| 视觉转导（§6.2）        | `VisualTransducer`、`VisualInput`              | `brain-transducer-visual/src/visual_transducer.rs` |
| 数字图样视觉刺激        | `DigitCyclingVisualStimulus`                   | `brain-transducer-visual/src/digit_stimulus.rs`    |
| 观测                    | `Observer` trait、`UniverseSnapshot`           | `brain-observer/src/`                              |
| 物理常数                | `PhysicsConstants`                             | `brain-constants/src/`                             |
| 宇宙                    | `Universe`                                     | `brain-core/src/`                                  |
| 入口编排                | `advance_universe`                             | `brain-runner/src/lib.rs`                          |

### 9.2 注释规范

每个函数/结构体的文档注释必须引用其对应的 LAWS.md 章节：

```rust
/// 膜电位泄漏整合发放（LAWS §2.4）
///
/// V(t+1) = V_rest + (V(t) - V_rest) × LEAK_RATE + I_field(t) + I_syn(t)
pub fn integrate(neuron: &mut Neuron, constants: &PhysicsConstants) {
    // ...
}
```

---

## 十、初始演化路径（实现验证里程碑）

以下是从初始条件（1个神经元、零突触、混沌场）到自组织网络的预期演化路径，作为实现正确性的验证里程碑（LAWS §8）：

```mermaid
graph TD
    M1["里程碑 1：场初始噪声传播<br/>原始混沌（场噪声） → 场值变化 → 波动传播"]
    M2["里程碑 2：第一个神经元启动<br/>场噪声 → 膜电位变化 → 首次发放 → 产生新波动"]
    M3["里程碑 3：自激循环<br/>发放产生波动 → 波动反射/叠加 → 再次刺激 → 反复发放"]
    M4["里程碑 4：分裂与生长<br/>反复发放 → pressure 累积 → 分裂出第二个神经元 → 生长突触"]
    M5["里程碑 5：STDP 学习<br/>突触权重因时序关系而增强/削弱"]
    M6["里程碑 6：能量竞争与平衡<br/>全局能量池竞争分配 → 代谢收支稳态 → 涌现承载力"]
    M7["里程碑 7：新生期高敏态<br/>新神经元更容易建立连接 → 网络快速发育"]
    M8["里程碑 8：受体特化<br/>反复接收某种递质 → 受体敏感度上升 → 归一化约束"]
    M9["里程碑 9：外部刺激响应<br/>转导器输入 → 场波动 → 网络产生可观测响应模式"]
    M10["里程碑 10：结构稳态<br/>生长/分裂 vs 修剪/凋亡 → 动态平衡"]

    M1 --> M2 --> M3 --> M4 --> M5 --> M6 --> M7 --> M8 --> M9 --> M10
```

每个里程碑对应一组集成测试，通过即表示该阶段的物理定律实现正确。

---

## 一句话总结

> **代码结构镜像物理结构：8 个 crate 对应 8 个物理概念域，1 个 tick 函数对应 8 个物理阶段，每行代码都能在 LAWS.md 中找到对应的物理定律——代码即定律，定律即代码。**
