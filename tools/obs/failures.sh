#!/usr/bin/env bash
# List HTTP failures and failed fetch invocations from one Manbitna Worker (032 FR-034/035).
set -euo pipefail

usage='usage: failures.sh [production|staging|demo] [hours: 1–168]'
case "${1:-}" in
  -h|--help) echo "$usage"; exit 0 ;;
esac
environment="${1:-production}"
hours="${2:-24}"
if [[ $# -gt 2 || ! "$environment" =~ ^(production|staging|demo)$ ||
      ! "$hours" =~ ^[1-9][0-9]{0,2}$ ]] || ((hours > 168)); then
  echo "$usage" >&2
  exit 2
fi
: "${CLOUDFLARE_ACCOUNT_ID:?set CLOUDFLARE_ACCOUNT_ID}"
command -v cf >/dev/null || { echo "Install the Cloudflare CLI (cf)." >&2; exit 1; }
command -v jq >/dev/null || { echo "Install jq." >&2; exit 1; }

now_ms=$(($(date +%s) * 1000))
from_ms=$((now_ms - hours * 3600 * 1000))
limit=100
cursor=""

while :; do
  query=$(jq -n --arg worker "manbitna-$environment" --arg cursor "$cursor" \
    --argjson limit "$limit" --argjson from "$from_ms" --argjson to "$now_ms" '
    def equals($key; $value): {key: $key, operation: "eq", type: "string", value: $value};
    def group($op; $filters): {kind: "group", filterCombination: $op, filters: $filters};
    {
      queryId: "manbitna-web-failures", dry: true, view: "events", limit: $limit,
      timeframe: {from: $from, to: $to},
      parameters: {filterCombination: "and", filters: [
        equals("$metadata.service"; $worker),
        group("or"; [
          group("and"; [
            equals("ev"; "request"),
            {key: "status", operation: "gte", type: "number", value: 400}
          ]),
          group("and"; [
            equals("$metadata.type"; "cf-worker-event"),
            equals("$workers.eventType"; "fetch"),
            {key: "$workers.outcome", operation: "neq", type: "string", value: "ok"}
          ])
        ])
      ]}
    } | if $cursor == "" then . else . + {offset: $cursor, offsetDirection: "next"} end
  ')
  response=$(cf observability telemetry query --view events --limit "$limit" --body "$query")
  count=$(jq -ers '
    if length == 1 and (.[0].events.events | type == "array") then .[0].events.events | length
    else error("Expected an event page from Cloudflare Workers Logs") end
  ' <<<"$response")

  if ((count >= limit)); then
    next=$(jq -r '.events.events[-1]."$metadata".id // empty' <<<"$response")
    if [[ -z "$next" || "$next" == "$cursor" ]]; then
      echo "Cloudflare event pagination did not advance to a new cursor." >&2
      exit 1
    fi
  fi

  jq -c '
    .events.events[] | . as $event | ."$metadata" as $metadata | ."$workers" as $worker
    | {
        timestamp: (.timestamp / 1000 | todateiso8601),
        ray_id: $metadata.rayId,
        invocation_id: $metadata.requestId
      } + (
        if (.source.ev? // "") == "request" then
          .source | {kind: "http", status, method, surface, route, outcome, code, check, deny,
                     fault, sqlstate, ms, rev, req}
        else
          {kind: "runtime", outcome: $worker.outcome, method: $worker.event.request.method,
           status: $worker.event.response.status}
        end
      )
    | with_entries(select(.value != null))
  ' <<<"$response"

  if ((count < limit)); then
    break
  fi
  cursor="$next"
done
