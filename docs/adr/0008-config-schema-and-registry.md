# ADR-0008: Configuration schema and stage registry

Status: accepted (M1)

`Config` (versioned, `deny_unknown_fields`, every field has a default) selects each stage by name: `{ name = "...", params = { ... } }`. Each stage parses its own `params` into its own struct, so adding a stage never changes `Config`. Factories are registered by name in `Registry` (one `BTreeMap` per trait). `Config::from_toml/from_json` run migrations up to `CONFIG_VERSION`.
The effective configuration is embedded in every PDF as JSON (Catalog `/PieceInfo /TIUCompressedPDF /Private`).
