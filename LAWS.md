# 天道规则：本宇宙的物理定律（v2）

> **本文档是这个神经宇宙中所有实体共同遵守的底层生成律。**
>
> 与 v1 的根本区别：**波动是一等公民**。一切变化——无论外部刺激还是内部活动——都是场的变化，场的变化以波的形式在空间中传播，波到达某个位置时自然地影响那里的实体。没有点对点的精确注入，没有全局调度器，只有场、波、和局部规则。
>
> 这些规则具备四个特征：**普适性**（对所有同类实体一视同仁）、**简洁性**（可用一句话描述物理含义）、**涌现性**（不预设结果）、**局部性**（实体只依赖自身状态与局部场信息做决策）。
>
> 对照阅读：`CONSTRAINTS.md`（修改准则）。
>
> English summary: [docs/en/LAWS.md](docs/en/LAWS.md)

---

## 一、存在律（What Exists）

### 1.1 空间

> **宇宙是一个有限的三维球体，空间中充满场。**

- 空间为半径 `SPACE_RADIUS` 的球体，坐标超出球面时投影回球面。
- 空间是连续的（浮点坐标），不是离散网格。
- 距离采用欧氏度量：`d = √(Δx² + Δy² + Δz²)`。
- **空间不是空的**——它充满了多种场（见 1.2），场是信息传递的介质。

### 1.2 场（Field）

> **场是弥漫在整个空间中的连续量，是波动的载体，是信息传递的介质。**

空间中同时存在多种场，每种场是一个独立的标量场：

#### 1.2.1 电场（Electrical Field）

- 神经元发放时，在其位置产生一个电场脉冲。
- 电场脉冲以波的形式向外传播（有限速度 `WAVE_SPEED_ELECTRICAL`）。
- 波的振幅随传播距离衰减：`amplitude(r) = A₀ / (1 + r) × exp(-r × ELECTRICAL_DECAY_RATE)`。
  - `1/(1+r)` 项：三维空间中的几何扩散（球面波振幅 ∝ 1/r），加 1 避免原点奇异。
  - `exp(-r×α)` 项：介质吸收（Beer-Lambert 类衰减）。
- 电场波是**快速的、短程的**——传播速度快，但衰减也快。
- 电场波直接影响路径上神经元的膜电位。

#### 1.2.2 化学场（Chemical Field）

- 存在 `N_TRANSMITTER_TYPES` 种化学场，每种对应一种神经递质类型。
- 神经元发放时，在其位置向场中释放其对应类型的递质。
- 化学场以**扩散**方式传播（比电场慢得多），速度 `WAVE_SPEED_CHEMICAL`。
- 化学场的衰减更慢：`concentration(r, t) = C₀ / (1 + r) × exp(-r × CHEMICAL_SPATIAL_DECAY) × exp(-t × CHEMICAL_TEMPORAL_DECAY)`。
- 化学场是**慢速的、长程的**——传播慢，但影响范围更广、持续时间更长。
- 化学场影响神经元的受体状态、生长倾向、存活条件。

#### 1.2.3 场的叠加

- 同一位置、同一时刻的多个波动**线性叠加**。
- 这自然产生干涉（增强/抵消）、共振等现象。
- 不同类型的场之间互不干扰，各自独立演化。

### 1.3 神经元（粒子）

> **神经元是这个宇宙的基本粒子——有身份、有位置、有内部状态、有生死、有偏好。**

每个神经元携带以下**固有属性**：
- **身份**：唯一 ID，不可变。
- **位置**：三维坐标 `(x, y, z)`，诞生时确定，不可移动。
- **递质类型**：`transmitter_type ∈ [0, N_TRANSMITTER_TYPES)`，诞生时确定，不可变。决定了该神经元发放时释放哪种递质到化学场中。
- **极性**：兴奋性（概率 `EXCITATORY_RATIO`）或抑制性，诞生时确定，不可变。
- **诞生时刻**：`birth_tick`，用于幼体保护和自然衰老。

每个神经元携带以下**动态状态**：
- **膜电位**：实数，静息值 `RESTING_POTENTIAL`，受泄漏、场输入、突触输入、发放重置影响。
- **发放阈值**：实数，静息值 `DEFAULT_THRESHOLD`，发放后升高，静默时缓慢回落。
- **能量**：`[0, 1]`，发放消耗，从全局能量池竞争获取恢复（见 §2.7、§5.4）。
- **受体敏感度向量**：`sensitivity[N_TRANSMITTER_TYPES]`，每个分量表示对该递质类型的响应增益。初始时所有分量相等（`1.0 / N_TRANSMITTER_TYPES`）。随使用经历竞争性特化。
- **发放历史**：`last_fire_tick`（未发放过则为空，与 tick 0 区分）、`total_fires`。
- **累积刺激压力**：`growth_pressure`，持续高刺激时累积，驱动细胞分裂。

### 1.4 突触（力）

> **突触是神经元之间的有向力——携带权重、延迟、递质类型，有生有死。突触是波的"导管"，增强定向传播。**

每条突触携带以下属性：
- **方向**：从 `pre`（前）到 `post`（后），单向。
- **权重**：`[MIN_WEIGHT, MAX_WEIGHT]`，决定传导效率。
- **延迟**：`[MIN_DELAY, MAX_DELAY]` tick，与空间距离正相关：`delay = ⌊dist / SPACE_RADIUS × (MAX_DELAY - MIN_DELAY)⌋ + MIN_DELAY`。
- **递质类型**：继承自 `pre` 神经元的 `transmitter_type`，不可变。
- **类型**：前馈或反馈，诞生时随机决定（反馈概率 `FEEDBACK_RATIO`）。
- **活跃度**：`[0, 1]`，使用时增加，每 tick 衰减。
- **巩固状态**：权重超过 `CONSOLIDATION_THRESHOLD` 自动巩固，跌破 `CONSOLIDATION_THRESHOLD × DECONSOLIDATION_FACTOR` 解除巩固。
- **年龄**：每 tick +1，幼体（< `YOUNG_PROTECTION_AGE` tick）受保护。

**突触与场的关系**：
- 无突触时：波动仍通过场传播到附近神经元，但衰减快、影响弱。
- 有突触时：突触像"光纤"一样将信号从 pre 定向传导到 post，损耗更小。
- 突触**不创造**信号，它**放大和定向**场中已有的信号。

### 1.5 波动（信使）

> **波动是场的局部扰动在空间中的传播——它是这个宇宙中信息传递的唯一形式。**

波动的属性：
- **源位置**：`(x, y, z)`，波动产生的位置。
- **产生时刻**：`origin_tick`。
- **振幅**：初始强度，随传播距离衰减。
- **场类型**：属于哪种场（电场 / 某种化学场）。
- **传播速度**：由场类型决定。
- **极性**：正（兴奋）或负（抑制），由源神经元的极性决定。

波动在途中不可修改。波前到达某个位置时，该位置的场值发生变化，进而影响该位置附近的神经元。

---

## 二、动力学律（How Things Move）

### 2.1 时钟

> **宇宙以离散的 tick 为最小时间单位，所有过程在 tick 内同步推进。**

每个 tick 的执行顺序（不可变）：
1. **场演化** → 所有波动向前传播一步，场值更新（扩散 + 衰减）
2. **场→神经元耦合** → 每个神经元感受其位置的场值，转化为输入电流
3. **场吸收** → 神经元耦合场时衰减该处场值（物质吸收场能量）
4. **突触传导** → 到达的突触信号投递到目标神经元
5. **能量分配** → 全局能量池按优先级分配给各神经元（§2.7）
6. **神经元整合与发放** → 膜电位整合，超阈值则发放，产生新波动
7. **STDP 学习** → 调整突触权重
8. **突触维护** → 衰减 + 巩固
9. **受体特化** → 更新受体敏感度向量
10. **突触缩放** → 乘性归一化总输入权重（§3.5）
11. **结构可塑性** → 修剪 + 生长 + 分裂 + 凋亡

### 2.2 场的演化

> **场值在每个 tick 中扩散、衰减、并接收新的扰动。**

