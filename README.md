# gbx

**gbx** is a terminal coding agent (phase-1 scaffold). Single Rust binary. Shape only — execution engine, real sandbox, full TUI, and ACP are stubs.

## Four layers

Keep these separate. Do not collapse them into one “agent” blob.

| Layer | Role | Config |
|-------|------|--------|
| **Model** | OpenAI-compatible client (default xAI Grok). Generates plans, code, and tool arguments. | `model` / `model_base_url` in config; `XAI_API_KEY` or `OPENAI_API_KEY` |
| **Harness** | Pluggable agent loop (steps: jev, prompt, tool, subagent, parallel, gate, human). | `.gbx/harnesses/` and `~/.gbx/harnesses/` YAML |
| **Mode** | Session permission / capability envelope (ask, plan, implement, review, research). | `.gbx/modes/` YAML |
| **Jev** | Typed questions (noul / choice / score) over a state document via TypeSafe System One. **Never** used to generate text, patches, or tool args. | packs in `packs/jev/`; thresholds in config |

### Modes vs harnesses vs Jev

- **Mode** answers: *what am I allowed to do in this session?* (tools allow/deny, permission default, whether a plan is required, which Jev gates run).
- **Harness** answers: *what loop do I run?* (ordered steps, stop condition, sandbox hint, optional model/effort).
- **Jev** answers: *typed policy questions* (which harness, allow this tool?, are we done?). Thresholds (`noul_allow`, `noul_deny`, `choice_confidence_min`) live in **gbx**, not in the TypeSafe service.

Default harness: `auto-router`. Default thresholds: `noul_allow >= 0.85`, `noul_deny >= 0.85`, `choice_confidence_min = 0.6`.

## Jev / TypeSafe

1. Prefer local `typesafe` CLI.
2. Else HTTP `POST https://api.typesafe.ai/v1/systemone` with `TYPESAFE_API_KEY`.
3. If neither is available: **conservative plan+ask defaults**, warn once, do not crash.
4. State/question payloads go under `$TMPDIR`. Never print or commit secrets.

Jev is required (stubbed with policy + mocks in phase-1) for:

- Task router
- Tool gate
- Done / verify gate (optional prompt screen)

## CLI

```bash
cargo build --release
./target/release/gbx --help

gbx -p "fix the flaky test" --mode security-review --harness root-cause
gbx --sandbox workspace --output-format text
gbx --always-approve -p "…"

gbx agent stdio          # ACP/stdio stub
gbx modes                # list modes
gbx modes security-review
gbx harnesses
gbx jev doctor           # typesafe CLI / env key presence (no secrets printed)
```

## Config

Merge order: defaults → `~/.gbx/config.toml` → `.gbx/config.toml`.

```toml
default_harness = "auto-router"
model_base_url = "https://api.x.ai/v1"
model = "grok-4"

[jev]
noul_allow = 0.85
noul_deny = 0.85
choice_confidence_min = 0.6
```

## Layout

```
src/main.rs, lib.rs, cli.rs, config.rs, session.rs
src/model/          # OpenAI-compatible stub
src/tools/          # read write edit glob grep bash web_fetch todo subagent stubs
src/permission.rs, sandbox.rs
src/jev/            # typesafe CLI → HTTP; packs; doctor
src/policy/         # router, tool_gate, done_gate
src/modes/, harness/
src/tui/, acp/      # empty stubs
packs/jev/          # router.json, tool_gate.json, done.json
examples/.gbx/modes/security-review.yaml
examples/.gbx/harnesses/root-cause.yaml
tests/              # mocked policy fixtures
```

## Out of scope (phase-1)

Full TUI, full harness execution engine, real sandbox, ACP, real model streaming — stubs + types + docs only.

## Develop

```bash
cargo build
cargo test
cargo run -- jev doctor
```
