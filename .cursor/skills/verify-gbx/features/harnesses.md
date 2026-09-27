# Harnesses

Harnesses are pluggable agent loops. Users list builtins and inspect one by name.

## Sub-features

- `harnesses-list` prints discovered harnesses.
- `harnesses-show` prints one harness by name.
- `harnesses-builtin-five` requires implement, plan-only, explore, review, research on disk.
- `harnesses-run` optional headless `-p` with `--harness <name>` (may need model/ACP keys).

## How to get to it (user POV)

- Run `gbx harnesses` or `gbx harness <name>`.
- Run `gbx --harness explore -p "…"`.
- Inspect `harnesses/builtin/*.yaml`.

## Driving it with gbx CLI

Preconditions:

- Built binary; evidence dir writable.

- **List.** Run `$GBX harnesses`. Exit `0`; stdout includes implement, plan-only, explore, review, research.
- **Show explore.** Run `$GBX harnesses explore`. Exit `0`.
- **Filesystem.** Assert `harnesses/builtin/{implement,plan-only,explore,review,research}.yaml`.
- **Proof.** Save `harnesses-list.*` and `harnesses-explore.*`.

## Gotchas

- Full harness execution may call model/ACP — treat live `-p` runs as optional when keys are absent; list/show are the required proof for CI checklist.
- Do not confuse harness names with mode names (both have `implement` / `review` / `research`).
