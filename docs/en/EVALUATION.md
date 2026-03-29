# Evaluation Chain

This page summarizes [EVALUATION.md](../../EVALUATION.md) for English readers.

## Purpose

The evaluation chain is a read-only observation framework. Its job is not to score the universe with a single number, but to describe whether the same law set produces stable, meaningful, and comparable behavior under stimulation.

## Six layers

- Layer 0: viability, asking whether the system is still alive
- Layer 1: dynamical regime, tracking avalanches, autocorrelation, and branching behavior
- Layer 2: spontaneous structure, measuring topology, small-world structure, and spatial organization
- Layer 3: stimulus response, building response tensors across time, space, and transmitter dimensions
- Layer 4: information content, estimating mutual information between stimuli and responses
- Layer 5: reliability, measuring variance, signal-to-noise ratio, and Fano factor

## Infrastructure

The observer needs spike-event exposure, stimulus context, and topology snapshots. These are gathered without mutating the universe.

## Output forms

The current repository exposes the evaluation chain through console reports and the `brain-viz` HUD summary. This makes it possible to compare runs and inspect how the system evolves over time.

## Practical limitation

The document explicitly notes estimation limits for small systems, short runs, non-stationary dynamics, and high-dimensional mutual information. These caveats are part of the design, not an afterthought.
