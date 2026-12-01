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
  value = postgresql_role.app.name
}

output "owner_password" {
  description = "Password of the owner role, for the PostgreSQL provider that creates the app role."
  value       = neon_project.this.database_password
  sensitive   = true
}

output "owner_connection_url" {
  description = "Direct connection URL of the owner role, for migrations."
  value       = "postgresql://${var.owner_role}:${urlencode(neon_project.this.database_password)}@${local.host}/${var.database_name}?sslmode=require"
  sensitive   = true
}

output "app_password" {
  description = "Password of the app role, for the Hyperdrive config. Read only once the role exists."
  value       = random_password.app.result
  sensitive   = true
  depends_on  = [postgresql_role.app]
}

output "app_connection_url" {
  description = "Direct connection URL of the app role."
  value       = "postgresql://${postgresql_role.app.name}:${urlencode(random_password.app.result)}@${local.host}/${var.database_name}?sslmode=require"
  sensitive   = true
}
