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
# The exact custom domain is rendered as a route with `custom_domain: true`. `wrangler deploy` creates it
# together with the DNS record, after the Worker script exists. OpenTofu cannot create a Workers
# custom domain before the script exists, so it does not own it (infra/README.md). Production may
# also emit a wildcard zone route, after OpenTofu installs its DNS and no-script exclusions.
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

# Older state has no school_host_route and remains apex-only until the production infra apply.
jq -e '.deploy.value |
  if .school_host_route == null then true
  else
    .environment == "production"
    and .app_origin == ("https://" + .worker_hostname)
    and (.school_host_route | type == "object")
    and .school_host_route.pattern == ("*." + .worker_hostname + "/*")
    and (.school_host_route.zone_id | type == "string" and length > 0)
  end' >/dev/null <<<"$outputs" || {
  echo "render-wrangler.sh: invalid school host route (production apex and explicit zone_id required)" >&2
  exit 1
}

# The revision the logs name (032 FR-026): the caller's, else the checked-out commit, so a deploy from a
# workstation is labelled too. Empty outside a git checkout; the Worker then logs `unknown`.
revision="${GIT_REVISION:-$(git rev-parse HEAD 2>/dev/null || true)}"

echo "// Rendered from OpenTofu outputs by tools/deploy/render-wrangler.sh. Do not edit, do not commit."
jq --arg main "$worker_main" --arg assets "$assets_dir" --arg revision "$revision" '
  .deploy.value as $d
  | {
      name: $d.worker_name,
      main: $main,
      account_id: $d.account_id,
      compatibility_date: $d.compatibility_date,
      workers_dev: false,
      preview_urls: false,
      routes: ([ { pattern: $d.worker_hostname, custom_domain: true } ]
        + (if $d.school_host_route != null then [{
            pattern: $d.school_host_route.pattern,
            zone_id: $d.school_host_route.zone_id
          }] else [] end)),
      vars: ({
        ENVIRONMENT: $d.environment,
        APP_ORIGIN: $d.app_origin
      } + (if $revision != "" then { GIT_REVISION: $revision } else {} end)
        + (if $d.email_daily_limit != null then { EMAIL_DAILY_LIMIT: ($d.email_daily_limit | tostring) } else {} end)
        + (if $d.log_level != null then { LOG_LEVEL: $d.log_level } else {} end) + (if $d.school_host_route != null then { SCHOOL_HOSTS_ENABLED: "true" } else {} end)
        + (if ($d.chat_live != null and $d.chat_live.enabled == true) then { CONVERSATIONS_LIVE_ENABLED: "true" } else {} end)),
      durable_objects: {
        bindings: [
          {
            name: ($d.chat_live.binding // "CHAT_LIVE"),
            class_name: ($d.chat_live.class_name // "SchoolLive")
          }
        ]
      },
      migrations: [
        {
          tag: ($d.chat_live.migration_tag // "v1-school-live"),
          new_sqlite_classes: [ ($d.chat_live.class_name // "SchoolLive") ]
        }
      ],
      hyperdrive: [ { binding: "DB", id: $d.hyperdrive_id } ],
      r2_buckets: ([ { binding: "LOGOS", bucket_name: $d.logos_bucket } ]
        + (if $d.profile_photos_bucket != null then [{
            binding: "PROFILE_PHOTOS",
            bucket_name: $d.profile_photos_bucket
          }] else [] end)),
      queues: {
        producers: ((if $d.email_queue != null then [{ binding: "EMAIL_QUEUE", queue: $d.email_queue }] else [] end) + [
          { binding: "TIMETABLE_QUEUE", queue: $d.timetable_queue },
          { binding: "EVENTS_QUEUE", queue: $d.events_queue }
        ]),
        consumers: ((if $d.email_queue != null then [{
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
        }] else [] end))
      },
      triggers: { crons: $d.cron_schedules },
      assets: { directory: $assets },
      browser: { binding: "BROWSER" },
      ratelimits: [
        {
          name: "CODE_LIMITER",
          namespace_id: $d.code_limiter.namespace_id,
          simple: { limit: $d.code_limiter.limit, period: $d.code_limiter.period }
        }
      ],
      observability: (($d.observability // {
        logs: {
          enabled: true,
          invocation_logs: true
        },
        traces: {
          enabled: true
        }
      }) * ($d.otlp_destinations // {}))
    }
    # 055: the release flags. Absent in the demo, and in state applied before 055.
    + (if $d.flagship_app_id != null then { flagship: [ { binding: "FLAGS", app_id: $d.flagship_app_id } ] } else {} end)
' <<<"$outputs"