#### 电场演化
```
E(x, t+1) = E(x, t) × ELECTRICAL_TEMPORAL_DECAY
           + Σ [来自所有波前到达 x 的电场波动的贡献]
```

#### 化学场演化
```
C_k(x, t+1) = C_k(x, t) × CHEMICAL_TEMPORAL_DECAY
             + diffusion_from_neighbors(C_k, x)
             + Σ [来自所有在 x 处释放第 k 种递质的贡献]
```

- 扩散采用离散拉普拉斯算子近似：`diffusion = DIFFUSION_RATE × (邻域均值 - 当前值)`。
- 波前推进：每个 tick，波前向外扩展 `WAVE_SPEED × 1 tick` 的距离。

### 2.2.1 场的热涨落

> **有限温度的场不是完美安静的——它始终存在微小的随机涨落，这是自发活动的物理基础。**

- 每 `FIELD_NOISE_INTERVAL` tick，在空间中随机位置注入一个低幅度的电场波动。
- 波动振幅：`FIELD_NOISE_AMPLITUDE`（远小于初始噪声，仅为微弱涨落）。
- 波动极性：随机正或负（与初始噪声不同，热涨落是对称的）。
- 物理含义：这是统计力学中的热涨落——任何有限温度的系统都有随机扰动。
- 效果：大部分时候不足以让神经元发放（低于阈值），但偶尔的涨落可以推动接近阈值的神经元发放，维持系统的自发活动（静息态活动）。
- 这保证了 §9.4 的承诺："无外部刺激但功率不断时，系统仍有内部活动"。

### 2.3 场→神经元耦合

> **神经元感受其所在位置的场值，场值通过受体敏感度向量转化为输入电流。**

```
I_field(neuron) = E(pos) × ELECTRICAL_COUPLING
               + Σ_k [ C_k(pos) × sensitivity[k] × CHEMICAL_COUPLING ]
```

- 电场对所有神经元的耦合系数相同（`ELECTRICAL_COUPLING`）。
- 化学场的耦合受该神经元的受体敏感度调制——敏感度高的递质类型，耦合更强。
- 这是"反复同种刺激 → 更容易接收"的物理基础。

### 2.3.1 场吸收（Field Absorption）

> **神经元从场中提取能量时，同时衰减该处的场值——物质吸收场能量。**

```
对每个神经元 n：
  pos = n.position
  electrical(pos) *= (1 - FIELD_ABSORPTION_RATE)
  对每种化学场 k：
    chemical_k(pos) *= (1 - FIELD_ABSORPTION_RATE)
```

- 这是 Beer-Lambert 定律的离散化近似：场能量穿过物质时被部分吸收。
- 每个神经元独立地、局部地（仅影响自身所在网格点）衰减场值。
- 同一网格点存在多个神经元时，各自独立作用，效果自然叠加——连续乘以 `(1 - α)` 等效于 `(1 - α)^n`，高密度区域场能量衰减更大。
- 这创造了**信息屏蔽效应**：靠近外部刺激源的高密度神经元群吸收大量场能量，使远处的神经元几乎无法直接从场中获取外部信号，迫使信息通过突触中继传递。
- 是否形成屏蔽层、在哪里形成、形成什么结构，完全由发育过程和场的分布决定，而非预设。

### 2.4 膜电位动力学（泄漏整合发放）

> **膜电位向静息态泄漏，叠加场输入和突触输入后若超过阈值且能量充足则发放。**

```
V(t+1) = V_rest + (V(t) - V_rest) × LEAK_RATE + I_field(t) + I_syn(t)
```

- `I_field`：来自场的输入（见 2.3）。
- `I_syn`：来自突触的输入（见 2.5）。
- 发放条件：`V ≥ threshold` 且 `energy ≥ MIN_FIRE_ENERGY`。
- 发放后：
  - 膜电位重置为 `RESTING_POTENTIAL`。
  - 进入不应期（`REFRACTORY_PERIOD` tick）。
  - 阈值升高 `THRESHOLD_INCREASE`。
  - 能量消耗 `FIRE_ENERGY_COST`。
  - **在其位置产生电场波动**（振幅由极性决定：兴奋性为正，抑制性为负）。
  - **在其位置向化学场释放其递质类型的递质**。
  - 累积刺激压力增加（见 4.3）。

### 2.5 突触传导

> **突触将 pre 神经元的发放信号，经延迟后定向传导到 post 神经元，效率由权重决定。**

- 当 pre 神经元发放时，经 `delay` tick 后，post 神经元接收突触电流：
  ```
  I_syn = weight × polarity × type_modulation
  ```
- `polarity`：兴奋性 pre → +1，抑制性 pre → -1。
- `type_modulation`：post 神经元对该突触递质类型的敏感度 `sensitivity[transmitter_type]`。
- 突触传导**叠加在**场效应之上——突触是场的"增强通道"，不是替代品。

### 2.5.1 短时程突触抑制（Short-Term Synaptic Depression, STD）

> **反复传导的突触暂时性疲劳——递质囊泡耗尽需要时间恢复。用后疲劳，休后恢复。**

每条突触维护一个**可用资源**变量 `available ∈ [0, 1]`，表示当前可释放的递质囊泡比例：

```
初始值：available = 1.0（满载）

每次传导时：
  实际传导电流 = weight × polarity × type_modulation × u_effective × available
  available *= (1 - STD_DEPLETION_RATE × u_effective)    （释放量与有效释放概率成正比）

每 tick 恢复：
  available += (1.0 - available) / STD_RECOVERY_TAU    （指数恢复到满载）
```

- `STD_DEPLETION_RATE`：每次传导的囊泡消耗比例（0–1），越大则疲劳越快。
- `STD_RECOVERY_TAU`：恢复时间常数（tick），越大则恢复越慢。

### 2.5.2 短时程突触易化（Short-Term Synaptic Facilitation, STF）

> **连续传导使释放概率暂时升高——残余钙离子促进下一次囊泡释放。频用则敏，休后复原。**

每条突触维护一个**释放概率**变量 `utilization ∈ [0, 1]`，表示当前的释放概率：

```
初始值：utilization = 0.0

每次传导时：
  u_effective = utilization + STF_BASE_UTILIZATION × (1 - utilization)
  （释放概率跳升——残余钙离子叠加新传入钙离子）
  utilization = u_effective  （更新为跳升后的值）

每 tick 恢复：
  utilization += (STF_BASE_UTILIZATION - utilization) / STF_RECOVERY_TAU
  （指数恢复到基线释放概率）
```

- `STF_BASE_UTILIZATION`（U）：基线释放概率（~0.2），定义静息状态下每次传导释放囊泡的比例。
- `STF_RECOVERY_TAU`（τ_f）：易化恢复时间常数（~200 tick），越大则易化效应持续时间越长。

**物理含义**：突触前末梢每次动作电位引起钙离子内流，残余钙离子尚未完全清除时后续动作电位到达，钙浓度叠加使释放概率升高。这是 Tsodyks & Markram (1997) 短时程突触动力学模型的完整实现——STD（§2.5.1）与 STF 共同作用：

- **STD 主导的突触**（高 `STD_DEPLETION_RATE`，低 `STF_BASE_UTILIZATION`）：高频输入时响应递减，自然实现低通滤波。
- **STF 主导的突触**（低 `STD_DEPLETION_RATE`，高 `STF_BASE_UTILIZATION`）：高频输入时响应递增，自然实现高通/带通滤波。
- 两者的竞争平衡由常数决定，不同参数组合产生不同的频率选择性。

**效果**：
- 第一次信号传导的有效电流 = `weight × U × available`（U 为基线释放概率，available 初始为 1.0）。
- 连续高频传导时：`utilization` 升高（STF 增强），但 `available` 降低（STD 抑制），两者竞争。
- 低频传导时：`utilization` 和 `available` 均恢复到静息值。

**完整的单次传导流程**：
```
u_effective = utilization + STF_BASE_UTILIZATION × (1 - utilization)
I_syn = weight × polarity × type_modulation × u_effective × available
utilization = u_effective
available *= (1 - STD_DEPLETION_RATE × u_effective)
```

