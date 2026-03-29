# Contributing / 贡献指南

## Language

- 中文是主沟通语言
- English is welcome for issues and pull requests
- 如果你使用英文，维护者可以用中文或英文回复

## Before you change code

请先阅读以下文档：

- [CONSTRAINTS.md](CONSTRAINTS.md)
- [LAWS.md](LAWS.md)
- [ARCHITECTURE.md](ARCHITECTURE.md)
- [EVALUATION.md](EVALUATION.md)

The short version: do not add task-specific patches. Refine general rules instead.

## Environment

```bash
cargo check --workspace --all-targets
cargo run --bin brain-sim -- --default
cargo run --bin brain-viz -- --default
```

## Contribution scope

欢迎以下类型的贡献：

- 修正违反物理定律或架构映射的实现
- 改进局部规则的一致性、可解释性与可复现性
- 提升观察与评估链的可用性
- 补充中文主文档和英文摘要
- 改进运行入口、开发体验和 CI

暂不鼓励以下类型的改动：

- 为了某个单一案例硬编码结果
- 绕过 LAWS.md 的“捷径式”功能实现
- 只为演示效果而破坏局部性、因果性或守恒约束

## Pull request checklist

提交 PR 前，请确认：

- 你说明了这次改动对应哪条规则、哪个约束或哪段架构映射
- 你解释了为什么这不是补丁式修复
- 你本地运行了 `cargo check --workspace --all-targets`
- 如果修改了行为或界面，你补充了必要的文档、日志或截图
- 如果改动影响评估结果，你说明了预期变化

## Commit and PR style

- PR 标题尽量明确，例如：`refine wave propagation damping` 或 `补充 README 英文入口`
- Small, reviewable changes are preferred
- If a change touches the laws, explain the reasoning before the implementation details

## Documentation policy

- 中文文档是主文档
- 英文页面可以是摘要，但不应与中文主文档冲突
- 如果你更新了中文主文档，最好同步更新对应英文摘要

## Questions

If you are unsure whether a change is law-level or patch-level, open an issue first and describe the rule you intend to modify.
