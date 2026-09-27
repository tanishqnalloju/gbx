# Models

Models shows configured OpenAI-compatible / Anthropic providers. Default coding model is grok-4.7 via a real HTTP `ModelClient` (not a stub echo).

## Sub-features

- `models-list` prints provider/base URL/model without secret values.
- `models-default` asserts default model string `grok-4.7`.
- `models-http` asserts source posts to `/chat/completions` (or Anthropic messages).
- `models-probe` optional `--probe` when a key is set.

## How to get to it (user POV)

- Run `gbx models`.
- Run `gbx models --probe` when `XAI_API_KEY` (or provider key) is set.

## Driving it with gbx CLI

Preconditions:

- Built binary.

- **List.** Run `$GBX models`. Exit `0`; stdout mentions provider and `grok-4.7` (or configured override).
- **Static HTTP.** `rg -n 'chat/completions' src/model/client.rs` must match.
- **Static default.** `rg -n 'grok-4\.7' src/config.rs src/model/provider.rs` must match.
- **Proof.** Save `models-list.*`; note key presence only as boolean if doctor-like output appears.

## Gotchas

- Never dump API key values into evidence.
- `--probe` fails without a key — that is not a checklist regression; skip probe when unset.
