#!/usr/bin/env bash
set -euo pipefail

logs="$RUNNER_TEMP/cli-client-integration-logs"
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

stop_random_player() {
  if [[ -n "$random_player_pid" ]]; then
    kill "$random_player_pid" 2>/dev/null || true
    wait "$random_player_pid" 2>/dev/null || true
    random_player_pid=
  fi
}

run_client() {
  local platform="$1"
  local archive="$CLIENTS_DIR/cli-client-$platform.zip"
  local client_dir="$logs/$platform/client"
  local random_player_dir="$logs/$platform/random-player"
  local client_log="$logs/$platform/client.log"

  mkdir -p "$client_dir" "$random_player_dir"
  if ! unzip -q "$archive" -d "$client_dir"; then
    echo "::error::Could not unpack $platform client"
    return 1
  fi

  (
    cd "$random_player_dir"
    timeout --signal=TERM 240s java -jar "$RANDOM_PLAYER_JAR" --port 13051
  ) > "$logs/$platform/random-player.log" 2>&1 &
  random_player_pid=$!

  if ! (
    cd "$client_dir"
    timeout --signal=TERM 240s sh start.sh --port 13051
  ) > "$client_log" 2>&1; then
    echo "::error::$platform client failed to run against the server"
    stop_random_player
    return 1
  fi

  if ! wait "$random_player_pid"; then
    random_player_pid=
    echo "::error::Random player failed while playing against $platform client"
    return 1
  fi
  random_player_pid=

  if ! grep -q "Game over!" "$client_log"; then
    echo "::error::$platform client did not complete a game"
    return 1
  fi

  cat "$client_log"
}

failed=0
tested=0
for platform in \
  ubuntu-x86 \
  ubuntu-arm \
  windows-x86 \
  windows-arm \
  linux-musl \
  ubuntu-x86-alternate-loader; do
  archive="$CLIENTS_DIR/cli-client-$platform.zip"
  if [[ ! -f "$archive" ]]; then
    echo "No compiled client artifact found for $platform; skipping"
    continue
  fi

  tested=$((tested + 1))
  echo "::group::Testing $platform client"
  if run_client "$platform"; then
    echo "$platform client completed a game successfully"
  else
    failed=1
  fi
  echo "::endgroup::"
done

if [[ "$DOWNLOAD_OUTCOME" != "success" ]]; then
  echo "::error::Could not download all compiled client artifacts"
  failed=1
fi
if [[ "$tested" -eq 0 ]]; then
  echo "::error::No compiled clients were available to test"
  failed=1
fi

exit "$failed"
