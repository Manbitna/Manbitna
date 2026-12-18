#!/usr/bin/env bash
# One request from its Cloudflare ray ID or its X-Request-ID (feature 032 FR-028).
#
#   CLOUDFLARE_ACCOUNT_ID=<account> tools/obs/request.sh a6bd5aefc9299ea2
#   CLOUDFLARE_ACCOUNT_ID=<account> tools/obs/request.sh 01a2889e-11e8-792b-a5a5-40c5775f1158 [hours]
#
# Needs `cf` signed in (`cf auth login`) and `jq`. Prints the request summary, the database wait and
# the error lines, and the debug steps when the level was debug, of that request, one JSON object per line. Never prints more than the logs hold,
# and the logs hold no names, addresses, SQL or bodies.
set -euo pipefail

id="${1:?usage: request.sh <ray-id|request-id> [hours]}"
hours="${2:-48}"
: "${CLOUDFLARE_ACCOUNT_ID:?set CLOUDFLARE_ACCOUNT_ID}"

now_ms=$(($(date +%s) * 1000))
from_ms=$((now_ms - hours * 3600 * 1000))

events() { # key value
  cf observability telemetry query --view events --limit 100 --body "$(jq -n \
    --arg key "$1" --arg value "$2" --argjson from "$from_ms" --argjson to "$now_ms" \
    '{queryId: "request-sh", view: "events", limit: 100, timeframe: {from: $from, to: $to},
      parameters: {filters: [{key: $key, operation: "eq", type: "string", value: $value}]}}')"
}

if [[ "$id" =~ ^[0-9a-f]{16}$ ]]; then
  req=$(events '$metadata.rayId' "$id" | jq -r '[.events.events[].source.req // empty] | first // empty')
  [ -n "$req" ] || { echo "no log line for ray $id in the last ${hours}h" >&2; exit 1; }
else
  req="$id"
fi

events req "$req" | jq -c '.events.events[] | select(.source.ev != null) | .source
  | {ev, lvl, step, route, method, status, ms, outcome, code, decision, deny, check, op, table, stmts, rows, n, db_q, db_ms, operation, operation_ms, fault, sqlstate, pgsrc, pgerr, fingerprint, class, rev, req, school}
  | with_entries(select(.value != null))'
