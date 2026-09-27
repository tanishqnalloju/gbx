---
name: verify-gbx
description: "Drive the gbx CLI the way a user does and capture proof. Use when verifying modes, harnesses, models, ACP, plugins, Jev, or skills against main, or when asked to run the gbx verification loop."
---

# Verify gbx

Project-local verification skill for **gbx** — a Rust CLI/ACP hub. Surface is the `gbx` binary (not the TUI). Drive real clap subcommands; capture stdout/stderr/exit codes under an evidence directory.

## Launch

From the repo root (`/workspace/gbx` or the checkout root):

```bash
cargo build -q
GBX=./target/debug/gbx
```

Ready when `./target/debug/gbx --help` exits 0. There is no long-lived server — each drive is a short-lived CLI invocation. Teardown is implicit (process exits). Do not kill by process name.

Optional helper (preferred for a full pass):

```bash
./scripts/verify-gbx.sh
# or: EVIDENCE_DIR=/workspace/gbx-verify-evidence ./scripts/verify-gbx.sh
```

## Doctor

Run these read-only checks before trusting a drive. Values of secrets must never appear in evidence.

```bash
cargo test -q
$GBX acp doctor
$GBX models
$GBX modes
$GBX harnesses
$GBX plugins list
$GBX jev doctor
```

Also assert the filesystem checklist (script does this): eight `modes/builtin/*.yaml` including `power.yaml`; harness builtins `implement`, `plan-only`, `explore`, `review`, `research`; `ModelClient` posts to `/chat/completions` (not stub-only); default model `grok-4.7`; Grok launch args never put `--always-approve` after `stdio`; `src/plugins/` + CLI; `typesafe` path or git dep in `Cargo.toml`.

## Drive

Exercise real CLI paths from the [features map](features/README.md). Prefer:

```bash
$GBX modes
$GBX modes power
$GBX harnesses
$GBX harnesses explore
$GBX models
$GBX acp list
$GBX acp doctor
$GBX plugins list
$GBX plugins marketplaces
$GBX skills list
$GBX skills marketplaces
$GBX jev doctor
$GBX --harness explore -p "map the ACP client" --output-format json   # may need keys; capture exit
```

Do not open a conflicting TUI PR while another agent owns TUI files (`src/tui/**`, `src/output.rs`). Prefer CLI-only drives.

## Evidence

Default: `/workspace/gbx-verify-evidence/` (fallback `target/verify-evidence/`). For each command save:

- `<name>.cmd.txt` — exact command
- `<name>.stdout.txt` / `<name>.stderr.txt`
- `<name>.exit.txt` — numeric exit code
- `summary.json` — machine-readable pass/fail list from `scripts/verify-gbx.sh`

Proof standards: real user CLI paths; capture action + resulting stdout/exit; side effects (imported skill/plugin under `~/.gbx/` only when intentionally testing import — prefer list/doctor otherwise); never paste API key values.

## Cleanup

Leave evidence in place. Remove only scratch imports you created under `~/.gbx/` during a drive. Never `killall gbx`. Do not delete `/workspace/gbx-verify-evidence/`.

## Helpers

```bash
./scripts/verify-gbx.sh
```

Exits non-zero with a FAIL list on stdout and writes `summary.json` into the evidence dir. See [features/README.md](features/README.md) for per-feature recipes.
