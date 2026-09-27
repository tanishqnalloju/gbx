# gbx verification map

This directory is the maintained source for verifying user-facing gbx CLI behavior. Read the index before driving, then use the matching feature file as the recipe.

## Baseline preconditions

- Repo root is the gbx checkout; `cargo build -q` succeeds.
- `GBX=./target/debug/gbx` (or absolute path to that binary).
- Evidence dir: `/workspace/gbx-verify-evidence/` (create if missing) or `target/verify-evidence/`.
- Prefer headless doctor/list commands; do not require live API keys for the checklist pass.
- Never drive a TUI session owned by another agent; stay on CLI subcommands.

## Driving conventions

- Start every recipe from a freshly built binary unless noted.
- Treat every command as literal; keep flags unchanged.
- Capture cmd / stdout / stderr / exit for each step under the evidence dir.
- Secrets (`XAI_API_KEY`, `TYPESAFE_API_KEY`, etc.) must never appear in artifacts — doctor already redacts; do not `echo` env values.

## Proof and skip reporting

- CLI proof includes command, stdout, stderr, and exit code.
- Mutation proof (import) includes a follow-up `list`/`show` that names the installed id.
- Record the feature ID with every artifact filename prefix.
- Report an unreachable path with the attempted command and unmet precondition (e.g. missing binary).
- Do not report a skipped entry point as verified through a different path.

## Feature entry contract

Each feature file starts with an H1 and one paragraph of user-visible behavior, then exactly four H2s: `Sub-features`, `How to get to it (user POV)`, `Driving it with gbx CLI`, `Gotchas`.

## Features

- [Modes](./modes.md) — list and show eight builtin permission envelopes including power stub.
- [Harnesses](./harnesses.md) — list and show builtin loops (implement, plan-only, explore, review, research).
- [Models](./models.md) — show configured providers; default grok-4.7; real HTTP client.
- [ACP](./acp.md) — list backends, doctor binaries/keys, connect shape (no secret values).
- [Plugins](./plugins.md) — list / import / show / marketplaces for plugin packs.
- [Jev](./jev.md) — typed System One doctor; typesafe SDK wiring.
- [Skills](./skills.md) — list / import / marketplaces for skill federation.
