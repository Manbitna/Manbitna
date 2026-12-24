#!/usr/bin/env bash
# One request from its Cloudflare ray ID or its X-Request-ID (feature 032 FR-028).
#
#   CLOUDFLARE_ACCOUNT_ID=<account> tools/obs/request.sh a6bd5aefc9299ea2
#   CLOUDFLARE_ACCOUNT_ID=<account> tools/obs/request.sh 01a2889e-11e8-792b-a5a5-40c5775f1158 [hours]
#
# Needs `cf` signed in (`cf auth login`) and `jq`. Prints one JSON object per line, with the
# summary and related diagnostics, or the runtime outcome if only a failed invocation exists.
set -euo pipefail

id="${1:?usage: request.sh <ray-id|request-id> [hours]}"
hours="${2:-48}"
: "${CLOUDFLARE_ACCOUNT_ID:?set CLOUDFLARE_ACCOUNT_ID}"

now_ms=$(($(date +%s) * 1000))
from_ms=$((now_ms - hours * 3600 * 1000))

events() { # key value
  cf observability telemetry query --view events --limit 100 --body "$(jq -n \
    --arg key "$1" --arg value "$2" --argjson from "$from_ms" --argjson to "$now_ms" \
    '{queryId: "request-sh", dry: true, view: "events", limit: 100, timeframe: {from: $from, to: $to},
      parameters: {filters: [{key: $key, operation: "eq", type: "string", value: $value}]}}')"
}

if [[ "$id" =~ ^[0-9a-fA-F]{16}(-[a-zA-Z]{3})?$ ]]; then
  ray=$(jq -rn --arg id "${id%%-*}" '$id | ascii_downcase')
  matches=$(events "\$metadata.rayId" "$ray")
  req=$(jq -r '[.events.events[].source.req? // empty] | first // empty' <<<"$matches")
  if [[ -z "$req" ]]; then
    jq -ce '
      [.events.events[] | select(."$metadata".type == "cf-worker-event")
        | {ev: "invocation", ray_id: ."$metadata".rayId, invocation_id: ."$metadata".requestId,
           status: ."$workers".event.response.status, outcome: ."$workers".outcome}
        | with_entries(select(.value != null))]
      | if length == 0 then error("No retained Worker invocation for this Ray ID") else .[] end
    ' <<<"$matches"
    exit
  fi
else
  req="$id"
fi

events req "$req" | jq -c '.events.events[] | select((.source.ev? // null) != null) | .source
  | {ev, lvl, step, route, method, status, ms, outcome, code, decision, deny, check, op, table, stmts, rows, n, db_q, db_ms, operation, operation_ms, fault, sqlstate, pgsrc, fingerprint, class, rev, req, school, person, membership, role, path, query, headers, body, answer}
  | with_entries(select(.value != null))'
