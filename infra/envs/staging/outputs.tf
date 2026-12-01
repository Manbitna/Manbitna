# Read by tools/deploy/render-wrangler.sh and .github/workflows/deploy.yml through `tofu output -json`.

output "deploy" {
  description = "Non-secret values for the rendered wrangler.jsonc."
  value = merge(module.cloudflare.deploy, {
    environment = local.environment
    app_origin  = "https://${module.cloudflare.worker_hostname}"
  })
}

# Feature 003 (research R17): the timetable queue and its dead-letter queue. They are also in `deploy`
# (merged from the module), which is what tools/deploy/render-wrangler.sh reads; these two make the
# names readable on their own for runbooks. Names only, no secret.
output "timetable_queue" {
  description = "TIMETABLE_QUEUE: one message is one 14-day generation window of one school."
  value       = module.cloudflare.deploy.timetable_queue
}

output "timetable_dlq" {
  description = "Dead-letter queue of TIMETABLE_QUEUE."
  value       = module.cloudflare.deploy.timetable_dlq
}

output "worker_secrets" {
  description = "Worker secrets, pushed with `wrangler secret bulk`."
  value = {
    OTP_PEPPER    = module.cloudflare.otp_pepper
    EMAIL_API_KEY = var.email_api_key
  }
  sensitive = true
}

output "owner_database_url" {
  description = "Owner-role connection URL for tools/migrate."
  value       = module.neon.owner_connection_url
  sensitive   = true
}
