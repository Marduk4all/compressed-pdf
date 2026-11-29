# ADR-0001: Workspace and crate boundaries

Status: accepted (M1)

## Context
Stages must be improvable in isolation, also by tools that only see part of the code.

## Decision
Cargo workspace with `compressed-pdf-core` (types, traits, config, registry, pipeline; no I/O), `compressed-pdf-segment`, `compressed-pdf-codecs`, `compressed-pdf-io`, `compressed-pdf-pdf`, `compressed-pdf-engine` (facade: registers all stages, profiles, file processing), `compressed-pdf-cli`; later `compressed-pdf-eval`, `compressed-pdf-gui`.
`compressed-pdf-io` and `compressed-pdf-engine` are additions to the original list: `compressed-pdf-io` keeps `compressed-pdf-core` free of I/O; `compressed-pdf-engine` avoids a dependency cycle (core would otherwise need to know all implementations) and keeps CLI and GUI thin.

## Consequences
Implementation crates depend only on `compressed-pdf-core`. CLI/GUI depend only on `compressed-pdf-engine` (+ core types).
