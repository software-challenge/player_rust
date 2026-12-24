#!/usr/bin/env bash
set -euo pipefail

export RUST_BACKTRACE=full

logs="$RUNNER_TEMP/example-integration-logs"
mkdir -p "$logs"
server_pid=
random_player_pid=

cleanup() {
  status=$?
  for pid in "$random_player_pid" "$server_pid"; do
    if [[ -n "$pid" ]]; then
      kill "$pid" 2>/dev/null || true
      wait "$pid" 2>/dev/null || true
    fi
  done
  if [[ "$status" -ne 0 ]]; then
    while IFS= read -r -d '' log; do
      echo "::group::${log#"$logs"/}"
      cat "$log"
      echo "::endgroup::"
    done < <(find "$logs" -type f -name '*.log' -print0)
  fi
}
trap cleanup EXIT

(
  cd "$SERVER_DIR"
  java -Dfile.encoding=UTF-8 -Dlogback.configurationFile=logback.xml \
    -jar server.jar --port 13051
) > "$logs/server.log" 2>&1 &
server_pid=$!

server_ready=false
for _ in {1..30}; do
  if ! kill -0 "$server_pid" 2>/dev/null; then
    echo "::error::The backend test server exited before becoming ready."
    exit 1
  fi
  if grep -q "Listening on port 13051 for incoming connections." "$logs/server.log"; then
    server_ready=true
    break
  fi
  sleep 1
done
if [[ "$server_ready" != true ]]; then
  echo "::error::The backend test server did not listen on port 13051 within 30 seconds."
  exit 1
fi

mapfile -t examples < <(
  cargo metadata --no-deps --format-version 1 |
    jq -r --arg manifest "$GITHUB_WORKSPACE/Cargo.toml" \
      '.packages[] | select(.manifest_path == $manifest) | .targets[] | select(.kind | index("example")) | .name' |
    sort
)
if (( ${#examples[@]} == 0 )); then
  echo "::error::Cargo did not report any example targets to test."
  exit 1
fi

for example in "${examples[@]}"; do
  echo "::group::Testing example: $example"
  rust_player_dir="$logs/$example/rust-player"
  random_player_dir="$logs/$example/random-player"
  mkdir -p "$rust_player_dir" "$random_player_dir"

  (
    cd "$random_player_dir"
    timeout --signal=TERM 240s java -jar "$RANDOM_PLAYER_JAR" --port 13051
  ) > "$logs/$example/random-player.log" 2>&1 &
  random_player_pid=$!

  (
    cd "$rust_player_dir"
    timeout --signal=TERM 240s cargo run --manifest-path "$GITHUB_WORKSPACE/Cargo.toml" \
      --locked --all-features --example "$example" -- --port 13051
  ) > "$logs/$example/rust-player.log" 2>&1
  wait "$random_player_pid"
  random_player_pid=

  cat "$logs/$example/rust-player.log"
  echo "::endgroup::"
done
