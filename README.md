# Brain

> 中文为主，English summaries included.
>
> Brain 是一个以“神经宇宙”方式构建人工智能系统的 Rust 工作区：不是把能力拼接成流水线，而是把空间、场、波动、神经元、突触、代谢、可塑性、输入与输出统一到同一套局部物理规律中，让结构和行为在规则下演化。

## 项目定位

这个仓库当前处于“可运行研究原型”阶段，重点不是做一个传统分类器，而是验证下面这条路线是否成立：

- 外部刺激以场扰动的形式进入系统
- 神经元网络在统一物理定律下持续演化
- 记忆、结构和响应从局部规则中自然涌现
- 输出器官只读内部状态并给出可验证读回

英文读者入口：见 [README.en.md](README.en.md) 和 [docs/en/README.md](docs/en/README.md)。

## 当前能看到什么

目前仓库已经具备两类可直接运行的入口：

- `brain-sim`：命令行模拟器，推进宇宙、注入数字视觉刺激、打印观测与评估信息
- `brain-viz`：实时 3D 可视化观察器，展示神经元、突触、波动和评估 HUD

## 效果截图

### 可视化观察器：分散结构与大尺度波动

![Brain visualization overview 1](docs/assets/images/brain-viz-overview-1.png)

### 可视化观察器：高密度活动区与评估 HUD

![Brain visualization overview 2](docs/assets/images/brain-viz-overview-2.png)

## 快速开始

### 环境要求

- Rust stable
- Cargo
- Windows 已验证可运行

### 检查工作区

```bash
cargo check --workspace --all-targets
```

### 运行命令行模拟器

```bash
cargo run --bin brain-sim -- --default
```

### 运行可视化观察器

```bash
cargo run --bin brain-viz -- --default
```

## 工作区结构

| Crate                     | 作用                                   |
| ------------------------- | -------------------------------------- |
| `brain-constants`         | 统一定义物理常数与默认参数集           |
| `brain-field`             | 管理空间、场、波动与传播               |
| `brain-entity`            | 定义神经元、突触、投递队列与结构可塑性 |
| `brain-metabolism`        | 处理能量收支与代谢状态                 |
| `brain-transducer`        | 定义外界到场扰动的抽象接口             |
| `brain-transducer-visual` | 把数字视觉刺激转成场波动               |
| `brain-effector`          | 定义只读输出器官抽象                   |
| `brain-effector-digit`    | 提供数字循环读回输出器官               |
| `brain-observer`          | 实现只读观测与六层评估链               |
| `brain-core`              | 组装物理子系统并执行 tick 循环         |
| `brain-runner`            | 编排刺激注入、宇宙推进与输出读回       |
| `brain-sim`               | 命令行研究入口                         |
| `brain-viz`               | 图形化观察入口                         |

## 核心文档

中文原文是主文档，英文页面为伴随摘要，便于国际读者快速建立上下文。

| 中文主文档                         | 英文伴随页                                         | 说明                         |
| ---------------------------------- | -------------------------------------------------- | ---------------------------- |
| [VISION.md](VISION.md)             | [docs/en/VISION.md](docs/en/VISION.md)             | 项目愿景、阶段目标和当前边界 |
| [LAWS.md](LAWS.md)                 | [docs/en/LAWS.md](docs/en/LAWS.md)                 | 神经宇宙的底层物理定律       |
| [ARCHITECTURE.md](ARCHITECTURE.md) | [docs/en/ARCHITECTURE.md](docs/en/ARCHITECTURE.md) | 定律到 Rust 代码结构的映射   |
| [EVALUATION.md](EVALUATION.md)     | [docs/en/EVALUATION.md](docs/en/EVALUATION.md)     | 六层评估链与观测输出         |
| [CONSTRAINTS.md](CONSTRAINTS.md)   | [docs/en/CONSTRAINTS.md](docs/en/CONSTRAINTS.md)   | 代码修改原则，避免补丁式修复 |

## 协作方式

- 提交代码前，先读 [CONSTRAINTS.md](CONSTRAINTS.md) 和 [LAWS.md](LAWS.md)
- 提功能建议或缺陷报告时，优先使用 GitHub Issue 模板
- 提交 PR 时，请说明改动是否符合“修改规则，而不是打补丁”的原则
- 贡献规范见 [CONTRIBUTING.md](CONTRIBUTING.md)
- 行为规范见 [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)

## 当前边界

这个仓库当前关注的是“统一规则下的感知-演化-读回闭环”，尚未宣称已经实现完整通用智能。更具体地说：

- 当前刺激模态以数字视觉输入为主
- 当前输出以数字读回与观察指标为主
- 当前评估重点是存活性、动力学体制、结构、信息量与可靠性
- 当前更强调规律的正确性，而不是 benchmark 分数

## 仓库状态

- 文档语言：中文主导，附英文摘要
- 仓库用途：研究原型 / 架构试验场
- CI：提供基础 Rust 检查流程

## 许可证说明

仓库目前尚未声明开源许可证。在维护者明确选择许可证之前，默认保留所有权利。

If you plan to reuse the code outside review, discussion, or contribution to this repository, please wait until the repository owner publishes an explicit license.
