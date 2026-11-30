output "project_id" {
  value = neon_project.this.id
}

output "branch_id" {
  value = neon_project.this.default_branch_id
}

# Direct (non-pooled) compute host. Hyperdrive does its own pooling; migrations need a direct connection.
output "host" {
  value = local.host
}

output "database_name" {
  value = var.database_name
}

output "owner_role" {
  value = var.owner_role
}

output "app_role" {
  value = neon_role.app.name
}

output "owner_connection_url" {
  description = "Direct connection URL of the owner role, for migrations."
  value       = "postgresql://${var.owner_role}:${urlencode(neon_project.this.database_password)}@${local.host}/${var.database_name}?sslmode=require"
  sensitive   = true
}

output "app_password" {
  description = "Password of the app role, for the Hyperdrive config."
  value       = neon_role.app.password
  sensitive   = true
}

output "app_connection_url" {
  description = "Direct connection URL of the app role."
  value       = "postgresql://${neon_role.app.name}:${urlencode(neon_role.app.password)}@${local.host}/${var.database_name}?sslmode=require"
  sensitive   = true
}
