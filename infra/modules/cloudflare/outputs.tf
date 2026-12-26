# Deploy outputs: tools/deploy/render-wrangler.sh turns these into wrangler.jsonc.

output "deploy" {
  description = "Everything the rendered wrangler.jsonc needs. Contains no secret."
  value = {
    account_id            = var.account_id
    worker_name           = local.worker_name
    compatibility_date    = var.compatibility_date
    hyperdrive_id         = cloudflare_hyperdrive_config.db.id
    logos_bucket          = cloudflare_r2_bucket.logos.name
    exports_bucket        = cloudflare_r2_bucket.exports.name
    profile_photos_bucket = cloudflare_r2_bucket.profile_photos.name
    email_queue           = var.enable_email_queue ? cloudflare_queue.email[0].queue_name : null
    email_dlq             = var.enable_email_queue ? cloudflare_queue.email_dlq[0].queue_name : null
    email_consumer        = var.enable_email_queue ? var.email_consumer : null
    email_daily_limit     = var.email_daily_limit
    timetable_queue       = cloudflare_queue.timetable.queue_name
    timetable_dlq         = cloudflare_queue.timetable_dlq.queue_name
    timetable_consumer    = var.timetable_consumer
    events_queue          = cloudflare_queue.events.queue_name
    events_dlq            = cloudflare_queue.events_dlq.queue_name
    events_consumer       = local.events_consumer
    # The custom domain is created by `wrangler deploy` from this hostname: the Worker script must
    # exist before a custom domain can point at it (infra/README.md, "Worker domain ordering").
    worker_hostname = local.worker_hostname
    # Wrangler installs this only after the DNS record and its no-script exclusions are applied.
    school_host_route = var.enable_school_hosts ? {
      pattern = "${cloudflare_dns_record.school_hosts[0].name}/*"
      zone_id = local.zone_id
    } : null
    cron_schedules = values(var.cron_schedules)
    code_limiter   = var.code_limiter
    chat_live = {
      binding       = "CHAT_LIVE"
      class_name    = "SchoolLive"
      migration_tag = "v1-school-live"
      enabled       = var.conversations_live_enabled
    }
    observability     = var.observability
    otlp_destinations = var.otlp_destinations
    log_level         = var.log_level
  }
}

output "zone_id" {
  value = local.zone_id
}

output "worker_hostname" {
  value = local.worker_hostname
}

output "otp_pepper" {
  description = "OTP_PEPPER, pushed as a Worker secret by the deploy step."
  value       = random_password.otp_pepper.result
  sensitive   = true
}

output "check_in_secret" {
  description = "CHECK_IN_SECRET, pushed as a Worker secret by the deploy step."
  value       = random_password.check_in_secret.result
  sensitive   = true
}

output "review_sign_in" {
  description = "036: REVIEW_SIGN_IN (`email:code`). While reviewer access is off it is `off:store-review`, which does not parse (so access stays off) and, unlike an empty value, is a secret wrangler can push over an old one."
  value       = var.store_review_email == "" ? "off:store-review" : "${lower(trimspace(var.store_review_email))}:${trimspace(var.store_review_code)}"
  sensitive   = true
}
