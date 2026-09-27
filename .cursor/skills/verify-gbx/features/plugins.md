# Plugins

Plugins import Cursor/Claude plugin packs, store them under `~/.gbx/plugins/`, and surface bundled skills.

## Sub-features

- `plugins-list` lists installed plugins.
- `plugins-marketplaces` prints known marketplace notes.
- `plugins-import` imports `examples/plugins/mini-plugin` (optional mutation).
- `plugins-module` asserts `src/plugins/` + CLI wiring exist.

## How to get to it (user POV)

- Run `gbx plugins list`.
- Run `gbx plugins marketplaces`.
- Run `gbx plugins import examples/plugins/mini-plugin`.
- Run `gbx plugins show <id>`.

## Driving it with gbx CLI

Preconditions:

- Built binary; example plugin path present.

- **List.** Run `$GBX plugins list`. Exit `0`.
- **Marketplaces.** Run `$GBX plugins marketplaces`. Exit `0`.
- **Module.** Assert `src/plugins/mod.rs` exists and `Cargo`/CLI expose `Plugins` subcommand (`$GBX plugins --help`).
- **Proof.** Save `plugins-list.*`, `plugins-marketplaces.*`, `plugins-help.*`.

## Gotchas

- Import mutates `~/.gbx/plugins/`; clean up test imports if you create them.
- Bundled skills appear under `gbx skills list` with source `plugin:<id>` after import.
