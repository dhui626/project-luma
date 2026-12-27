# CLI Reference (Planned & Implemented Specification)

> This document tracks the `luma` CLI contract. Only implemented options are advertised by `luma --help` and `luma algorithms`.

## Core Commands

- `luma <INPUT>... [OPTIONS]` — Develop one or more RAW files or directories.
- `luma info <FILE> [--json]` — Inspect RAW container metadata, sensor tags, and DNG calibration matrices.
- `luma preview <FILE> [-o <OUT>] [--list]` — List or extract embedded camera previews without recompression.
- `luma algorithms [--json]` — List implemented algorithms, supported domains, and defaults.
- `luma presets [--json]` — List built-in and user presets.
- `luma doctor [--json]` — Diagnose environment, CPU features, encoders, and optional external tools.
- `luma benchmark [FILE] [--json]` — Run reproducible stage-by-stage timing benchmarks.
- `luma serve [PATH] [--port 7860] [--open]` — Launch the local offline Web UI.
- `luma completions <SHELL>` — Generate bash/zsh/fish/powershell shell completions.

## Configuration Precedence

```
Built-in Defaults  →  User Config (~/.config/luma/config.toml)  →  Preset  →  Recipe  →  Explicit CLI Flags
```

Resolved recipes record `auto_resolved = true` and exact final parameters so re-running `--recipe` never runs automatic decisions twice.

## Numerical Semantics

- `--exposure <EV>`: Relative exposure adjustment in stops (`-5.0` to `+5.0`, default `0.0`).
- `--temperature <K>`: Absolute target color temperature in Kelvin (`2000` to `25000`).
- `--tint <VAL>`: Green-magenta tint shift (`-100` to `+100`).
- `--warmth <VAL>`: Relative warmth adjustment (`-100` to `+100`).
- `--contrast`, `--highlights`, `--shadows`, `--whites`, `--blacks`, `--saturation`, `--vibrance`, `--clarity`, `--texture`, `--local-contrast`, `--dehaze`: Normalized relative adjustments in `[-100, +100]`.
- `--sharpen`, `--denoise`: `auto`, `off`, or `0..100` strength override.
- `--strength <0..100>`: Rendering mode intensity (default `100` for full mode character; `0` = neutral baseline).
