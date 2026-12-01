variable "project_name" {
  description = "Neon project name, one project per environment."
  type        = string
}

variable "branch_name" {
  description = "Name of the project's root branch: the environment name (staging) or main (production)."
  type        = string
}

variable "region_id" {
  description = "Neon region. The pilot's data stays in the EU."
  type        = string
  default     = "aws-eu-central-1"
}

variable "pg_version" {
  description = "Postgres major version (research R3)."
  type        = number
  default     = 17
}

variable "org_id" {
  description = "Neon organisation id; null for a personal account."
  type        = string
  default     = null
}

variable "database_name" {
  description = "The application database."
  type        = string
  default     = "manbitna"
}

variable "owner_role" {
  description = "Login role that owns the schema and runs migrations."
  type        = string
  default     = "manbitna_owner"
}

variable "app_role" {
  description = "Login role the Worker uses through Hyperdrive. Grants and RLS stay in migrations."
  type        = string
  default     = "manbitna_app"
}

variable "history_retention_seconds" {
  description = "Point-in-time restore window in seconds. Neon Free allows at most 21600 (6 hours)."
  type        = number
  default     = 21600
}
