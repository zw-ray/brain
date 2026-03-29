# Physical Laws

This page summarizes [LAWS.md](../../LAWS.md) for English readers.

## Role of the document

`LAWS.md` defines the physical laws of the Brain universe. It is the highest-level technical specification for what exists in the universe, how entities move and learn, how energy flows, and how the universe interfaces with the outside world.

## What exists

The universe contains a bounded three-dimensional space filled with continuous fields. Neurons and synapses are local entities embedded in that space, and waves are the carriers that propagate disturbances through the fields.

## How dynamics work

Time advances in ticks. During each step, fields evolve, neurons integrate local signals, spikes trigger synaptic transmission, and energy is consumed or redistributed. The document also defines short-term synaptic effects, adaptive thresholds, and homeostatic intrinsic plasticity.

## How learning works

Learning is expressed through local plasticity rules rather than external optimization. The current law set includes STDP, synaptic decay, consolidation, receptor specialization, and synaptic scaling.

## How structure changes

The network is allowed to grow and shrink through synaptic pruning, synaptic growth, neuron splitting, a neonatal high-sensitivity phase, and multiple death pathways such as silence, aging, and energy starvation.

## How energy flows

Energy is not an implementation detail. It is a conserved resource that constrains the size and behavior of the system. Neurons compete for energy from a global pool, and metabolism determines whether the universe can sustain growth or falls into starvation.

## Boundary rules

External input enters the universe through transducers, while outputs are produced through read-only effectors. Observation is explicitly separated from intervention: observers can measure the universe, but should not modify it.

## Meta-rules

The laws are required to remain universal, local, causal, reproducible, and open to extension. This is the main safeguard against patch-driven design.
