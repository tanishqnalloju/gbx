# Jev

Jev asks typed System One questions (noul / choice / score) via the typesafe SDK. Doctor reports key/CLI/packs presence without printing secrets.

## Sub-features

- `jev-doctor` reports key presence and packs.
- `jev-probe` optional `--probe` dry-run when `TYPESAFE_API_KEY` is set.
- `jev-typesafe-dep` asserts `typesafe` path or git dependency in `Cargo.toml`.

## How to get to it (user POV)

- Run `gbx jev doctor`.
- Run `gbx jev doctor --probe`.

## Driving it with gbx CLI

Preconditions:

- Built binary; sibling `../typesafe-rust-sdk` or git dep resolvable for builds.

- **Doctor.** Run `$GBX jev doctor`. Exit `0`.
- **Dep.** `rg -n 'typesafe\s*=' Cargo.toml` matches a `path =` or `git =` entry.
- **Proof.** Save `jev-doctor.*`.

## Gotchas

- Missing `TYPESAFE_API_KEY` must not crash doctor; probe may skip.
- Never capture key values — presence only.
