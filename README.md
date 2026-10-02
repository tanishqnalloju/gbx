# gbx

**gbx** is a local Rust CLI/harness that:

1. **Connects over ACP** to Codex, Claude Code, and Grok as coding-agent backends
2. **Imports skills and plugin packs** from Codex, Claude, Grok Build, and Cursor official layouts / marketplaces
3. **Owns** custom YAML harnesses, modes, and Jev gates for orchestration

It is **not** a standalone Codex / Claude / Grok Build clone. Backends stay upstream; gbx is the hub.

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│  gbx CLI                                                │
│  ┌─────────────┐  ┌──────────────┐  ┌────────────────┐ │
│  │ ACP client  │  │ Skills store │  │ Harness / Mode │ │
│  │ (stdio RPC) │  │ ~/.gbx/skills│  │ + Jev gates    │ │
│  └──────┬──────┘  └──────────────┘  └───────┬────────┘ │
└─────────┼───────────────────────────────────┼──────────┘
          │ initialize → session/new → prompt │
          ▼                                   ▼
   Codex / Claude / Grok              TypeSafe System One
   (@…/codex-acp, @…/claude-agent-acp, `grok agent stdio`)
```

### Four orchestration layers

Keep these separate. Do not collapse them into one "agent" blob.

| Layer | Role | Config |
|-------|------|--------|
| **Model** | Optional OpenAI-compatible client (default xAI Grok) for local stubs / harness steps. Prefer ACP backends for real coding agents. | `model` / `model_base_url`; `XAI_API_KEY` |
| **Harness** | Pluggable agent loop (steps: jev, prompt, tool, subagent, parallel, gate, human + `on_branches`). Built-ins: implement, plan-only, explore, review, research. | `harnesses/builtin/` + `.gbx/harnesses/` / `~/.gbx/harnesses/` / `examples/.gbx/harnesses/` |
| **Mode** | Session permission / capability envelope. Eight built-ins (ask, plan, implement, review, research, auto, always-approve, power stub). | `modes/builtin/` + `.gbx/modes/` YAML |
| **Jev** | Typed questions (noul / choice / score) via TypeSafe System One. **Never** used to generate text, patches, or tool args. | `packs/jev/`; thresholds in config |

- **Mode** → *what am I allowed to do?*
- **Harness** → *what loop do I run?*
- **Jev** → *typed policy questions* (router, tool gate, done). Thresholds live in **gbx**.


## Jev + typesafe-rust-sdk

Jev asks **typed** System One questions (`noul` / `choice` / `score`) for router, tool_gate, and done packs. It never generates text, patches, or tool args.

- **Live path:** the [`typesafe`](https://github.com/tanishqnalloju/typesafe-rust-sdk) Rust SDK when `TYPESAFE_API_KEY` is set (path dependency on `../typesafe-rust-sdk` in this workspace; git fallback: `typesafe = { git = "https://github.com/tanishqnalloju/typesafe-rust-sdk" }`).
- **Missing key:** warn once, use conservative plan+ask defaults (do not crash). Optional `typesafe` CLI remains a fallback.
- **Thresholds** (`noul_allow` / `noul_deny` / `choice_confidence_min`) stay in gbx config.
- **Doctor:** `gbx jev doctor` reports key presence (value never shown); `--probe` dry-runs one noul when a key is set.

## ACP backends

gbx speaks **Agent Client Protocol** over stdio (JSON-RPC 2.0, newline-delimited). Lifecycle:

`initialize` (protocolVersion 1) → optional `authenticate` → `session/new` | `session/load` → `session/prompt` → handle `session/update` notifications → `session/cancel`

Reverse-RPC: `session/request_permission` plus cwd-scoped `fs/read_text_file` / `fs/write_text_file` under `--always-approve` (AllowMutating). Terminal stays denied. `session/cancel` is sent as a notification.

| Backend | Launch | Credentials (never printed by doctor) |
|---------|--------|----------------------------------------|
| **codex** | `npx -y @agentclientprotocol/codex-acp` | `CODEX_API_KEY` / `OPENAI_API_KEY`, optional `CODEX_PATH` |
| **claude** | `npx -y @agentclientprotocol/claude-agent-acp` | `ANTHROPIC_API_KEY`, optional `CLAUDE_CODE_EXECUTABLE` |
| **grok** | `grok agent stdio` `[--always-approve]` `[--no-auto-update]` | `XAI_API_KEY` or `grok login` |

Verified npm names (2026): `@agentclientprotocol/codex-acp`, `@agentclientprotocol/claude-agent-acp`. If a mirror uses a different scope, override `command` / `args` in config.

```bash
gbx acp list
gbx acp doctor          # presence only — no secret values
gbx acp connect codex
gbx acp connect grok --prompt "summarize this repo"
```

## Skills federation

Normalized `Skill` records (name, source, SKILL.md frontmatter/body, origin, license, trust flags). Importers parse real on-disk layouts:

| Source | Paths |
|--------|-------|
| agentskills | canonical `SKILL.md` |
| Codex | `.agents/skills`, plugins, `marketplace.json` |
| Claude | `.claude/skills`, `.claude-plugin/plugin.json` |
| Grok | `.grok/skills`, `.grok-plugin/marketplace.json` |
| Cursor | `.cursor/skills`, `.cursor-plugin/` |

Imported under `~/.gbx/skills/<source>/<name>/`. Scripts / hooks / MCP stay **disabled** unless you pass `--trust`.

```bash
gbx skills marketplaces   # official catalog URLs
gbx skills import ./path/to/skill [--trust]
gbx skills list
```

Remote HTTP install of full catalogs is stubbed (TODO); clone locally then import.

## Plugins

Plugin packs (Cursor `.cursor-plugin/plugin.json`, Claude `.claude-plugin/plugin.json`) bundle many skills — e.g. **pstack** (architect, arena, how, …). gbx stores them under `~/.gbx/plugins/<source>/<id>/` and registers bundled skills so they show up in `gbx skills list` with source `plugin:<id>`.

Scripts / hooks / MCP declared by a plugin stay **disabled** unless you pass `--trust` (same philosophy as skills). Live HTTP marketplace install and running MCP servers from plugins are out of scope for this slice.

```bash
gbx plugins marketplaces
gbx plugins import examples/plugins/mini-plugin
gbx plugins import /path/to/pstack   # local Cursor cache or clone
gbx plugins list
gbx plugins show pstack
gbx skills list                      # includes plugin:pstack/…
```

Example fixture: `examples/plugins/mini-plugin/` (one fake skill).

## Model client

Real HTTP client (not a stub):

| Provider | Default model | Base URL | Key env |
|----------|---------------|----------|---------|
| `xai` (default) | `grok-4.7` | `https://api.x.ai/v1` | `XAI_API_KEY` |
| `openai` | `gpt-4o` | `https://api.openai.com/v1` | `OPENAI_API_KEY` |
| `anthropic` | `claude-sonnet-4-5` | `https://api.anthropic.com` | `ANTHROPIC_API_KEY` |

