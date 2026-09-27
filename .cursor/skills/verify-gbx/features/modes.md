# Modes

Modes are session permission / capability envelopes. Users list builtins and inspect one by name (including the power stub).

## Sub-features

- `modes-list` prints all discovered modes (builtin + project).
- `modes-show` prints one mode YAML summary by name.
- `modes-builtin-eight` requires ask, plan, implement, review, research, auto, always-approve, power on disk.

## How to get to it (user POV)

- Run `gbx modes`.
- Run `gbx modes <name>` (alias: `gbx mode <name>`).
- Inspect `modes/builtin/*.yaml` in the repo.

## Driving it with gbx CLI

Preconditions:

- `cargo build -q` done; `GBX=./target/debug/gbx`.
- Evidence dir writable.

- **List modes.** Run `$GBX modes`. Exit `0`; stdout names at least the eight builtins.
- **Show power stub.** Run `$GBX modes power`. Exit `0`; stdout mentions power.
- **Filesystem.** Assert files exist: `modes/builtin/{ask,plan,implement,review,research,auto,always-approve,power}.yaml`.
- **Proof.** Save stdout/exit under `modes-list.*` and `modes-power.*`.

## Gotchas

- `power` is a YAML stub only — do not require live power-mode logic.
- Project `.gbx/modes/` can shadow names; prefer asserting builtin paths for the checklist.
