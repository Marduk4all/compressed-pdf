# ADR-0002: Pure-Rust dependency policy

Status: accepted (M1)

## Decision
Only pure-Rust crates with permissive licenses (MIT/Apache-2.0/Zlib/BSD). No C/C++ via FFI, no external programs. Each crate is listed in `PLAN.md` §2 with reason and alternative.
Runtime dependencies: serde, serde_json, toml, thiserror, miniz_oxide, jpeg-encoder, jpeg-decoder, png, tiff, lopdf (image-PDF input), rayon, sha2, clap, log, env_logger.
Dev-only: insta (golden files), proptest, fax (independent CCITT decoder for cross-checks).

zune-jpeg was replaced by jpeg-decoder (2026-11-29): zune-jpeg 0.4/0.5 mis-decodes valid JPEGs with very short optimized Huffman tables.

## Consequences
The CLI can be linked fully statically (musl). The GUI will use OS-provided window/graphics libraries only.