### 2.6 阈值自适应

> **阈值在发放后升高（防止过度兴奋），在静默时缓慢回落（恢复敏感性）。**

- 发放后：`threshold += THRESHOLD_INCREASE`。
- 每 tick：`threshold = DEFAULT_THRESHOLD + (threshold - DEFAULT_THRESHOLD) × THRESHOLD_DECAY`。

### 2.7 能量守恒（个体能量与全局能量池耦合）

> **神经元的工作能量不是凭空恢复的，而是从全局能量池中竞争获取的——能量有限，按贡献分配，获取不足则退火凋亡。**

神经元的个体能量 `energy ∈ [0, 1]` 不再无条件恢复，而是通过以下机制与全局代谢能量池（§5）耦合：

#### 2.7.1 能量获取（从全局池竞争）

每个 tick，系统计算本 tick 可分配的总能量预算。预算来自两部分：能量池的存量和当前 tick 的收入流——即使能量池耗尽，持续的外部功率输入仍然可以按优先级分配给神经元（水库可以空，但水流不会停）。

```
预算计算：
  budget = energy_pool × ENERGY_POOL_ALLOCATION_RATE
         + income × ENERGY_POOL_ALLOCATION_RATE
```

每个神经元根据自身的**贡献优先级**竞争获取能量：

```
优先级计算：
  priority = base_priority
           + recent_fire_bonus          （近期发放越多，优先级越高）
           + synaptic_activity_bonus    （突触活跃度越高，优先级越高）
           + synapse_count_bonus        （突触连接越多，营养通道越多）

  recent_fire_bonus = min(recent_fires / PRIORITY_FIRE_WINDOW, 1.0) × FIRE_PRIORITY_WEIGHT
  synaptic_activity_bonus = avg_synapse_activity × SYNAPSE_PRIORITY_WEIGHT
  synapse_count_bonus = ln(1 + total_synapse_count) × SYNAPSE_COUNT_PRIORITY_WEIGHT
```

- `base_priority`：所有神经元的基础优先级（`BASE_ENERGY_PRIORITY`），极小值，保证即使完全孤立的神经元也能获得微量能量，但不足以长期维持生存。
- `synapse_count_bonus`：突触连接数量的贡献——连接越多，"营养通道"越多，获得的能量份额越大。**边际收益递减**：每多一条突触带来的优先级增益越来越小（对数关系），这符合物理直觉——营养通道存在饱和效应。
- 优先级越高，分配到的能量份额越大。
- 分配公式：`allocated = budget × (my_priority / Σ all_priorities)`。
- 实际恢复：`energy = min(energy + allocated × ENERGY_ABSORPTION_EFFICIENCY, 1.0)`。
- 分配后从全局能量池中扣除实际消耗的总量。

**物理含义**：当系统超载时，突触连接多的核心神经元获得的能量足以覆盖基础代谢，得以存活；突触连接少的边缘神经元获得的能量不足以维持，逐渐饥饿死亡。系统呈现**从边缘向核心逐步收缩**的过程，而非全体同时死亡。

#### 2.7.2 能量消耗

- 发放消耗：`energy -= FIRE_ENERGY_COST`。
- 发放门槛：`energy ≥ MIN_FIRE_ENERGY`。
- 能量水平影响工作效率：当 `energy < ENERGY_EFFICIENCY_THRESHOLD` 时，该神经元的场输入耦合系数和突触传导效率按比例降低（`efficiency = energy / ENERGY_EFFICIENCY_THRESHOLD`）。

#### 2.7.3 退火与凋亡

- 当神经元的能量持续低于 `ENERGY_CRITICAL_THRESHOLD` 超过 `ENERGY_STARVATION_TICKS` tick 时，触发**能量饥饿凋亡**——这是除沉默致死和自然衰老之外的第三种死亡方式。
- 物理含义：长期获取不到足够能量的神经元，如同缺乏营养的细胞，逐渐萎缩直至死亡。
- 这自然实现了"神经元数量少时人人吃饱，数量多时竞争淘汰"的涌现平衡——系统的承载力从能量竞争中自然涌现，无需硬编码上限。

### 2.8 稳态内在可塑性（Homeostatic Intrinsic Plasticity）

> **发放太频繁的神经元逐渐变得更难激活，发放太少的逐渐变得更容易——用进则钝，废则敏。**

与 §2.6 的快速阈值自适应不同，稳态可塑性运行在**慢时间尺度**上（~1000 tick），通过调节神经元的内在兴奋性维持长期目标发放率。这对应生物神经元通过离子通道密度调节（基因表达级别）实现的稳态调控（Turrigiano & Nelson 2004, BCM 理论）。

|          | §2.6 快速阈值自适应      | §2.8 稳态内在可塑性            |
| -------- | ------------------------ | ------------------------------ |
| 时间尺度 | ~10 tick（离子通道失活） | ~1000 tick（离子通道密度调节） |
| 触发     | 每次发放                 | 持续的发放率偏离目标           |
| 效果     | 防止单次过度连发         | 维持长期目标发放率             |

每个神经元维护以下额外状态：
- **指数移动平均发放率** `avg_fire_rate`：追踪长时间尺度上的平均活跃程度。
- **稳态阈值偏移** `homeostatic_offset`：慢速积累的阈值修正量。

```
每 tick 更新：
  avg_fire_rate += (fired_this_tick - avg_fire_rate) / HOMEOSTATIC_TAU

  homeostatic_offset += HOMEOSTATIC_RATE × (avg_fire_rate - TARGET_FIRE_RATE)
  homeostatic_offset = clamp(homeostatic_offset, 0, HOMEOSTATIC_MAX_OFFSET)

最终发放阈值：
  threshold = DEFAULT_THRESHOLD + adapt_offset(§2.6) + homeostatic_offset
```

- `TARGET_FIRE_RATE`：目标发放率（每 tick 发放概率），极小值（如 0.01–0.05），维持稀疏活动。
- `HOMEOSTATIC_TAU`：稳态时间常数（~1000 tick），远大于 §2.6 的衰减时间尺度。
- `HOMEOSTATIC_RATE`：阈值调节速率，极小值。
- `HOMEOSTATIC_MAX_OFFSET`：阈值偏移的上限，防止阈值无限升高导致永久沉默。

**物理含义**：
- 发放频率持续超过目标的神经元 → `avg_fire_rate` > `TARGET_FIRE_RATE` → `homeostatic_offset` 缓慢升高 → 该神经元变得更难激活 → 只对最强的输入响应（被迫选择性）。
- 发放频率持续低于目标的神经元 → `homeostatic_offset` 缓慢降低 → 该神经元变得更敏感 → 捕获新的输入机会（被迫参与）。
- 这是一个局部的负反馈环路，运行在每个神经元独立的时间线上，自然产生**稀疏编码**——网络中只有少数低阈值的神经元对特定刺激响应，而非全体一起发放。

---

## 三、可塑性律（How Things Learn）

### 3.1 STDP（突触时序依赖可塑性）

> **先发放的 pre 与后发放的 post 之间的突触被增强（LTP），反之被削弱（LTD）。权重依赖——越接近极值，变化越小。**

- 时间窗口：`STDP_WINDOW` tick，超出不触发。
- LTP（`dt > 0`，pre 先 post 后）：`Δw = +A_PLUS × (MAX_WEIGHT - w) × exp(-|dt| / STDP_WINDOW)`。
- LTD（`dt < 0`，post 先 pre 后）：`Δw = -A_MINUS × w × exp(-|dt| / STDP_WINDOW)`。
- 权重始终 clamp 在 `[MIN_WEIGHT, MAX_WEIGHT]`。

**权重依赖性**（multiplicative STDP, van Rossum et al. 2000）：
- LTP 幅度与 `(MAX_WEIGHT - w)` 成正比——越接近上限增长越慢（软饱和）。
- LTD 幅度与 `w` 成正比——越接近下限衰减越慢（软底限）。
- 这产生单峰权重分布（而非加性 STDP 的双峰全或无分布），更符合实验观测。

### 3.2 突触衰减

> **不被使用的突触缓慢衰减——遗忘是物理定律的一部分。**

