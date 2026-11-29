# ADR-0001: Workspace and crate boundaries

Status: accepted (M1)

## Context
Stages must be improvable in isolation, also by tools that only see part of the code.

## Decision
Cargo workspace with `mrc-core` (types, traits, config, registry, pipeline; no I/O), `mrc-segment`, `mrc-codecs`, `mrc-io`, `mrc-pdf`, `mrc-engine` (facade: registers all stages, profiles, file processing), `mrc-cli`; later `mrc-eval`, `mrc-gui`.
`mrc-io` and `mrc-engine` are additions to the original list: `mrc-io` keeps `mrc-core` free of I/O; `mrc-engine` avoids a dependency cycle (core would otherwise need to know all implementations) and keeps CLI and GUI thin.

## Consequences
Implementation crates depend only on `mrc-core`. CLI/GUI depend only on `mrc-engine` (+ core types).
