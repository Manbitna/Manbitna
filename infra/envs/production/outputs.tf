# Read by tools/deploy/render-wrangler.sh and .github/workflows/deploy.yml through `tofu output -json`.

output "deploy" {
  description = "Non-secret values for the rendered wrangler.jsonc."
  value = merge(module.cloudflare.deploy, {
    environment = local.environment
    app_origin  = "https://${module.cloudflare.worker_hostname}"
  })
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