- 活跃度衰减：每 tick × `ACTIVITY_DECAY`。
- 普通突触权重衰减：每 tick × `WEIGHT_DECAY_RATE`。
- 巩固突触权重衰减：每 tick × `CONSOLIDATED_DECAY_RATE`（几乎不衰减）。
- 使用时活跃度增加：`+ACTIVITY_BOOST`。

### 3.3 突触巩固

> **权重超过阈值的突触自动巩固，衰减速率大幅降低——这是长期记忆的物理基础。**

- 巩固条件：`weight > CONSOLIDATION_THRESHOLD`。
- 解除巩固条件：`weight < CONSOLIDATION_THRESHOLD × DECONSOLIDATION_FACTOR`。
- 巩固后衰减率从 `WEIGHT_DECAY_RATE` 降至 `CONSOLIDATED_DECAY_RATE`。

### 3.4 受体特化

> **反复接收某种递质的神经元，对该递质越来越敏感——用进废退的受体版本。**

每个 tick，对每个神经元：
```
对于每种递质类型 k：
  if 本 tick 通过第 k 种递质的突触接收到了输入：
    sensitivity[k] += RECEPTOR_LEARNING_RATE × (1.0 - sensitivity[k])
  else：
    sensitivity[k] -= RECEPTOR_DECAY_RATE × sensitivity[k]

归一化：sensitivity = sensitivity / sum(sensitivity)  （保持总和为 1）
若 sum(sensitivity) = 0，重置为均匀分布 1/N_TRANSMITTER_TYPES （退化保护）
```

- 这是一个**竞争性**过程：一种递质的敏感度上升，其他递质的相对敏感度自然下降。
- 归一化保证总响应能力守恒——神经元不会变得对所有东西都超敏感。
- 这自然实现了"反复同种刺激 → 特化接收"：一个反复接收某种递质的神经元，逐渐变成该递质的"专家"。

### 3.5 突触缩放（Synaptic Scaling）

> **一个神经元的总输入容量是守恒的——增强一条输入通路，必然削弱其他通路。**

STDP（§3.1）独立地调整每条突触的权重，但缺乏全局约束——所有输入突触可以同时变强，导致神经元对一切输入都强烈响应。突触缩放通过维持总输入权重守恒来解决这个问题。这对应 Turrigiano (2008) 发现的稳态突触可塑性机制——生物神经元通过调节 AMPA 受体密度来乘性缩放突触强度。

```
每 SCALING_INTERVAL tick，对每个神经元 n：
  W_total = Σ w_i    （n 的所有输入突触权重之和）
  if W_total > 0：
    scale = SCALING_TARGET / W_total
    对每条输入突触 i：
      w_i *= scale
      w_i = clamp(w_i, MIN_WEIGHT, MAX_WEIGHT)
```

- `SCALING_TARGET`：目标总输入权重，一个正常数。
- `SCALING_INTERVAL`：缩放执行周期（tick），运行在比 STDP 更慢的时间尺度上。

**物理含义**：
- 乘性缩放保留了突触之间的**相对强度差异**——STDP 辛苦建立的"谁强谁弱"不会被抹平，只是整体缩放到固定预算内。
- 当 STDP 增强了"数字 3 → 神经元 A"的突触时，缩放自动削弱了"数字 7 → 神经元 A"等其他输入——迫使每个神经元选择自己的"专长输入模式"。
- 没有突触输入的神经元不受影响（`W_total = 0` 时跳过）。
- 与 §3.4 受体特化类似，这是另一个维度的竞争性资源分配——受体特化是递质类型间的竞争，突触缩放是输入通路间的竞争。

---

## 四、结构律（How Things Grow and Die）

### 4.1 突触修剪

> **不活跃且弱的突触被清除——资源回收是自然法则。**

- 修剪周期：每 `PRUNE_INTERVAL` tick。
- 修剪条件：`activity < PRUNE_ACTIVITY_THRESHOLD` 且 `weight < WEIGHT_PROTECTION_THRESHOLD` 且 `age ≥ YOUNG_PROTECTION_AGE`。
- 代谢赤字时：额外以 `DEFICIT_PRUNE_PROBABILITY` 概率随机清除非巩固、非幼体的突触。

### 4.2 突触生长

> **活跃的神经元向空间邻域伸出轴突，与邻居建立新突触——活动驱动连接。**

- 生长周期：每 `GROWTH_INTERVAL` tick。
- **双向活跃生长**：两端均为近期活跃神经元（近 `GROWTH_FIRE_RECENCY` tick 内发放过）时，正常建立连接。
- **探索性生长**：pre 端活跃但 post 端不活跃时，以概率 `EXPLORATION_GROWTH_PROBABILITY` 建立试探性连接——活跃的神经元向周围"伸出触角"寻找潜在的连接伙伴，即使对方尚未活跃。轴突生长具有随机探索性，不完全依赖目标是否已激活。
- 空间约束：距离 ≤ `GROWTH_MAX_DISTANCE`。
- 不允许重复连接。
- 每次最多萌出 `MAX_NEW_SYNAPSES_PER_GROWTH` 条新突触（受代谢倍率调制）。
- 新突触初始权重：`NEW_SYNAPSE_WEIGHT`。
- 新突触递质类型：继承自 pre 神经元。
- 新突触类型：反馈概率 `FEEDBACK_RATIO`，否则前馈。

### 4.3 神经元分裂（神经发生）

> **持续高刺激的神经元积累分裂压力，压力超过阈值时分裂出新细胞——不理解的地方需要更多资源。**

这是对旧版"定时器驱动的神经发生"的根本改变。新版中，分裂是**每个神经元自身的内在决策**：

```
每次发放时：
  growth_pressure += GROWTH_PRESSURE_PER_FIRE

每 tick：
  growth_pressure *= GROWTH_PRESSURE_DECAY  （自然衰减，不持续刺激就消散）

当 growth_pressure > DIVISION_THRESHOLD 且 energy ≥ DIVISION_MIN_ENERGY 时：
  计算母体位置处自身递质类型化学场的浓度梯度 ∇C_k(pos)
  随机方向 random_dir = normalize(random_unit_cube)
  趋化方向 taxis_dir = normalize(-∇C_k)  （指向浓度下降最快方向）
  若 |∇C_k| ≈ 0，令 taxis_dir = random_dir （梯度消失时退化为纯随机）
  电趋化方向 elec_dir = normalize(∇E(pos))  （指向电场强度上升最快方向）
  若 |∇E(pos)| ≈ 0，令 elec_dir = 零向量（不贡献）
  混合方向 dir = normalize(
    (1 - CHEMOTAXIS_STRENGTH - ELECTROTAXIS_STRENGTH) × random_dir
    + CHEMOTAXIS_STRENGTH × taxis_dir
    + ELECTROTAXIS_STRENGTH × elec_dir
  )
  放置距离 d = random(0, NEUROGENESIS_PLACEMENT_RADIUS)
  子体位置 = clamp_to_sphere(母体位置 + dir × d, SPACE_RADIUS)
  新神经元继承母体的递质类型
  母体→子体自动建立一条初始突触
  母体 growth_pressure 重置为 0
  母体能量减半（分裂是高能耗过程）
  子体继承母体减半后的能量（而非凭空获得满能量）
```

