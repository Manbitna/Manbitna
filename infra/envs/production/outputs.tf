# Read by tools/deploy/render-wrangler.sh and .github/workflows/deploy.yml through `tofu output -json`.

output "deploy" {
  description = "Non-secret values for the rendered wrangler.jsonc."
  value = merge(module.cloudflare.deploy, {
    environment     = local.environment
    app_origin      = "https://${module.cloudflare.worker_hostname}"
    flagship_app_id = module.flagship.app_id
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

# Feature 004 (research R12, R19): the events queue of the attendance outbox and its dead-letter queue. 004
# produces; feature 005 adds the consumer. Names only, no secret.
output "events_queue" {
  description = "EVENTS_QUEUE: one message is at most 25 outbox ids of one school (feature 004 produces, 005 consumes)."
  value       = module.cloudflare.deploy.events_queue
}

output "events_dlq" {
  description = "Dead-letter queue of EVENTS_QUEUE, named by feature 005's consumer settings."
  value       = module.cloudflare.deploy.events_dlq
}

output "worker_secrets" {
  description = "Worker secrets, pushed with `wrangler secret bulk`."
  value = merge(
    {
      OTP_PEPPER      = module.cloudflare.otp_pepper
      CHECK_IN_SECRET = module.cloudflare.check_in_secret
      REVIEW_SIGN_IN  = module.cloudflare.review_sign_in
      EMAIL_API_KEY   = var.email_api_key
      SENTRY_DSN_WEB  = module.sentry.dsn["manbitna-web"]
    },
    local.grafana_export ? {
      GRAFANA_OTLP_ENDPOINT      = var.grafana_otlp_endpoint
      GRAFANA_OTLP_AUTHORIZATION = var.grafana_otlp_authorization
    } : {}
  )
  sensitive = true
}

output "owner_database_url" {
  description = "Owner-role connection URL for tools/migrate."
  value       = module.neon.owner_connection_url
  sensitive   = true
}

output "store_review_email" {
  description = "036: the reviewer address the deploy gives the reviewer school (seed reviewer-school); empty while off."
  value       = lower(trimspace(var.store_review_email))
}

# 037: public identifiers used only for the CI credential bootstrap.
output "firebase_project_id" {
  value = try(module.firebase[0].project_id, "")
}

output "firebase_ci_email" {
  value = try(module.firebase[0].infra_ci_email, "")
}

output "firebase_sender_email" {
  value = try(module.firebase[0].sender_email, "")
}
