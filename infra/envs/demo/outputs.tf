# Read by tools/deploy/render-wrangler.sh and .github/workflows/deploy.yml through `tofu output -json`.

output "deploy" {
  description = "Non-secret values for the rendered wrangler.jsonc."
  value = merge(module.cloudflare.deploy, {
    environment = local.environment
    app_origin  = "https://${module.cloudflare.worker_hostname}"
  })
}

output "timetable_queue" {
  description = "TIMETABLE_QUEUE: one message is one 14-day generation window of one school."
  value       = module.cloudflare.deploy.timetable_queue
}

output "timetable_dlq" {
  description = "Dead-letter queue of TIMETABLE_QUEUE."
  value       = module.cloudflare.deploy.timetable_dlq
}

output "events_queue" {
  description = "EVENTS_QUEUE: inbox and attendance events (delivered to demo_mailbox in demo builds)."
  value       = module.cloudflare.deploy.events_queue
}

output "events_dlq" {
  description = "Dead-letter queue of EVENTS_QUEUE."
  value       = module.cloudflare.deploy.events_dlq
}

output "worker_secrets" {
  description = "Worker secrets, pushed with `wrangler secret bulk`. No EMAIL_API_KEY in demo (010 FR-012)."
  value = {
    OTP_PEPPER      = module.cloudflare.otp_pepper
    CHECK_IN_SECRET = module.cloudflare.check_in_secret
  }
  sensitive = true
}

output "owner_database_url" {
  description = "Owner-role connection URL for tools/migrate and tools/seed."
  value       = module.neon.owner_connection_url
  sensitive   = true
}