- 分裂不需要全局调度器——每个神经元自己决定何时分裂。
- 持续高频刺激的神经元更容易分裂（压力累积快于衰减）。
- 偶尔发放的神经元不会分裂（压力在衰减中消散）。
- **分裂消耗能量**——能量不足的神经元即使压力够了也无法分裂，这是能量对增长的直接约束。母体和子体各得一半能量，类似细胞有丝分裂中细胞质的均分。
- 这自然解释了"初始神经元如何在混沌中受激生长"：第一个神经元在场的波动刺激下发放，累积压力，分裂出新细胞。
- **化学趋化放置**——子体位置不是纯随机的，而是受母体位置处化学场梯度的调制。浓度高意味着"这里已有大量活跃细胞"，新生细胞沿浓度下降方向偏移，倾向向低密度区域扩散。`CHEMOTAXIS_STRENGTH` 控制趋化偏移与随机扰动的混合比例：为 0 时退化为纯随机放置，为 1 时完全由梯度决定方向。这对应发育神经科学中的**径向迁移**（radial migration）和 **Slit/Robo 排斥趋化**（chemorepulsion）——新生神经元沿分子梯度从高密度产区向低密度目标区迁移。
- **电趋化放置**（galvanotaxis）——子体位置还受母体位置处电场梯度的调制。外部刺激产生的电场波在注入侧场强更高，`∇E` 指向刺激源方向，新生细胞沿电场梯度正方向偏移，倾向向场强高（即外部信号强）的区域迁移。`ELECTROTAXIS_STRENGTH` 控制电趋化偏移的强度。这对应发育神经科学中的 **galvanotaxis**——细胞沿内源性电场梯度定向迁移的真实生物物理现象。化学趋化使细胞向低密度扩散，电趋化使细胞向高刺激区聚集——两者竞争平衡决定了最终的空间结构。

### 4.3.1 新生期高敏态

> **刚诞生的神经元处于高敏态，更容易与邻域建立连接——这是发育期的生理特征。**

新生神经元的突触生长遵循与普通生长相同的规则（§4.2），但在诞生后 `NEONATE_SENSITIVE_PERIOD` tick 内具有以下特征：

- **被视为等效活跃**：在突触生长的活跃性判定中，新生神经元被视为"近期发放过"，从而更容易成为突触连接的目标。
- **生长概率加成**：当新神经元作为 pre 端发起生长时，探索性生长概率提升为 `EXPLORATION_GROWTH_PROBABILITY × NEONATE_GROWTH_MULTIPLIER`。

物理含义：新生神经元的轴突和树突处于快速延展期，细胞骨架活跃，更容易与周围神经元建立接触。这是发育生物学中可观察的现象——年轻神经元具有更高的可塑性。

### 4.4 神经元凋亡

> **神经元有三种死亡方式：沉默致死、自然衰老和能量饥饿——沉默即消亡，万物终有尽，断粮则饿死。**

#### 4.4.1 沉默致死

> **长期不活跃的神经元被清除——网络资源回收是自然法则。**

- 凋亡扫描周期：每 `NEURON_CULL_INTERVAL` tick。
- 条件：非幼体（诞生 > `NEURON_YOUNG_TICKS` tick）且 `total_fires < DEATH_PROTECTION_FIRES` 且沉默超过沉默阈值 tick。
- **沉默阈值**：
  - 普通神经元：`SILENCE_DEATH_THRESHOLD` tick。
  - 孤立神经元（度为 0）：`ISOLATED_SILENCE_THRESHOLD` tick（远大于前者）。物理含义：孤立神经元不占用网络资源，沉默回收机制对其意义不同。
- 沉默长度：自**上次发放**起计的 tick 数；若从未发放，则自 `birth_tick` 起计。
- 代谢赤字时：沉默阈值缩短（更早凋亡），但孤立神经元的延长阈值同样适用。

#### 4.4.2 自然衰老

- 每个神经元有最大寿命：`MAX_NEURON_AGE` tick。
- 当 `current_tick - birth_tick > MAX_NEURON_AGE` 时，神经元死亡。
- 活跃的神经元可以延寿：每次发放延长寿命 `FIRE_LONGEVITY_BONUS` tick（上限 `MAX_LONGEVITY_EXTENSION`）。
- 这意味着：即使一个神经元一直在活跃，它也终将衰老死亡，但活跃程度越高，寿命越长。

#### 4.4.3 能量饥饿凋亡

- 条件：非幼体，且 `energy` 持续低于 `ENERGY_CRITICAL_THRESHOLD` 超过 `ENERGY_STARVATION_TICKS` tick。
- 物理含义：长期在能量竞争中失败的神经元，无法维持基本代谢，逐渐萎缩死亡。
- 这是全局代谢约束（§5）与个体生死之间的直接桥梁：能量池耗尽 → 分配到个体的能量减少 → 弱者持续饥饿 → 触发凋亡 → 数量下降 → 人均能量回升。

#### 4.4.4 凋亡执行

- 凋亡时：移除神经元及其所有关联突触。
- 神经元死亡时，在其位置释放一次化学场脉冲（“死亡信号”），可能影响附近神经元的行为。

### 4.5 时间尺度分离

> **快速动力学与慢速结构变化在不同时间尺度上运行。**

| 过程               | 时间尺度                            |
| ------------------ | ----------------------------------- |
| 场演化（波传播）   | 每 tick                             |
| 膜电位整合         | 每 tick                             |
| 突触传导           | 1–`MAX_DELAY` tick                  |
| 短时程突触抑制恢复 | ~`STD_RECOVERY_TAU` tick（§2.5.1）  |
| STDP 学习          | 每 tick（窗口 `STDP_WINDOW` tick）  |
| 受体特化           | 每 tick（缓慢）                     |
| 突触衰减           | 每 tick（连续）                     |
| 突触缩放           | 每 `SCALING_INTERVAL` tick（§3.5）  |
| 突触修剪           | 每 `PRUNE_INTERVAL` tick            |
| 突触生长           | 每 `GROWTH_INTERVAL` tick           |
| 稳态内在可塑性     | ~`HOMEOSTATIC_TAU` tick（§2.8）     |
| 神经元分裂         | 由 `growth_pressure` 驱动（非定时） |
| 凋亡扫描           | 每 `NEURON_CULL_INTERVAL` tick      |

---

## 五、代谢律（How Energy Flows）

### 5.1 能量收支

> **外部输入的功率是有限的，这是神经系统规模的根本约束。能量与信息是两条独立的通道——转导器注入波动传递信息，外部功率输入供给能量。维持神经元、突触和发放是消耗——入不敷出则衰退，盈余则允许生长。系统的承载力（神经元与突触的总量上限）不是预设的硬编码数字，而是由输入功率与维持成本之间的动态平衡自然涌现。**

- 收入：`EXTERNAL_POWER_INPUT`（每 tick 恒定注入能量池的量，不经过场，不产生波动，不携带信息——这是纯能量供给，类似生物体的「食物」）。输入功率越大，可养活的神经系统越大。
- 支出：`神经元数 × NEURON_COST + 突触数 × SYNAPSE_COST + 布线成本 + 发放数 × FIRE_COST`（每 tick）。
- 布线成本：`Σ_synapse (distance_i / SPACE_RADIUS) × WIRING_DISTANCE_COST`——每条突触的维持成本与其物理长度成正比。轴突越长，沿途需要维持的离子通道、线粒体、轴突运输机制越多，代谢负担越重。局部突触几乎不产生额外成本，远距离突触则代价高昂——这是空间布线约束的物理基础。
- 耗散：`energy_pool × (1 - ENERGY_DISSIPATION_RATE)`（每 tick）——储存不是免费的，未被使用的能量缓慢消散。耗散量与储备成正比：池子越满，漏得越多。
- 储备池：初始 `INITIAL_ENERGY_RESERVE`，下限 0。**没有硬编码上限**——耗散使得能量池有自然的稳态水位：当 `收入 = 支出 + 耗散` 时，池水位不再上涨。
- **承载力**：当收入 ≈ 支出 + 耗散时，系统达到稳态，此时的神经元与突触总量即为当前功率下的承载力。`EXTERNAL_POWER_INPUT` 翻倍 → 承载力近似翻倍。功率归零时收入归零，系统因赤字与耗散双重消耗而加速收缩——断粮则饿死。但即使没有外部刺激（无波动），只要功率供给不断，系统仍有能量维持内部活动——闭上眼睛不会脑死亡。

### 5.2 代谢状态

> **净通量决定代谢状态，代谢状态门控结构可塑性。**

| 状态     | 条件                                                    | 对结构可塑性的影响                                         |
| -------- | ------------------------------------------------------- | ---------------------------------------------------------- |
| **盈余** | `net > SURPLUS_THRESHOLD`                               | 生长倍率 × `SURPLUS_GROWTH_MULTIPLIER`，分裂阈值降低       |
| **稳态** | `                                                       | net                                                        | ≤ SURPLUS_THRESHOLD` | 基准速率 |
| **赤字** | `net < -SURPLUS_THRESHOLD` 或 `储备 < RESERVE_CRITICAL` | 生长倍率 × `DEFICIT_GROWTH_MULTIPLIER`，额外修剪，加速凋亡 |

