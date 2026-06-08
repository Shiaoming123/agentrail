#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage:
  AGENTRAIL_API_TOKEN=<token> npm run verify:local-api -- <port>
  scripts/verify-local-api.sh <port> [token]

The AgenTrail desktop app must already be running with AGENTRAIL_API_TOKEN set.
This smoke check writes one follow-up with dedupeKey "agentrail-local-api-smoke".
Repeated runs should return "deduped" for the duplicate write instead of creating more cards.
USAGE
}

PORT="${1:-}"
TOKEN="${2:-${AGENTRAIL_API_TOKEN:-}}"

if [[ "$PORT" == "-h" || "$PORT" == "--help" ]]; then
  usage
  exit 0
fi

if [[ -z "$PORT" ]]; then
  usage
  exit 1
fi

if [[ -z "$TOKEN" ]]; then
  echo "AGENTRAIL_API_TOKEN is required as an env var or second argument." >&2
  exit 1
fi

BASE_URL="http://127.0.0.1:${PORT}"
DEDUPE_KEY="agentrail-local-api-smoke"

require_status() {
  local expected="$1"
  local actual="$2"
  local label="$3"

  if [[ "$actual" != "$expected" ]]; then
    echo "${label}: expected HTTP ${expected}, got ${actual}" >&2
    exit 1
  fi
}

assert_json_field() {
  local json="$1"
  local expression="$2"
  local label="$3"

  node -e "
const data = JSON.parse(process.argv[1]);
if (!(${expression})) {
  console.error(process.argv[2]);
  process.exit(1);
}
" "$json" "$label"
}

echo "Checking local API status at ${BASE_URL}..."
status_response="$(curl -sS -w $'\n%{http_code}' \
  -H "Authorization: Bearer ${TOKEN}" \
  "${BASE_URL}/api/ingestion/status")"
status_code="$(tail -n 1 <<<"$status_response")"
status_body="$(sed '$d' <<<"$status_response")"
require_status "200" "$status_code" "status endpoint"
assert_json_field "$status_body" "data.localApi.serverRunning === true" "localApi.serverRunning should be true"
assert_json_field "$status_body" "data.localApi.tokenConfigured === true" "localApi.tokenConfigured should be true"
assert_json_field "$status_body" "data.ingestion.status === 'ready' || data.ingestion.status === 'paused' || data.ingestion.status === 'error'" "ingestion.status should be recognized"

echo "Checking unauthorized write is rejected..."
unauthorized_code="$(curl -sS -o /dev/null -w '%{http_code}' \
  -X POST "${BASE_URL}/api/followups" \
  -H "Content-Type: application/json" \
  --data '{"title":"Unauthorized smoke","waitingOn":"Missing token"}')"
require_status "401" "$unauthorized_code" "unauthorized write"

payload="$(cat <<JSON
{
  "source": "cron",
  "title": "AgenTrail local API smoke",
  "waitingOn": "API smoke · verify local write",
  "items": ["Confirm local API write", "Confirm dedupe response"],
  "dedupeKey": "${DEDUPE_KEY}"
}
JSON
)"

echo "Checking authorized write..."
write_response="$(curl -sS -w $'\n%{http_code}' \
  -X POST "${BASE_URL}/api/followups" \
  -H "Authorization: Bearer ${TOKEN}" \
  -H "Content-Type: application/json" \
  --data "$payload")"
write_code="$(tail -n 1 <<<"$write_response")"
write_body="$(sed '$d' <<<"$write_response")"

if [[ "$write_code" != "201" && "$write_code" != "200" ]]; then
  echo "authorized write: expected HTTP 201 or 200, got ${write_code}" >&2
  exit 1
fi

assert_json_field "$write_body" "data.outcome === 'imported' || data.outcome === 'deduped'" "first write outcome should be imported or deduped"

echo "Checking duplicate write is deduped..."
dedupe_response="$(curl -sS -w $'\n%{http_code}' \
  -X POST "${BASE_URL}/api/followups" \
  -H "Authorization: Bearer ${TOKEN}" \
  -H "Content-Type: application/json" \
  --data "$payload")"
dedupe_code="$(tail -n 1 <<<"$dedupe_response")"
dedupe_body="$(sed '$d' <<<"$dedupe_response")"
require_status "200" "$dedupe_code" "duplicate write"
assert_json_field "$dedupe_body" "data.outcome === 'deduped'" "duplicate write should return deduped"

echo "Local API smoke check passed."
