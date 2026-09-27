#!/usr/bin/env bash
# verify-gbx.sh — continuous verification loop for gbx CLI vs this checkout.
# Exits non-zero with a machine-readable FAIL summary when checklist items miss.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

EVIDENCE_DIR="${EVIDENCE_DIR:-/workspace/gbx-verify-evidence}"
if [[ ! -d "$(dirname "$EVIDENCE_DIR")" ]] && [[ ! -w "$(dirname "$EVIDENCE_DIR" 2>/dev/null || echo /)" ]]; then
  EVIDENCE_DIR="$ROOT/target/verify-evidence"
fi
mkdir -p "$EVIDENCE_DIR"
STAMP="$(date +%Y%m%dT%H%M%S)"
RUN_DIR="$EVIDENCE_DIR/run-$STAMP"
mkdir -p "$RUN_DIR"

GBX="${GBX:-$ROOT/target/debug/gbx}"
SUMMARY_JSON="$RUN_DIR/summary.json"
FAILS=()
PASSES=()

pass() { PASSES+=("$1"); echo "PASS  $1"; }
fail() { FAILS+=("$1"); echo "FAIL  $1" >&2; }

capture() {
  # capture <name> -- <cmd...>
  local name="$1"; shift
  [[ "${1:-}" == "--" ]] && shift
  local cmd_file="$RUN_DIR/${name}.cmd.txt"
  local out_file="$RUN_DIR/${name}.stdout.txt"
  local err_file="$RUN_DIR/${name}.stderr.txt"
  local exit_file="$RUN_DIR/${name}.exit.txt"
  printf '%q ' "$@" >"$cmd_file"
  echo >>"$cmd_file"
  set +e
  "$@" >"$out_file" 2>"$err_file"
  local ec=$?
  set -e
  echo "$ec" >"$exit_file"
  return "$ec"
}

echo "=== gbx verify ==="
echo "ROOT=$ROOT"
echo "EVIDENCE=$RUN_DIR"
echo

# --- build ---
echo "--- build ---"
set +e
cargo build -q >"$RUN_DIR/build.stdout.txt" 2>"$RUN_DIR/build.stderr.txt"
BUILD_EC=$?
set -e
echo "$BUILD_EC" >"$RUN_DIR/build.exit.txt"
if [[ $BUILD_EC -eq 0 && -x "$GBX" ]]; then
  pass "build"
else
  fail "build (exit=$BUILD_EC)"
fi

# --- cargo test ---
echo "--- cargo test ---"
set +e
cargo test -q >"$RUN_DIR/cargo-test.stdout.txt" 2>"$RUN_DIR/cargo-test.stderr.txt"
TEST_EC=$?
set -e
echo "$TEST_EC" >"$RUN_DIR/cargo-test.exit.txt"
if [[ $TEST_EC -eq 0 ]]; then
  pass "cargo-test"
else
  fail "cargo-test (exit=$TEST_EC)"
fi

# --- doctor / list CLI ---
echo "--- doctor / list ---"
run_cli() {
  local name="$1"; shift
  if [[ ! -x "$GBX" ]]; then
    fail "$name (binary missing)"
    return
  fi
  set +e
  capture "$name" -- "$GBX" "$@"
  local ec=$?
  set -e
  if [[ $ec -eq 0 ]]; then
    pass "$name"
  else
    fail "$name (exit=$ec)"
  fi
}

run_cli "acp-doctor" acp doctor
run_cli "models" models
run_cli "modes" modes
run_cli "harnesses" harnesses
run_cli "plugins-list" plugins list
run_cli "jev-doctor" jev doctor
# extras (informational; still tracked)
run_cli "acp-list" acp list
run_cli "skills-list" skills list
run_cli "skills-marketplaces" skills marketplaces
run_cli "plugins-marketplaces" plugins marketplaces

# --- checklist: eight modes including power ---
echo "--- checklist: modes ---"
MODE_REQUIRED=(ask plan implement review research auto always-approve power)
MODE_OK=1
for m in "${MODE_REQUIRED[@]}"; do
  if [[ -f "$ROOT/modes/builtin/${m}.yaml" ]]; then
    :
  else
    MODE_OK=0
    fail "mode-builtin-missing:${m}"
  fi
done
MODE_COUNT=$(find "$ROOT/modes/builtin" -maxdepth 1 -name '*.yaml' 2>/dev/null | wc -l | tr -d ' ')
if [[ "$MODE_COUNT" -ge 8 && $MODE_OK -eq 1 ]]; then
  pass "modes-builtin-eight (count=$MODE_COUNT)"
elif [[ $MODE_OK -eq 1 ]]; then
  fail "modes-builtin-eight (count=$MODE_COUNT expected>=8)"
fi

# --- checklist: harness builtins ---
echo "--- checklist: harnesses ---"
HARNESS_REQUIRED=(implement plan-only explore review research)
HARNESS_OK=1
for h in "${HARNESS_REQUIRED[@]}"; do
  if [[ -f "$ROOT/harnesses/builtin/${h}.yaml" ]]; then
    :
  else
    HARNESS_OK=0
    fail "harness-builtin-missing:${h}"
  fi
done
if [[ $HARNESS_OK -eq 1 ]]; then
  pass "harnesses-builtin-five"
fi

# --- checklist: ModelClient real HTTP ---
echo "--- checklist: model client ---"
if rg -q 'chat/completions' "$ROOT/src/model/client.rs" 2>/dev/null; then
  pass "model-client-http-chat-completions"