### 5.3 早期生长支持

> **宇宙诞生初期，代谢储备充足而消耗者稀少，此时允许更积极的生长——这是资源丰裕期的自然结果。**

- 判断条件：当前 tick < `EARLY_GROWTH_TICKS`。
- 早期生长倍率：`EARLY_GROWTH_MULTIPLIER`（而非代谢状态决定的倍率）。
- 物理含义：在宇宙诞生初期，能量池中储备远超消耗需求，系统处于"资源富足"状态。此时即使账面出现短期赤字（支出 > 收入），储备池也能轻松支撑，因此允许更积极的生长。这与"免疫"不同——它是对资源状况的物理响应，而非时间特例。

### 5.4 能量分配（全局池→个体神经元）

> **全局能量池不仅是一个账本，更是神经元个体能量的唯一来源——能量从池中按贡献竞争分配到每个神经元，这是全局代谢与个体行为之间的桥梁。**

能量分配发生在每个 tick 的阶段 4（神经元整合与发放）之前：

```
1. 计算本 tick 可分配预算：
   budget = energy_pool × ENERGY_POOL_ALLOCATION_RATE
          + income × ENERGY_POOL_ALLOCATION_RATE
   （即使能量池耗尽，持续的收入流仍然可以被分配——水库可以空，但水流不会停）

2. 计算每个神经元的优先级（见 §2.7.1）

3. 按优先级比例分配：
   对每个神经元 i：
     share_i = budget × (priority_i / Σ priority_j)
     actual_absorbed = min(share_i × ENERGY_ABSORPTION_EFFICIENCY, 1.0 - energy_i)
     energy_i += actual_absorbed

4. 从能量池扣除：
   energy_pool -= Σ actual_absorbed / ENERGY_ABSORPTION_EFFICIENCY
```

**物理含义**：
- 当神经元数量少时，每个神经元分到的份额大，能量充沛，工作效率高。
- 当神经元数量多时，份额被稀释，竞争加剧——突触连接多、活跃度高的核心神经元获得更多能量，孤立的边缘神经元逐渐饥饿。
- 即使能量池耗尽，收入流仍然持续分配，确保核心神经元能存活——系统呈现**从边缘向核心逐步收缩**的过程，而非全体同时死亡。
- 这自然形成了一个**负反馈环路**：数量增多 → 人均能量下降 → 边缘弱者凋亡 → 数量回落 → 人均能量回升。系统的承载力从这个动态平衡中涌现。

**与 §5.1 的关系**：
- §5.1 的能量收支决定了能量池的总量（宏观约束）。
- §5.4 的能量分配决定了池中能量如何流向个体（微观分配）。
- 二者共同构成完整的代谢循环：外部输入 → 能量池 → 个体神经元 → 消耗（发放/维持）→ 回到收支平衡。

## 六、边界律（How the Universe Interfaces）

### 6.1 转导器（Transducer）

> **外界对系统的唯一作用方式是通过转导器将外部刺激转换为场中的波动——扰动，而非教学。**

转导器是宇宙边界上的特殊装置：
- 它将外部输入（图像、声音、文字等）转换为**场中的波动**。
- 转导器不直接操作任何神经元——它只在空间中的某个位置产生场扰动。
- 波动从转导器位置向外传播，自然地影响路径上的所有神经元。
- 无标签、无损失函数、无反向传播。

```
外部输入 → Transducer.transduce(input) → Wave(position, amplitude, field_type)
         → 波动注入场中 → 场自然传播 → 影响路径上的神经元
```

### 6.2 视觉转导器

> **图像经感受野网格编码为亮度→波动的映射，注入电场和化学场。**

- 感受野网格 `(grid_w × grid_h)` 映射到空间中的一组位置。
- 每个网格位置是一个"感受野点"，在空间中有确定的三维坐标。
- 亮度→波动：`amplitude = (2 × luma - 1) × VISUAL_CURRENT_SCALE`（可正可负）。
- 波动注入电场，同时释放视觉相关的化学递质到化学场。
- 波动从感受野点向外传播，自然到达附近的神经元。

### 6.3 观测

> **观测不改变被观测的宇宙——只读接口。**

- 可观测：神经元状态、突触列表、发放历史、代谢状态、场的快照。
- 不可通过观测接口修改任何内部状态。

### 6.4 教学阶段（Teaching as Perturbation Scheduling）

> **教学不是写答案，而是编排扰动——通过时间结构化的输入波动扰动系统；后续演化由系统自身物理规律决定，不预设结果。**

- 教学阶段的本质：在边界层安排输入何时出现、持续多久、是否暂停；不在核心层指定哪条突触应增强。
- 教学允许使用多模态刺激（视觉、听觉、语言等），但每一模态都必须先经各自转导器转换为场波动。
- 教学不得包含以下行为：
  - 直接写入或覆写神经元/突触状态。
  - 通过标签反向传播误差信号到突触。
  - 根据目标答案对局部权重执行特判修正。
- 教学可采用阶段化输入节律（示例）：
  - 注入期：持续提供外部刺激，驱动活动与可塑性。
  - 静息期：停止外部刺激，仅保留能量供给，让网络驰豫与巩固。
  - 探测期：小剂量探针刺激，检测记忆是否可重入。
- 是否继续教学应由观测统计判定（代谢、结构、功能稳定性），而非固定 tick 常数。

### 6.5 输出器官（Effector）

> **系统对外表达应通过输出器官完成；输出器官是边界装置，只读宇宙状态并生成外部动作，不直接干预宇宙内部状态。**

- 输出器官的职责：把宇宙内部状态投影为外部可解释信号（文本、语音、控制指令等）。
- 输出器官必须满足：
  - 只读：仅消费观测快照或时间窗口统计。
  - 非干预：不得直接修改神经元、突触、场、代谢。
  - 可替换：同一内部状态可映射到不同外设（文本器官、嘴巴器官）。
  - 物理反馈：输出器官产生的物理信号（如声音）可由同类转导器作为新的输入采集，形成感知-运动反馈回路；此路径经由 §6.1 的边界层，不违反"非干预"约束，无需专用矫正模块。
- 输出器官不得把语义硬编码到单个神经元 ID；认知应读取整体动力学模式。

### 6.6 认知读回律（Memory/Cognition Readback）

> **认知读回应读取“状态轨道”而非“单点标签”。记忆在系统内，读回在边界层。**

- 最小读回单元是时间窗口内的动力学签名，不是单 tick 的瞬时值。
- 推荐签名由四类信息组成：
  - 空间发放分布：哪些区域在窗口内反复激活。
  - 时序关系：关键区域的先后次序与时延结构。
  - 场态分布：电场与化学场在空间中的能量轮廓。
  - 结构慢变量：局部连接强度、连接度与受体偏好。
- 输出器官在签名空间执行只读判别，生成离散概念（如文本 token）或连续动作（如发声控制序列）。
- 同一认知的不同表达形式对应宇宙内部同一段动力学签名；两个输出器官读取的是相同的签名，仅末端投影方式不同，不应复制两套认知机制：
  - 文本器官：将签名投影为符号序列。
  - 嘴巴器官：将签名投影为发音控制序列。

### 6.7 多模态教学与表达一致性

> **多模态输入与多器官输出应通过共享语义动力学耦合，而非模态间硬编码对照表。**

- 视觉、听觉、语言等模态可拥有各自感受野与转导器。
- 模态融合由自然连接生长与时序相关可塑性涌现，不由全局规则指定“视觉节点必须连到语言节点”。
- 当系统学会同一概念的跨模态对应后，任一模态探针都可触发相近的语义签名，并被不同输出器官一致读回。
- 若跨模态读回不一致，应先调整刺激节律与能量边界，再评估物理参数；禁止添加结果导向补丁。

---

## 七、守恒律（What Is Conserved）

