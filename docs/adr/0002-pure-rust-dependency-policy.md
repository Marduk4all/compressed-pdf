# ADR-0002: Pure-Rust dependency policy

Status: accepted (M1)

## Decision
Only pure-Rust crates with permissive licenses (MIT/Apache-2.0/Zlib/BSD). No C/C++ via FFI, no external programs. Each crate is listed in `PLAN.md` §2 with reason and alternative.
Runtime dependencies in M1: serde, serde_json, toml, thiserror, miniz_oxide, jpeg-encoder, zune-jpeg (0.4), png, tiff, rayon, sha2, clap, log, env_logger.
Dev-only: lopdf (independent parser in tests), insta (golden files).

## Consequences
The CLI can be linked fully statically (musl). The GUI will use OS-provided window/graphics libraries only.
