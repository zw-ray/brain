# Brain

> Chinese is the primary documentation language. This page is the English entry point.

Brain is a Rust workspace that treats intelligence as an emergent property of a simulated neural universe. Instead of stitching together isolated modules, it defines a common set of local physical rules for space, fields, waves, neurons, synapses, metabolism, plasticity, input transducers, and readback effectors.

## What the repository currently provides

- `brain-sim`: a CLI simulator that advances the universe, injects digit-based visual stimuli, and prints observational metrics
- `brain-viz`: a real-time 3D observer that renders neurons, synapses, waves, and an evaluation HUD
- A law-first design process: code should implement general rules, not task-specific patches

## Screenshots

![Brain visualization overview 1](docs/assets/images/brain-viz-overview-1.png)

![Brain visualization overview 2](docs/assets/images/brain-viz-overview-2.png)

## Quick start

```bash
cargo check --workspace --all-targets
cargo run --bin brain-sim -- --default
cargo run --bin brain-viz -- --default
```

## Documentation map

Chinese originals remain authoritative. English pages are companion summaries.

- [English doc index](docs/en/README.md)
- [Project vision](docs/en/VISION.md)
- [Physical laws](docs/en/LAWS.md)
- [Architecture](docs/en/ARCHITECTURE.md)
- [Evaluation chain](docs/en/EVALUATION.md)
- [Contribution constraints](docs/en/CONSTRAINTS.md)

## Collaboration

- Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request
- Follow [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) in issues, reviews, and discussions
- Use issue templates for bug reports and feature proposals

## License status

No open-source license has been declared yet. Until the maintainer publishes one, all rights remain reserved.