### 7.1 能量约束下的自然规模上限

> **神经系统的规模不由硬编码的数字决定，而由能量收支的动态平衡自然约束——输入功率有限，维持每个实体需要消耗能量，因此系统规模有自然上限。**

- 真正的约束来自代谢律（§5.1）：输入功率决定能量收入，每个神经元和突触都有维持成本，入不敷出时系统收缩（加速修剪与凋亡），盈余时系统扩张（允许生长与分裂）。
- 稳态承载力 ≈ `EXTERNAL_POWER_INPUT / (单神经元成本 + 平均突触数 × 单突触成本 + 平均发放率 × 单发放成本)`。
- `EXTERNAL_POWER_INPUT` 变化时，承载力随之动态调整——这不是预设的，而是涌现的。
- 不需要任何硬编码的数量上限——能量收支与耗散已经完成了规模约束。

### 7.2 局部性

> **新连接只能在空间邻域内建立——没有超距作用。**

- 突触生长最大距离：`GROWTH_MAX_DISTANCE`。
- 神经发生放置半径：`NEUROGENESIS_PLACEMENT_RADIUS`，方向受局部化学场梯度调制（`CHEMOTAXIS_STRENGTH`）。
- 场效应随距离衰减——远处的波动影响微弱。

### 7.3 因果性

> **一切信息传递都有延迟——没有超光速通信。**

- 突触传导延迟：`[MIN_DELAY, MAX_DELAY]` tick，与距离正相关。
- 电场波传播速度：`WAVE_SPEED_ELECTRICAL`（有限）。
- 化学场扩散速度：`WAVE_SPEED_CHEMICAL`（更慢）。
- 波动的延迟性意味着：某一瞬间波前影响 A 区域，下一瞬间影响 B 区域。

### 7.4 受体守恒

> **受体敏感度总和守恒——特化一种必然弱化其他。**

- `Σ sensitivity[k] = 1.0`（归一化约束）。
- 这保证了特化是有代价的——没有免费的午餐。

---

## 八、初始条件（The Beginning）

> **宇宙从极简初态开始——一个粒子、零力、混沌的场。一切复杂性从此涌现。**

- 冷启动：**1 个神经元**（受精卵），随机位于球体内，**零突触**。
- 递质类型随机分配。
- 极性随机分配（兴奋性概率 `EXCITATORY_RATIO`）。
- 膜电位为静息值，能量满，无发放历史。
- 代谢储备为初始值。
- **场的初始状态**：空间中存在低幅度的随机波动（"原始混沌"），为第一个神经元提供初始刺激。
  - 电场：随机噪声，幅度 `INITIAL_FIELD_NOISE_AMPLITUDE`。
  - 化学场：各种递质的低浓度随机分布。
- 后续所有神经元均通过分裂从已有神经元萌发，天然保证网络连通性。

**冷启动的演化路径**：
```
原始混沌（场噪声）
  → 第一个神经元感受场波动
  → 膜电位被推过阈值 → 发放
  → 发放产生新波动（电场 + 化学场）
  → 波动反射/叠加，再次刺激该神经元
  → 反复发放，growth_pressure 累积
  → 超过 DIVISION_THRESHOLD → 分裂出第二个神经元
  → 两个神经元的波动相互影响
  → 活动驱动突触生长 → 建立连接
  → 网络开始自组织……
```

---

## 九、元规则（Rules About Rules）

### 9.1 普适性

> **规则对所有同类实体一视同仁——没有特权粒子，没有特殊处理。**

- 所有神经元遵循相同的 LIF 方程和受体特化规则。
- 所有突触遵循相同的衰减、巩固、修剪规则。
- 所有波动遵循相同的传播和衰减规则。
- 初始神经元与后来分裂的神经元地位平等。

### 9.2 局部决策

> **每个实体只根据自身状态和局部场信息做决策——没有全局编排者。**

- 神经元的发放只取决于自身膜电位、阈值和能量。
- 神经元的分裂只取决于自身的 `growth_pressure`。
- 突触的修剪只取决于自身活跃度、权重和年龄。
- 受体特化只取决于该神经元自身接收到的递质类型统计。
- 唯一的"全局"量是代谢储备，但它只做门控（允许/限制），不做编排（指定谁生谁死）。

### 9.3 可复现性

> **给定相同的初始条件和输入序列，宇宙的演化轨迹完全确定。**

- 随机种子可配置，确保实验可复现。
- 所有随机决策通过同一个确定性 RNG。

### 9.4 开放性

> **宇宙是开放系统——必须有持续的能量/活动流，否则坍缩为死寂。**

- 外部功率输入（`EXTERNAL_POWER_INPUT`）是能量来源，转导器注入的波动是信息来源——二者独立。
- 场中的初始噪声维持远离平衡态。
- 功率归零时，系统因代谢赤字而逐渐收缩——断粮则饿死。
- 无外部刺激（无波动）但功率不断时，系统仍有能量维持内部活动——闭眼不等于脑死亡。

---

## 附录：物理常数表

> 以下常数的具体数值将在代码实现时确定。此处列出所有常数的名称、所属类别和物理含义。

### 空间常数

| 常数           | 所属 | 物理含义     |
| -------------- | ---- | ------------ |
| `SPACE_RADIUS` | 空间 | 宇宙球体半径 |

### 场常数

| 常数                            | 所属 | 物理含义                    |
| ------------------------------- | ---- | --------------------------- |
| `N_TRANSMITTER_TYPES`           | 场   | 神经递质类型数量            |
| `WAVE_SPEED_ELECTRICAL`         | 场   | 电场波传播速度（单位/tick） |
| `WAVE_SPEED_CHEMICAL`           | 场   | 化学场扩散速度（单位/tick） |
| `ELECTRICAL_DECAY_RATE`         | 场   | 电场波空间衰减率            |
| `ELECTRICAL_TEMPORAL_DECAY`     | 场   | 电场时间衰减率              |
| `CHEMICAL_SPATIAL_DECAY`        | 场   | 化学场空间衰减率            |
| `CHEMICAL_TEMPORAL_DECAY`       | 场   | 化学场时间衰减率            |
| `DIFFUSION_RATE`                | 场   | 化学场扩散系数              |
| `ELECTRICAL_COUPLING`           | 场   | 电场→膜电位耦合系数         |
| `CHEMICAL_COUPLING`             | 场   | 化学场→膜电位耦合系数       |
| `INITIAL_FIELD_NOISE_AMPLITUDE` | 场   | 初始场噪声幅度              |

### 神经元常数

| 常数                          | 所属   | 物理含义                                   |
| ----------------------------- | ------ | ------------------------------------------ |
| `RESTING_POTENTIAL`           | 神经元 | 静息电位                                   |
| `DEFAULT_THRESHOLD`           | 神经元 | 默认发放阈值                               |
| `LEAK_RATE`                   | 神经元 | 膜电位泄漏系数                             |
| `REFRACTORY_PERIOD`           | 神经元 | 不应期长度（tick）                         |
| `THRESHOLD_INCREASE`          | 神经元 | 发放后阈值升高量                           |
| `THRESHOLD_DECAY`             | 神经元 | 阈值回落速率                               |
| `FIRE_ENERGY_COST`            | 神经元 | 发放能量消耗                               |
| `MIN_FIRE_ENERGY`             | 神经元 | 发放最低能量                               |
| `ENERGY_EFFICIENCY_THRESHOLD` | 神经元 | 能量效率阈值：低于此值时工作效率按比例降低 |
| `ENERGY_CRITICAL_THRESHOLD`   | 神经元 | 能量危急阈值：持续低于此值将触发饥饿凋亡   |
| `ENERGY_STARVATION_TICKS`     | 神经元 | 能量饥饿致死所需的持续 tick 数             |
| `EXCITATORY_RATIO`            | 神经元 | 兴奋性比例                                 |
| `MAX_NEURON_AGE`              | 神经元 | 最大自然寿命（tick）                       |
| `FIRE_LONGEVITY_BONUS`        | 神经元 | 每次发放延寿量（tick）                     |
| `MAX_LONGEVITY_EXTENSION`     | 神经元 | 最大延寿上限（tick）                       |

