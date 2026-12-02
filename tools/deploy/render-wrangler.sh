#!/usr/bin/env bash
# Render wrangler.jsonc from the OpenTofu outputs of one environment.
#
#   tofu -chdir=infra/envs/staging output -json | tools/deploy/render-wrangler.sh > wrangler.jsonc
#   tools/deploy/render-wrangler.sh outputs.json > wrangler.jsonc
#
# infra/ is the only source of per-script settings (research R15). The rendered file is never
# committed (it is in .gitignore) and holds no secret: the `deploy` output carries ids and names only.
# Worker secrets come from the sensitive `worker_secrets` output, pushed by the deploy workflow.
#
# The custom domain is rendered as a route with `custom_domain: true`. `wrangler deploy` creates it
# together with the DNS record, after the Worker script exists. OpenTofu cannot create a Workers
# custom domain before the script exists, so it does not own it (infra/README.md).
set -euo pipefail

if ! command -v jq >/dev/null 2>&1; then
  echo "render-wrangler.sh: jq is required" >&2
  exit 1
fi

input="${1:--}"
if [ "$input" = "-" ]; then
  outputs="$(cat)"
else
  outputs="$(cat "$input")"
fi

# The shape of the Worker crate's build output (worker-build, run in crates/worker) and the static
# assets directory are repository layout, not infrastructure, so they live here.
worker_main="${WORKER_MAIN:-crates/worker/build/worker/shim.mjs}"
assets_dir="${ASSETS_DIR:-./static}"

jq -e '.deploy.value' >/dev/null <<<"$outputs" || {
  echo "render-wrangler.sh: no .deploy.value in the OpenTofu outputs (wrong directory or empty state?)" >&2
  exit 1
}

# The queues the Worker needs are all in `deploy`; a missing name would render a binding to nothing.
# The demo environment has no email queue (010 FR-012); every other environment requires it.
jq -e '.deploy.value | (.timetable_queue and .timetable_dlq and .timetable_consumer and .events_queue and .events_dlq) and (if .environment == "demo" then (.email_queue == null and .email_dlq == null) else (.email_queue and .email_dlq and .email_consumer) end)' >/dev/null <<<"$outputs" || {
  echo "render-wrangler.sh: invalid queue outputs for environment (email queue must be absent in demo and present elsewhere)" >&2
  exit 1
}

echo "// Rendered from OpenTofu outputs by tools/deploy/render-wrangler.sh. Do not edit, do not commit."
jq --arg main "$worker_main" --arg assets "$assets_dir" '
  .deploy.value as $d
  | {
      name: $d.worker_name,
      main: $main,
      account_id: $d.account_id,
      compatibility_date: $d.compatibility_date,
      workers_dev: false,
      preview_urls: false,
      routes: [ { pattern: $d.worker_hostname, custom_domain: true } ],
      vars: {
        ENVIRONMENT: $d.environment,
        APP_ORIGIN: $d.app_origin
      },
      hyperdrive: [ { binding: "DB", id: $d.hyperdrive_id } ],
      r2_buckets: [ { binding: "LOGOS", bucket_name: $d.logos_bucket } ],
      queues: {
        producers: (if $d.email_queue != null then [{ binding: "EMAIL_QUEUE", queue: $d.email_queue }] else [] end) + [
          { binding: "TIMETABLE_QUEUE", queue: $d.timetable_queue },
          { binding: "EVENTS_QUEUE", queue: $d.events_queue }
        ],
        consumers: (if $d.email_queue != null then [{
            queue: $d.email_queue,
            max_batch_size: $d.email_consumer.max_batch_size,
            max_concurrency: $d.email_consumer.max_concurrency,
            max_retries: $d.email_consumer.max_retries,
            dead_letter_queue: $d.email_dlq
          }] else [] end) + [
          {
            queue: $d.timetable_queue,
            max_batch_size: $d.timetable_consumer.max_batch_size,
            max_concurrency: $d.timetable_consumer.max_concurrency,
            max_retries: $d.timetable_consumer.max_retries,
            dead_letter_queue: $d.timetable_dlq
          }
        ] + (if $d.events_consumer.enabled then [{
          queue: $d.events_queue,
          max_batch_size: $d.events_consumer.max_batch_size,
          max_concurrency: $d.events_consumer.max_concurrency,
          max_retries: $d.events_consumer.max_retries,
          dead_letter_queue: $d.events_dlq
        }] else [] end)
      },
      triggers: { crons: $d.cron_schedules },
      assets: { directory: $assets },
      ratelimits: [
        {
          name: "CODE_LIMITER",
          namespace_id: $d.code_limiter.namespace_id,
          simple: { limit: $d.code_limiter.limit, period: $d.code_limiter.period }
        }
      ],
      observability: ($d.observability // {
        logs: {
          enabled: true,
          invocation_logs: true
        },
        traces: {
          enabled: false
        }
      })
    }
' <<<"$outputs"
