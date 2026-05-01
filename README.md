# Morphica

Morphica is a Rust terminal UI for morphological analysis: it turns a stuck decision into an explicit option space before you choose a plan. Instead of scoring two obvious alternatives, Morphica helps you define decision dimensions, possible values, cross-consistency rules, viable configuration paths, plausible islands, and an exportable option-space receipt.

Built from spec `~/specs/161-morphica-morphological-analysis-decision-option-space.md` for the tournament slot **Rust + TUI**.

## Why it exists

People often frame decisions as binaries: quit or stay, buy or wait, launch or postpone. Morphological analysis asks a better upstream question: what are the dimensions of this problem, what values are possible for each dimension, and which combinations are impossible in real life?

Morphica makes that process local-first and deterministic:

- define a decision case as JSON;
- generate all configuration paths from parameter/value combinations;
- prune impossible paths through Cross-Consistency Assessment rules;
- preserve tension and dominated paths instead of forgetting them;
- surface sensitivity drivers showing which dimension changes the option space most;
- export a decision receipt for the selected configuration.

## Install

```bash
cargo install --path .
```

For local development:

```bash
cargo build --release
cargo test
```

## Usage

Print a starter case:

```bash
morphica sample > evenings.json
```

Analyze the built-in sample:

```bash
morphica analyze --sample --limit 5
```

Analyze your own decision JSON:

```bash
morphica analyze --input evenings.json
```

Emit machine-readable analysis:

```bash
morphica analyze --input evenings.json --json
```

Launch the TUI:

```bash
morphica tui --input evenings.json
```

In non-TTY environments such as CI, `morphica tui` automatically falls back to a text dashboard instead of panicking.

Export an option-space receipt:

```bash
morphica receipt --input evenings.json --path 1
```

## Data model

A decision case contains:

- `title`, `open_question`, context, deadline, emotional temperature;
- `parameters`, each with values and default feasibility/desirability/reversibility/cost scores;
- `rules` between value labels:
  - `Incompatible`: hard-prune paths;
  - `Tension`: keep the path but flag it;
  - `MustPair`: one value requires another.

Value labels must be unique inside a case so consistency rules remain human-readable.

## Architecture

- `src/lib.rs` contains the domain engine: validation, Cartesian field generation, rule application, scoring, dominated-path detection, sensitivity analysis, dashboard rendering, and receipt rendering.
- `src/main.rs` is a thin CLI/TUI wrapper using Clap, Ratatui, and Crossterm.
- `tests/cli.rs` smoke-tests sample generation, text analysis, JSON output, receipt export, custom input, and the non-TTY fallback.

## Test command

```bash
cargo test
```

## Notes and limits

Morphica is not a prediction engine and does not decide what is objectively best. It is a structured reflection tool: it helps you see the option space, name hidden assumptions, reject impossible combinations with reasons, and choose a small reversible experiment.