else
  fail "model-client-http-chat-completions (no chat/completions in src/model/client.rs)"
fi

# stub-only smell: pure echo without HTTP post would fail above; also require reqwest usage
if rg -q 'reqwest|\.post\(' "$ROOT/src/model/client.rs" 2>/dev/null; then
  pass "model-client-reqwest-post"
else
  fail "model-client-reqwest-post"
fi

# --- checklist: default model grok-4.7 ---
echo "--- checklist: default model ---"
if rg -q 'grok-4\.7' "$ROOT/src/config.rs" && rg -q 'grok-4\.7' "$ROOT/src/model/provider.rs"; then
  pass "default-model-grok-4.7"
else
  fail "default-model-grok-4.7"
fi

# --- checklist: Grok launch args — never --always-approve after stdio ---
echo "--- checklist: grok flag order ---"
GROK_SRC="$ROOT/src/acp/backends/grok.rs"
if [[ -f "$GROK_SRC" ]]; then
  # Static: in default builder, always-approve push must appear before stdio push in source order.
  AA_LINE=$(rg -n 'args\.push\("--always-approve"' "$GROK_SRC" | head -1 | cut -d: -f1)
  STDIO_LINE=$(rg -n 'args\.push\("stdio"' "$GROK_SRC" | head -1 | cut -d: -f1)
  if [[ -n "${AA_LINE:-}" && -n "${STDIO_LINE:-}" && "$AA_LINE" -lt "$STDIO_LINE" ]]; then
    pass "grok-always-approve-before-stdio-static"
  else
    fail "grok-always-approve-before-stdio-static (aa_line=${AA_LINE:-none} stdio_line=${STDIO_LINE:-none})"
  fi
  # Unit test must exist / already covered by cargo-test; assert test name present
  if rg -q 'flag_order_always_approve' "$GROK_SRC"; then
    pass "grok-flag-order-unit-test-present"
  else
    fail "grok-flag-order-unit-test-present"
  fi
else
  fail "grok-backend-source-missing"
fi

# --- checklist: plugins module + CLI ---
echo "--- checklist: plugins ---"
if [[ -f "$ROOT/src/plugins/mod.rs" ]] && rg -q 'pub mod plugins' "$ROOT/src/lib.rs"; then
  pass "plugins-module"
else
  fail "plugins-module"
fi
if [[ -x "$GBX" ]] && "$GBX" plugins --help >"$RUN_DIR/plugins-help.stdout.txt" 2>"$RUN_DIR/plugins-help.stderr.txt"; then
  echo 0 >"$RUN_DIR/plugins-help.exit.txt"
  pass "plugins-cli"
else
  echo 1 >"$RUN_DIR/plugins-help.exit.txt"
  fail "plugins-cli"
fi

# --- checklist: typesafe path/git dep ---
echo "--- checklist: typesafe dep ---"
if awk '/^[[:space:]]*typesafe[[:space:]]*=/{found=1} found && /(path|git)[[:space:]]*=/{ok=1} /^[[:space:]]*\[/{if(found&&!ok) exit 1} END{exit !ok}' "$ROOT/Cargo.toml"; then
  pass "typesafe-path-or-git-dep"
else
  fail "typesafe-path-or-git-dep"
fi

# --- write summary ---
PASS_N=${#PASSES[@]}
FAIL_N=${#FAILS[@]}

{
  echo '{'
  echo "  \"stamp\": \"$STAMP\","
  echo "  \"root\": \"$ROOT\","
  echo "  \"evidence\": \"$RUN_DIR\","
  echo "  \"pass_count\": $PASS_N,"
  echo "  \"fail_count\": $FAIL_N,"
  echo '  "passes": ['
  for i in "${!PASSES[@]}"; do
    sep=","; [[ $i -eq $((PASS_N - 1)) ]] && sep=""
    printf '    %s%s\n' "$(printf '%s' "${PASSES[$i]}" | python3 -c 'import json,sys; print(json.dumps(sys.stdin.read().rstrip("\n")))')" "$sep"
  done
  echo '  ],'
  echo '  "fails": ['
  if [[ $FAIL_N -eq 0 ]]; then
    echo '  ]'
  else
    for i in "${!FAILS[@]}"; do
      sep=","; [[ $i -eq $((FAIL_N - 1)) ]] && sep=""
      printf '    %s%s\n' "$(printf '%s' "${FAILS[$i]}" | python3 -c 'import json,sys; print(json.dumps(sys.stdin.read().rstrip("\n")))')" "$sep"
    done
    echo '  ]'
  fi
  echo '}'
} >"$SUMMARY_JSON"

# also write a simple latest pointer
ln -sfn "$RUN_DIR" "$EVIDENCE_DIR/latest" 2>/dev/null || cp "$SUMMARY_JSON" "$EVIDENCE_DIR/summary-latest.json"

echo
echo "=== SUMMARY ==="
echo "PASS=$PASS_N FAIL=$FAIL_N"
echo "evidence: $RUN_DIR"
echo "summary:  $SUMMARY_JSON"
if [[ $FAIL_N -gt 0 ]]; then
  echo "FAIL_ITEMS:"
  for f in "${FAILS[@]}"; do
    echo "  - $f"
  done
  # machine-readable one-liner for CI
  echo "VERIFY_RESULT=FAIL"
  printf 'VERIFY_FAILS=%s\n' "$(IFS=,; echo "${FAILS[*]}")"
  exit 1
fi
echo "VERIFY_RESULT=PASS"
exit 0