### 受体特化常数

| 常数                     | 所属 | 物理含义           |
| ------------------------ | ---- | ------------------ |
| `RECEPTOR_LEARNING_RATE` | 受体 | 受体敏感度上调速率 |
| `RECEPTOR_DECAY_RATE`    | 受体 | 受体敏感度衰减速率 |

### 突触常数

| 常数                      | 所属 | 物理含义             |
| ------------------------- | ---- | -------------------- |
| `MAX_WEIGHT`              | 突触 | 最大权重             |
| `MIN_WEIGHT`              | 突触 | 最小权重             |
| `ACTIVITY_DECAY`          | 突触 | 活跃度衰减系数       |
| `ACTIVITY_BOOST`          | 突触 | 使用时活跃度增加     |
| `WEIGHT_DECAY_RATE`       | 突触 | 普通权重衰减率       |
| `CONSOLIDATED_DECAY_RATE` | 突触 | 巩固后权重衰减率     |
| `CONSOLIDATION_THRESHOLD` | 突触 | 巩固触发阈值         |
| `DECONSOLIDATION_FACTOR`  | 突触 | 巩固解除系数         |
| `YOUNG_PROTECTION_AGE`    | 突触 | 幼体保护期（tick）   |
| `MIN_DELAY`               | 突触 | 最小传导延迟（tick） |
| `MAX_DELAY`               | 突触 | 最大传导延迟（tick） |
| `NEW_SYNAPSE_WEIGHT`      | 突触 | 新突触初始权重       |
| `INITIAL_ACTIVITY`        | 突触 | 新突触初始活跃度     |

### STDP 常数

| 常数          | 所属 | 物理含义         |
| ------------- | ---- | ---------------- |
| `A_PLUS`      | STDP | LTP 学习率       |
| `A_MINUS`     | STDP | LTD 学习率       |
| `STDP_WINDOW` | STDP | 时间窗口（tick） |

### 结构常数

| 常数                             | 所属 | 物理含义                                                                   |
| -------------------------------- | ---- | -------------------------------------------------------------------------- |
| `PRUNE_INTERVAL`                 | 结构 | 修剪周期（tick）                                                           |
| `PRUNE_ACTIVITY_THRESHOLD`       | 结构 | 修剪活跃度阈值                                                             |
| `WEIGHT_PROTECTION_THRESHOLD`    | 结构 | 权重保护阈值                                                               |
| `DEFICIT_PRUNE_PROBABILITY`      | 结构 | 赤字期额外修剪概率                                                         |
| `GROWTH_INTERVAL`                | 结构 | 突触生长周期（tick）                                                       |
| `GROWTH_FIRE_RECENCY`            | 结构 | 活跃判定窗口（tick）                                                       |
| `GROWTH_MAX_DISTANCE`            | 结构 | 生长最大距离                                                               |
| `MAX_NEW_SYNAPSES_PER_GROWTH`    | 结构 | 每次最多新突触数                                                           |
| `FEEDBACK_RATIO`                 | 结构 | 新突触为反馈连接的概率                                                     |
| `EXPLORATION_GROWTH_PROBABILITY` | 结构 | 轴突探索性生长概率：活跃神经元向不活跃邻居建立试探性连接的概率             |
| `GROWTH_PRESSURE_PER_FIRE`       | 结构 | 每次发放增加的分裂压力                                                     |
| `GROWTH_PRESSURE_DECAY`          | 结构 | 分裂压力每 tick 衰减率                                                     |
| `DIVISION_THRESHOLD`             | 结构 | 触发分裂的压力阈值                                                         |
| `NEUROGENESIS_PLACEMENT_RADIUS`  | 结构 | 分裂放置半径                                                               |
| `CHEMOTAXIS_STRENGTH`            | 结构 | 化学趋化偏移权重：0 为纯随机，1 为完全沿梯度方向                           |
| `ELECTROTAXIS_STRENGTH`          | 结构 | 电趋化偏移权重：新生细胞沿电场梯度正方向迁移的强度                         |
| `FIELD_ABSORPTION_RATE`          | 场   | 场吸收率：神经元耦合场时衰减该格点场值的比例（Beer-Lambert 离散化）        |
| `NEURON_CULL_INTERVAL`           | 结构 | 凋亡扫描周期（tick）                                                       |
| `NEURON_YOUNG_TICKS`             | 结构 | 幼体保护期（tick）                                                         |
| `SILENCE_DEATH_THRESHOLD`        | 结构 | 沉默凋亡阈值（tick）                                                       |
| `DEATH_PROTECTION_FIRES`         | 结构 | 凋亡保护发放数                                                             |
| `ISOLATED_SILENCE_THRESHOLD`     | 结构 | 孤立神经元沉默凋亡阈值（tick）：孤立神经元不占用网络资源，沉默回收阈值更长 |
| `NEONATE_SENSITIVE_PERIOD`       | 结构 | 新生期高敏态持续时长（tick）：期间神经元更易建立突触                       |
| `NEONATE_GROWTH_MULTIPLIER`      | 结构 | 新生期探索性生长概率倍率                                                   |

### 代谢常数

| 常数                           | 所属 | 物理含义                                                                        |
| ------------------------------ | ---- | ------------------------------------------------------------------------------- |
| `EXTERNAL_POWER_INPUT`         | 代谢 | 每 tick 恒定注入能量池的纯能量供给（不经过场，不产生波动）                      |
| `NEURON_COST`                  | 代谢 | 每神经元每 tick 维持成本                                                        |
| `SYNAPSE_COST`                 | 代谢 | 每突触每 tick 维持成本（局部终端维护）                                          |
| `WIRING_DISTANCE_COST`         | 代谢 | 突触布线距离成本系数——每条突触的额外维持成本与 `distance / SPACE_RADIUS` 成正比 |
| `FIRE_COST`                    | 代谢 | 每次发放代谢成本                                                                |
| `ENERGY_DISSIPATION_RATE`      | 代谢 | 能量池每 tick 保留比例（略小于 1，如 0.998），未使用的能量缓慢消散              |
| `INITIAL_ENERGY_RESERVE`       | 代谢 | 初始代谢储备                                                                    |
| `SURPLUS_THRESHOLD`            | 代谢 | 盈余/赤字判定阈值                                                               |
| `RESERVE_CRITICAL`             | 代谢 | 储备危急阈值                                                                    |
| `SURPLUS_GROWTH_MULTIPLIER`    | 代谢 | 盈余时生长倍率                                                                  |
| `DEFICIT_GROWTH_MULTIPLIER`    | 代谢 | 赤字时生长倍率                                                                  |
| `EARLY_GROWTH_TICKS`           | 代谢 | 早期生长支持窗口（tick）：初期储备充足，允许更积极的生长                        |
| `EARLY_GROWTH_MULTIPLIER`      | 代谢 | 早期生长倍率                                                                    |
| `ENERGY_POOL_ALLOCATION_RATE`  | 代谢 | 每 tick 从能量池提取的可分配比例                                                |
| `BASE_ENERGY_PRIORITY`         | 代谢 | 所有神经元的基础能量获取优先级                                                  |
| `FIRE_PRIORITY_WEIGHT`         | 代谢 | 发放贡献对优先级的权重                                                          |
| `SYNAPSE_PRIORITY_WEIGHT`      | 代谢 | 突触活跃度对优先级的权重                                                        |
| `PRIORITY_FIRE_WINDOW`         | 代谢 | 计算发放贡献的时间窗口（tick）                                                  |
| `ENERGY_ABSORPTION_EFFICIENCY` | 代谢 | 能量吸收效率（< 1.0，分配过程中的热力学损耗）                                   |

---

## 一句话总结

> **在有限球体空间中，场是信息传递的介质，波动是一切变化的载体。神经元感受局部场值并发放，发放产生新波动，突触增强定向传播，受体在使用中特化，结构在活动驱动下生长、在沉默中修剪与凋亡，能量从全局池按贡献竞争分配、获取不足则退火凋亡，代谢储备门控生长速率——一切复杂行为从这些局部规则中涌现，无需全局编排。**
