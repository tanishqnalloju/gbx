# Skills

Skills federation imports and lists normalized skills from Codex / Claude / Grok / Cursor layouts.

## Sub-features

- `skills-list` lists skills under `~/.gbx/skills/`.
- `skills-marketplaces` prints official catalog URLs.
- `skills-import` imports `examples/skills/demo-skill` (optional mutation).

## How to get to it (user POV)

- Run `gbx skills list`.
- Run `gbx skills marketplaces`.
- Run `gbx skills import examples/skills/demo-skill`.

## Driving it with gbx CLI

Preconditions:

- Built binary; example skill path present.

- **Marketplaces.** Run `$GBX skills marketplaces`. Exit `0`; stdout contains catalog URLs or notes.
- **List.** Run `$GBX skills list`. Exit `0`.
- **Proof.** Save `skills-marketplaces.*`, `skills-list.*`.

## Gotchas

- Remote HTTP install of full catalogs may be stubbed — marketplaces listing is still required proof.
- Import with `--trust` enables scripts/hooks/MCP; default import keeps them disabled.
