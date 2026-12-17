output "dsn" {
  description = "Public DSN per project slug. Sensitive: the repository holds no DSN."
  value       = { for name, key in sentry_key.this : name => key.dsn["public"] }
  sensitive   = true
}

output "ci_auth_token" {
  description = "Organisation token for release and debug-file upload, or null when create_ci_token is false."
  value       = one(sentry_organization_auth_token.ci[*].token)
  sensitive   = true
}
