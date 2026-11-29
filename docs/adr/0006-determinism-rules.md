# ADR-0006: Determinism rules

Status: accepted (M1)

Same input + same configuration → bit-identical PDF, independent of thread count and (goal) platform.

Rules:
1. Hot paths use integer arithmetic. Floats only with IEEE-exact operations (+ − × ÷ √); no `powf/exp/ln` from libm in the pipeline.
2. No `HashMap` iteration in output paths; use `BTreeMap` or sorted `Vec`.
3. Parallelism only across pages; results are collected by page index.
4. No clock, no randomness (seeded RNG only, seed from config).
5. PDF: no dates, content-derived `/ID`.

Checked by `deterministic_output` test and by comparing `-j1` vs `-j8` output hashes.