```bash
gbx models
gbx models --probe   # lists models when a key is set
```

OpenAI-compatible chat (+ optional tools) for xAI/OpenAI; Anthropic Messages API for Claude. Missing keys return an error (no silent echo stub). Coding alternative on xAI: `grok-build-0.1`.

## Built-in modes

First-class session modes (YAML under `modes/builtin/`, embedded and loaded by default):

| Mode | Role |
|------|------|
| `ask` | Read/search/web only; no writes; no mutating bash |
| `plan` | Read/search; write only session `plan.md` until approved |
| `implement` | Default full tools (permission + future Jev tool gate) |
| `review` | Read + git/diff; no product writes; skeptical reviewer |
| `research` | `web_fetch` + read; writes only to research notes |
| `auto` | Like implement; `permission_default: auto` |
| `always-approve` | Skip interactive prompts; still honors deny rules / sandbox |
| `power` | **Stub only** — full YAML shape, no special logic yet |

```bash
gbx modes              # list built-ins (+ project overlays)
gbx modes ask          # show one mode YAML
gbx mode implement     # alias
gbx --mode plan -p "…"
```

## Built-in harnesses

**Modes** set the permission/capability envelope for a session. **Harnesses** define the step loop the runner executes (shared by headless `-p` and the interactive TUI). Built-ins ship as YAML under `harnesses/builtin/` and are embedded like modes; project/user/examples overlays win by name.

| Harness | Role |
|---------|------|
| `implement` | Route → implement prompt → done check |
| `plan-only` | Route → plan prompt → human gate (no product edits) |
| `explore` | Read-only explore prompt + tool scan |
| `review` | Skeptical review prompt → done check |
| `research` | Research prompt + web_fetch/read gather |

```bash
gbx harnesses                 # list built-ins (+ overlays)
gbx harnesses review          # show one harness YAML
gbx --harness review -p "review the auth module"
gbx --harness implement -p "fix the flaky test"
```

`prompt` steps call the real `ModelClient` when an API key is set; otherwise they print a structured skip (keys are never printed). `jev` steps use the live typesafe SDK client when `TYPESAFE_API_KEY` is set; otherwise conservative policy (or `typesafe` CLI if present). `tool` / `subagent` / `gate` / `human` are noop/auto-continue in this slice.

### Session memory / context (JSON trailer)

Assistant replies (ModelClient harness prompts and ACP agent text) may end with a JSON trailer the model manages itself:

```text
Your user-visible answer here.
{"memory":"short durable notes","context":"working set for the next turn"}
```

gbx **parses + strips** the trailer from user-visible output (TUI transcript, headless `-p` text/`visible_reply`, JSON `memory`/`context` fields). Merge policy is **replace** when a key is present (non-empty replaces; empty string clears; omitted key leaves the prior value). State lives on the **in-memory session** only — it is **not** written under `.gbx/sessions/`.

The shared prompt path (harness runner, TUI, headless `-p`, ACP `session/prompt`) tells the model it owns memory/context and includes the current blobs in the system (or prepended) instruction. Harness YAML stays thin; no heavy hand-rolled context pack.

```bash
# Headless: trailer stripped from reply; memory/context appear in JSON output
gbx --harness explore --output-format json -p "…"
# Interactive: memory/context carry across turns in the TUI session
gbx tui
```


