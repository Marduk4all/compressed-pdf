# ADR-0001: Workspace and crate boundaries

Status: accepted (M1)

## Context
Stages must be improvable in isolation, also by tools that only see part of the code.

## Decision
Cargo workspace with `tiu-compressed-pdf-core` (types, traits, config, registry, pipeline; no I/O), `tiu-compressed-pdf-segment`, `tiu-compressed-pdf-codecs`, `tiu-compressed-pdf-io`, `tiu-compressed-pdf-pdf`, `tiu-compressed-pdf-engine` (facade: registers all stages, profiles, file processing), `tiu-compressed-pdf-cli`; later `tiu-compressed-pdf-eval`, `tiu-compressed-pdf-gui`.
`tiu-compressed-pdf-io` and `tiu-compressed-pdf-engine` are additions to the original list: `tiu-compressed-pdf-io` keeps `tiu-compressed-pdf-core` free of I/O; `tiu-compressed-pdf-engine` avoids a dependency cycle (core would otherwise need to know all implementations) and keeps CLI and GUI thin.

## Consequences
Implementation crates depend only on `tiu-compressed-pdf-core`. CLI/GUI depend only on `tiu-compressed-pdf-engine` (+ core types).
