# Deploy outputs: tools/deploy/render-wrangler.sh turns these into wrangler.jsonc.

output "deploy" {
  description = "Everything the rendered wrangler.jsonc needs. Contains no secret."
  value = {
    account_id         = var.account_id
    worker_name        = local.worker_name
    compatibility_date = var.compatibility_date
    hyperdrive_id      = cloudflare_hyperdrive_config.db.id
    logos_bucket       = cloudflare_r2_bucket.logos.name
    exports_bucket     = cloudflare_r2_bucket.exports.name
    email_queue        = cloudflare_queue.email.queue_name
    email_dlq          = cloudflare_queue.email_dlq.queue_name
    email_consumer     = var.email_consumer
    timetable_queue    = cloudflare_queue.timetable.queue_name
    timetable_dlq      = cloudflare_queue.timetable_dlq.queue_name
    timetable_consumer = var.timetable_consumer
    # Feature 004: the events queue is produced here and consumed by feature 005 (no consumer settings yet).
    events_queue = cloudflare_queue.events.queue_name
    events_dlq   = cloudflare_queue.events_dlq.queue_name
    # The custom domain is created by `wrangler deploy` from this hostname: the Worker script must
    # exist before a custom domain can point at it (infra/README.md, "Worker domain ordering").
    worker_hostname = local.worker_hostname
    cron_schedules  = values(var.cron_schedules)
    code_limiter    = var.code_limiter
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
