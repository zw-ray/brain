# Constraints

This page summarizes [CONSTRAINTS.md](../../CONSTRAINTS.md) for English readers.

## Core idea

Every code change in Brain should be treated as a change to the laws of a universe, not as a patch for an isolated symptom.

## What is allowed

Allowed changes adjust general-purpose mechanisms such as energy flow, plasticity, wave propagation, structural evolution, and observation rules, as long as the change remains universal and law-like.

## What is forbidden

Forbidden changes hard-code outcomes for a specific task, stimulus, or benchmark. If a fix only makes one scenario look better without improving the underlying law, it is considered a patch and should be rejected.

## Practical rule

Before changing code, ask: “Am I modifying a general rule that any entity would obey, or am I forcing the system toward a desired result?” If the answer is the latter, the change is out of scope.

## Review implication

A good pull request explains which law is being refined, why the old rule was insufficient, and how the new rule remains local, causal, and reusable across scenarios.