## Interactive TUI + headless output

**Interactive (TTY):** with no `-p` and a terminal stdout, `gbx` opens a line-oriented REPL (v1 — transcript + prompt; not a full-screen ratatui UI yet). Or force it:

```bash
gbx tui
gbx tui --mode plan --harness explore
```

Status line shows `mode` / `harness` / model provider. Slash commands:

| Command | Effect |
|---------|--------|
| `/mode <name>` | Switch mode |
| `/harness <name>` | Switch harness |
| `/modes` | List modes |
| `/harnesses` | List harnesses |
| `/quit` | Exit |
| `/help` | Show help |

Type a normal line (no leading `/`) to run the current harness with that prompt. When the active mode’s permission default is `ask`, a simple **y/n approval stub** appears before the run.

**Headless:** `-p` / `--prompt` always runs the harness without the REPL:

```bash
gbx -p "review the auth module"
gbx --harness review --output-format text -p "…"    # default: clean text
gbx --harness review --output-format json -p "…"    # one JSON object (`type: run_result`)
```

`streaming-json` (NDJSON per event) is **TODO** — use `json` for a single final result object. Keys / secrets are never printed.

**Non-TTY** (pipes / CI) without `-p`: prints a short status banner and suggests `gbx tui` or `-p`.

## CLI

```bash
cargo build --release
./target/release/gbx --help

gbx acp doctor
gbx acp connect claude
gbx skills marketplaces
gbx skills import examples/skills/demo-skill
gbx plugins import examples/plugins/mini-plugin
gbx plugins list

gbx tui
gbx --harness review -p "review the auth module"
gbx --output-format json --harness explore -p "map the ACP client"
gbx --harness root-cause -p "fix the flaky test" --mode security-review
gbx modes
gbx harnesses
gbx jev doctor
gbx jev doctor --probe   # optional noul dry-run when key set
```

## Config

Merge order: defaults → `~/.gbx/config.toml` → `.gbx/config.toml`.

```toml
default_harness = "implement"
model_provider = "xai"
model_base_url = "https://api.x.ai/v1"
model = "grok-4.7"

[jev]
noul_allow = 0.85
noul_deny = 0.85
choice_confidence_min = 0.6

[acp.backends.codex]
enabled = true
command = "npx"
args = ["-y", "@agentclientprotocol/codex-acp"]

[acp.backends.claude]
enabled = true
command = "npx"
args = ["-y", "@agentclientprotocol/claude-agent-acp"]

[acp.backends.grok]
enabled = true
command = "grok"
args = ["agent", "stdio"]
# always_approve = true
# no_auto_update = true
```

## Layout

```
src/acp/            # JSON-RPC client, reverse-RPC stubs, backends, doctor
src/acp/backends/   # codex, claude, grok
src/skills/         # Skill record, frontmatter, importers, store, marketplaces
src/plugins/        # Cursor/Claude plugin packs → ~/.gbx/plugins + skill link
src/harness/, modes/, jev/, policy/, tui/, output.rs
modes/builtin/      # ask, plan, implement, review, research, auto, always-approve, power
harnesses/builtin/  # implement, plan-only, explore, review, research
packs/jev/
examples/.gbx/…
examples/skills/demo-skill/
examples/plugins/mini-plugin/
```

Official ACP Rust crates (`agent-client-protocol`) need rustc ≥ 1.88; this tree targets **rustc 1.85** with a hand-rolled minimal client (`url`/`idna` pinned accordingly).

## Verification

Continuous CLI verification (Builder vs checkout):

- Skill: [`.cursor/skills/verify-gbx/SKILL.md`](.cursor/skills/verify-gbx/SKILL.md) — launch, doctor, drive, evidence, feature map under `features/`
- Script: [`scripts/verify-gbx.sh`](scripts/verify-gbx.sh) — build, `cargo test`, doctor/list commands, filesystem checklist; exits non-zero with a machine-readable FAIL summary
- Evidence: `/workspace/gbx-verify-evidence/` (fallback `target/verify-evidence/`)

```bash
./scripts/verify-gbx.sh
# or: EVIDENCE_DIR=target/verify-evidence ./scripts/verify-gbx.sh
```

Checklist asserted by the script: eight builtin modes (incl. power stub), five harness builtins, real ModelClient HTTP (`/chat/completions`), default model `grok-4.7`, Grok `--always-approve` never after `stdio`, plugins module+CLI, `typesafe` path/git dep, `cargo test` green.

## Out of scope (current)

Full IDE-quality TUI polish (v1 is a line-oriented REPL), live marketplace HTTP install of all catalogs, running MCP servers from plugins inside gbx, real tool/subagent execution inside harness steps, real permission UI, power-mode logic (YAML stub only).

## Develop

```bash
cargo build
cargo test
cargo run -- acp doctor
cargo run -- skills marketplaces
cargo run -- plugins import examples/plugins/mini-plugin
cargo run -- harnesses
cargo run -- --harness explore -p "map the ACP client"
cargo run -- --output-format json -p "hi"
cargo run -- tui
```
