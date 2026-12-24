#!/usr/bin/env bash
set -uo pipefail

backend_dir="$RUNNER_TEMP/backend"
download_dir="$RUNNER_TEMP/backend-download"
cached_release_id=
cached_server_jar=
cached_backend_available=false
cache_save=false

if [[ -s "$backend_dir/release_id" && -s "$backend_dir/randomplayer.jar" && -d "$backend_dir/server" ]]; then
  cached_release_id="$(<"$backend_dir/release_id")"
  cached_server_jar="$(find "$backend_dir/server" -type f -name server.jar -print -quit)"
  if [[ "$cached_release_id" =~ ^[0-9]+$ && -n "$cached_server_jar" && -s "$cached_server_jar" ]]; then
    cached_backend_available=true
  fi
fi

write_backend_outputs() {
  local available="$1"
  local server_dir=""
  local random_player_jar=""
  if [[ "$available" == true ]]; then
    local server_jar
    server_jar="$(find "$backend_dir/server" -type f -name server.jar -print -quit)"
    server_dir="$(dirname "$server_jar")"
    random_player_jar="$backend_dir/randomplayer.jar"
  fi
  echo "backend_available=$available" >> "$GITHUB_OUTPUT"
  echo "server_dir=$server_dir" >> "$GITHUB_OUTPUT"
  echo "random_player_jar=$random_player_jar" >> "$GITHUB_OUTPUT"
  echo "cache_save=$cache_save" >> "$GITHUB_OUTPUT"
  echo "release_id=$release_id" >> "$GITHUB_OUTPUT"
}

use_cached_assets() {
  local reason="$1"
  if [[ "$cached_backend_available" != true ]]; then
    return 1
  fi
  echo "::warning::${reason} Using cached backend release ${cached_release_id} for example integration tests."
  release_id="$cached_release_id"
  write_backend_outputs true
  exit 0
}

warn_and_skip() {
  echo "::warning::Failed to download the backend test assets. Example integration tests will not run."
  release_id=
  write_backend_outputs false
  exit 0
}

fail_backend_assets() {
  local http_code="$1"
  echo "::error::The backend assets request failed with HTTP ${http_code}."
  release_id=
  write_backend_outputs false
  exit 1
}

check_http_status() {
  local http_code="$1"
  if [[ "$http_code" =~ ^4[0-9][0-9]$ ]]; then
    fail_backend_assets "$http_code"
  fi
  if [[ ! "$http_code" =~ ^2[0-9][0-9]$ ]]; then
    warn_and_skip
  fi
}

token="${GH_TOKEN:-${GITHUB_TOKEN:-}}"
release_id=
api_headers=(
  -H "Accept: application/vnd.github+json"
  -H "X-GitHub-Api-Version: 2022-11-28"
)
if [[ -n "$token" ]]; then
  api_headers+=( -H "Authorization: Bearer $token" )
fi

release_response="$(curl --location --silent --show-error --retry 3 "${api_headers[@]}" \
  -w '\n%{http_code}' https://api.github.com/repos/software-challenge/backend/releases/latest 2>/dev/null)"
release_status="${release_response##*$'\n'}"
release="${release_response%$'\n'*}"
if [[ "$release_status" =~ ^2[0-9][0-9]$ ]]; then
  if ! release_id="$(jq -er '.id | select(type == "number")' <<< "$release")"; then
    use_cached_assets "The latest backend release response was invalid." || warn_and_skip
  fi
else
  use_cached_assets "The latest backend release could not be checked (HTTP ${release_status})." || check_http_status "$release_status"
fi

if [[ "$cached_backend_available" == true && "$cached_release_id" == "$release_id" ]]; then
  echo "Using cached backend release ${release_id}."
  write_backend_outputs true
  exit 0
fi

if ! server_url="$(jq -er '.assets[] | select(.name == "software-challenge-server.zip") | .browser_download_url' <<< "$release")"; then
  use_cached_assets "The latest backend release did not include the server archive." || warn_and_skip
fi

if ! random_player_url="$(jq -er '.assets[] | select((.name | startswith("randomplayer")) and (.name | endswith(".jar"))) | .browser_download_url' <<< "$release")"; then
  use_cached_assets "The latest backend release did not include a random-player JAR." || warn_and_skip
fi

rm -rf "$download_dir"
mkdir -p "$download_dir/server"
trap 'rm -rf "$download_dir"' EXIT

server_http_code="$(curl --location --silent --show-error --retry 3 -w '%{http_code}' "$server_url" --output "$download_dir/server.zip")"
if [[ ! "$server_http_code" =~ ^2[0-9][0-9]$ ]]; then
  use_cached_assets "The backend server archive download failed (HTTP ${server_http_code})." || check_http_status "$server_http_code"
fi

random_player_http_code="$(curl --location --silent --show-error --retry 3 -w '%{http_code}' "$random_player_url" --output "$download_dir/randomplayer.jar")"
if [[ ! "$random_player_http_code" =~ ^2[0-9][0-9]$ ]]; then
  use_cached_assets "The random-player JAR download failed (HTTP ${random_player_http_code})." || check_http_status "$random_player_http_code"
fi

if ! unzip -q "$download_dir/server.zip" -d "$download_dir/server"; then
  use_cached_assets "The latest backend server archive could not be extracted." || warn_and_skip
fi

server_jar="$(find "$download_dir/server" -type f -name server.jar -print -quit)"
if [[ -z "$server_jar" || ! -s "$server_jar" || ! -s "$download_dir/randomplayer.jar" ]]; then
  use_cached_assets "The latest backend release assets were incomplete." || warn_and_skip
fi

echo "$release_id" > "$download_dir/release_id"
rm -rf "$backend_dir"
mv "$download_dir" "$backend_dir"
cache_save=true
write_backend_outputs true
