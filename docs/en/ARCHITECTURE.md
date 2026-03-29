# Architecture

This page summarizes [ARCHITECTURE.md](../../ARCHITECTURE.md) for English readers.

## Design principle

The software architecture is intended to mirror the physical structure of the universe. Crates map to concept domains, data structures map to physical entities, and functions map to laws.

## Workspace layout

The workspace is split into focused crates for constants, fields, entities, metabolism, transducers, effectors, observation, the core engine, the runner, the CLI simulator, and the visual observer.

## Core data model

The main data model covers spatial coordinates, fields, waves, neurons, synapses, delivery queues, and the metabolism ledger. Each subsystem stays close to the law it represents.

## Engine loop

The core engine advances the universe in ticks. The runner layer ensures the external stimulus is emitted and injected before the universe step is executed, keeping the boundary contract consistent across binaries.

## Architectural separation

- `brain-core` performs pure computation and owns the tick logic
- `brain-runner` orchestrates input injection and readback sequencing
- `brain-observer` stays read-only
- `brain-sim` and `brain-viz` are user-facing entry points built on top of the same engine

## Optimization path

The architecture document also outlines performance hotspots, memory considerations, reproducibility requirements, and a test strategy centered on validating laws and emergent behavior rather than narrow task outputs.
