# gbx

[![CI](https://github.com/tanishqnalloju/gbx/actions/workflows/ci.yml/badge.svg)](https://github.com/tanishqnalloju/gbx/actions/workflows/ci.yml)

**gbx** is a terminal coding-agent CLI and orchestration hub. It connects to coding agents (Codex, Claude Code, Grok) over the Agent Client Protocol (ACP), imports skills and plugin packs from several ecosystems, and runs your tasks through pluggable **harnesses** and **modes**, with typed policy decisions from **Jev** (TypeSafe System One).

Use it interactively (`gbx`) or headless (`gbx -p "..."`). Backends stay upstream; gbx is the hub that routes and gates their work.

## Quickstart

Requires Rust 1.85+ and `git`. The `typesafe` dependency is fetched from GitHub.

```bash
git clone https://github.com/tanishqnalloju/gbx
cd gbx
cargo build --release
./target/release/gbx --help
```

Optional credentials (never printed by gbx): `XAI_API_KEY` (model), `TYPESAFE_API_KEY` (Jev), and the ACP backend keys listed below. Without `TYPESAFE_API_KEY`, Jev gates fall back to conservative plan + ask defaults and gbx warns once.

```bash
gbx                                   # interactive line REPL (TTY)
gbx tui --mode plan                   # same, with a starting mode
gbx -p "review the auth module"       # headless one-shot
gbx --harness review -p "..."         # pick a harness
gbx --mode plan -p "..."              # pick a mode
gbx -p "..." --output-format json     # single JSON result
gbx modes                             # list modes
gbx harnesses                         # list harnesses
gbx jev doctor                        # Jev/key status (values never shown)
gbx acp doctor                        # ACP backend status
```

## Architecture

Four separate layers. They are not collapsed into one "agent" blob.

```mermaid
flowchart TD
    U["User: TUI or gbx -p"] --> H
    subgraph H["Harness layer: the agent loop for a task class (steps, tools, stop conditions)"]
        M["Mode layer: what this turn may do (capability + permission)"]
    end
    H -->|"prompts, plans, code, tool-call args"| MOD["Model layer: coding model (Grok default; OpenAI, Anthropic, local) or ACP backend"]
    H -->|"state document + typed questions"| J["Decision layer: Jev (TypeSafe System One)"]
    J -->|"noul / choice / score"| P["Policy in gbx code: thresholds, escalate to human"]
    P --> H
```

| Layer | Role | Config |
|-------|------|--------|
| **Model** | Generates plans, code, explanations, and tool-call arguments. Default coding model is Grok (OpenAI-compatible xAI); OpenAI, Anthropic, local OpenAI-compatible, or an ACP backend. | `model_provider`, `model`, `model_base_url` |
| **Harness** | Pluggable agent loop: steps (`jev`, `prompt`, `tool`, `subagent`, `parallel`, `gate`, `human`) plus `on_branches`. Shared by headless and the TUI. | `harnesses/builtin/`, `.gbx/harnesses/`, `~/.gbx/harnesses/` |
| **Mode** | Orthogonal to the harness: the session's capability and permission envelope. | `modes/builtin/`, `.gbx/modes/` |
| **Jev** | Answers typed questions (`noul`, `choice`, `score`) about a state document the harness assembled. Used for routing, tool gating, and done/verify checks. **Jev never writes code, plans, text, or tool arguments.** | `packs/jev/`; thresholds in `[jev]` |

- **Mode** → *what am I allowed to do?*
- **Harness** → *what loop do I run?*
- **Jev** → *typed policy questions*. Thresholds live in gbx, not in Jev.

## Jev

Jev asks typed System One questions for the router, tool-gate, and done packs.

- **Live path:** the [`typesafe`](https://github.com/tanishqnalloju/typesafe-rust-sdk) Rust SDK (git dependency) when `TYPESAFE_API_KEY` is set. An optional `typesafe` CLI is a fallback.
- **Missing key:** warn once, use conservative plan + ask defaults (does not crash).
- **Thresholds** (`noul_allow`, `noul_deny`, `choice_confidence_min`) stay in gbx config. Near-0.5 or low-confidence answers escalate.
- **Doctor:** `gbx jev doctor`; `--probe` dry-runs one noul when a key is set.

## ACP backends

gbx speaks **Agent Client Protocol** over stdio (JSON-RPC 2.0, newline-delimited):

`initialize` → optional `authenticate` → `session/new` | `session/load` → `session/prompt` → `session/update` notifications → `session/cancel`

Reverse RPC: `session/request_permission`, plus cwd-scoped `fs/read_text_file` / `fs/write_text_file` under `--always-approve`. Terminal access is denied.

| Backend | Launch | Credentials |
|---------|--------|-------------|
| **codex** | `npx -y @agentclientprotocol/codex-acp` | `CODEX_API_KEY` / `OPENAI_API_KEY`, optional `CODEX_PATH` |
| **claude** | `npx -y @agentclientprotocol/claude-agent-acp` | `ANTHROPIC_API_KEY`, optional `CLAUDE_CODE_EXECUTABLE` |
| **grok** | `grok agent stdio` `[--always-approve]` `[--no-auto-update]` | `XAI_API_KEY` or `grok login` |

```bash
gbx acp list
gbx acp doctor
gbx acp connect codex
gbx acp connect grok --prompt "summarize this repo"
```

`gbx agent stdio` exists as a legacy alias and currently only points to `gbx acp connect`; acting as an ACP server for editor embedding is **not implemented yet**.

## Skills federation

Normalized `Skill` records imported from on-disk layouts:

| Source | Paths |
|--------|-------|
| agentskills | canonical `SKILL.md` |
| Codex | `.agents/skills`, plugins, `marketplace.json` |
| Claude | `.claude/skills`, `.claude-plugin/plugin.json` |
| Grok | `.grok/skills`, `.grok-plugin/marketplace.json` |
| Cursor | `.cursor/skills`, `.cursor-plugin/` |

Imported under `~/.gbx/skills/<source>/<name>/`. Scripts, hooks, and MCP stay **disabled** unless you pass `--trust`.

```bash
gbx skills marketplaces
gbx skills import ./path/to/skill [--trust]
gbx skills list
```

Remote HTTP install of full catalogs is stubbed (TODO); clone locally, then import.

## Plugins

Plugin packs (Cursor `.cursor-plugin/plugin.json`, Claude `.claude-plugin/plugin.json`) bundle skills. gbx stores them under `~/.gbx/plugins/<source>/<id>/` and registers bundled skills as `plugin:<id>/…`.

Scripts, hooks, and MCP declared by a plugin stay **disabled** unless `--trust`. Live HTTP marketplace install and running plugin MCP servers are **stubs / out of scope**.

```bash
gbx plugins marketplaces
gbx plugins import examples/plugins/mini-plugin
gbx plugins import /path/to/plugin-pack
gbx plugins list
gbx plugins show <id>
```

## Model client

Real HTTP client:

| Provider | Default model | Base URL | Key env |
|----------|---------------|----------|---------|
| `xai` (default) | `grok-4.7` | `https://api.x.ai/v1` | `XAI_API_KEY` |
| `openai` | `gpt-4o` | `https://api.openai.com/v1` | `OPENAI_API_KEY` |
| `anthropic` | `claude-sonnet-4-5` | `https://api.anthropic.com` | `ANTHROPIC_API_KEY` |

```bash
gbx models
gbx models --probe   # lists models when a key is set
```

Missing keys return an error (no silent echo stub).

## Built-in modes

| Mode | Role |
|------|------|
| `ask` | Read/search/web only; no writes; no mutating bash |
| `plan` | Read/search; write only session `plan.md` until approved |
| `implement` | Default full tools (permission + Jev tool gate) |
| `review` | Read + git/diff; no product writes; skeptical reviewer |
| `research` | `web_fetch` + read; writes only to research notes |
| `auto` | Like implement; `permission_default: auto` |
| `always-approve` | Skip interactive prompts; still honors deny rules and sandbox |
| `power` | **Stub only**: YAML shape exists, no special logic yet |

```bash
gbx modes
gbx modes ask
gbx mode implement     # alias
```

## Built-in harnesses

| Harness | Role |
|---------|------|
| `implement` | Route → implement prompt → done check |
| `plan-only` | Route → plan prompt → human gate (no product edits) |
| `explore` | Read-only explore prompt + tool scan |
| `review` | Skeptical review prompt → done check |
| `research` | Research prompt + web_fetch/read gather |

```bash
gbx harnesses
gbx harnesses review
gbx --harness review -p "review the auth module"
```

`prompt` steps call the real `ModelClient` when an API key is set; otherwise they print a structured skip. `jev` steps use the typesafe SDK when `TYPESAFE_API_KEY` is set; otherwise conservative policy. `tool`, `subagent`, `gate`, and `human` steps are **noop / auto-continue** in the current version.

User-defined harnesses: `examples/.gbx/harnesses/root-cause.yaml`. User-defined mode: `examples/.gbx/modes/security-review.yaml`.

### Session memory / context (JSON trailer)

Assistant replies may end with a JSON trailer that the model manages itself:

```text
Your user-visible answer here.
{"memory":"short durable notes","context":"working set for the next turn"}
```

gbx parses and strips the trailer from visible output. Merge policy is **replace**: a present non-empty value replaces, an empty string clears, an omitted key keeps the prior value. State lives on the in-memory session only; it is not written under `.gbx/sessions/`.

The next prompt tells the model it owns memory/context and includes the current blobs. Harness YAML stays thin.

```bash
gbx --harness explore --output-format json -p "…"   # includes memory / context / visible_reply
```

## Interactive TUI + headless output

With no `-p` on a TTY, `gbx` opens a line-oriented REPL (transcript + prompt; not a full-screen UI yet).

| Command | Effect |
|---------|--------|
| `/mode <name>` | Switch mode |
| `/harness <name>` | Switch harness |
| `/modes` | List modes |
| `/harnesses` | List harnesses |
| `/quit` | Exit |
| `/help` | Show help |

A line without a leading `/` runs the current harness. When the mode's permission default is `ask`, a simple y/n approval stub appears before the run.

```bash
gbx -p "review the auth module"
gbx --harness review --output-format text -p "…"
gbx --harness review --output-format json -p "…"
```

`streaming-json` (NDJSON per event) is **TODO**. Session **save, rewind, and compact are stubs**. Non-TTY without `-p` prints a short status banner.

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
src/acp/            # JSON-RPC client, reverse RPC, backends, doctor
src/skills/         # Skill record, importers, store, marketplaces
src/plugins/        # plugin packs → ~/.gbx/plugins + skill link
src/harness/        # harness runner
src/modes/          # modes
src/jev/, src/policy/   # Jev client + router / tool / done policy
src/model/          # model client
src/tui/, src/output.rs
modes/builtin/      # eight modes (power is a stub)
harnesses/builtin/  # five harnesses
packs/jev/          # router, tool_gate, done question packs
examples/           # custom mode/harness, demo skill, mini plugin
scripts/verify-gbx.sh
```

The official ACP Rust crate needs rustc ≥ 1.88; this tree targets **rustc 1.85** with a minimal hand-rolled client (`url` / `idna` pinned accordingly).

## Verification

```bash
./scripts/verify-gbx.sh
# evidence goes to ${TMPDIR:-/tmp}/gbx-verify-evidence by default; override with EVIDENCE_DIR=...
```

The script builds, runs `cargo test`, exercises doctor/list commands, and checks built-in modes, harnesses, the model client, and the `typesafe` dependency. It exits non-zero with a machine-readable FAIL summary. CI runs `cargo test` on push to `main` and on pull requests.

## Known stubs / out of scope

- `power` mode: YAML stub only.
- Live marketplace HTTP install of skill/plugin catalogs.
- Running MCP servers from plugins.
- Real tool / subagent execution inside harness steps.
- Full permission UI (TUI has a y/n stub).
- `streaming-json` output.
- Session rewind / compact.
- Full-screen TUI (v1 is a line-oriented REPL).

## License

[MIT](LICENSE)
