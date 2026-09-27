# ACP

ACP connects Codex / Claude / Grok over Agent Client Protocol stdio. Users list backends and run doctor without printing secrets.

## Sub-features

- `acp-list` shows configured backends and binary resolve hints.
- `acp-doctor` checks node/npx/grok + env key presence (values never printed).
- `acp-grok-flag-order` ensures `--always-approve` is never after `stdio` in launch args.
- `acp-connect` optional live connect (needs backend installed + keys).

## How to get to it (user POV)

- Run `gbx acp list`.
- Run `gbx acp doctor`.
- Run `gbx acp connect grok --prompt "…"` when Grok CLI is available.

## Driving it with gbx CLI

Preconditions:

- Built binary.

- **List.** Run `$GBX acp list`. Exit `0`.
- **Doctor.** Run `$GBX acp doctor`. Exit `0`; output must not contain raw key material.
- **Flag order (static).** Confirm `src/acp/backends/grok.rs` pushes `--always-approve` before `stdio`, and unit test `flag_order_always_approve_and_model` exists (`cargo test flag_order_always_approve`).
- **Proof.** Save `acp-list.*`, `acp-doctor.*`.

## Gotchas

- Live `connect` is environment-dependent; list/doctor + flag-order static check are the required proofs.
- User-overridden `args` in config bypass the builder — note that in evidence if testing custom configs.
