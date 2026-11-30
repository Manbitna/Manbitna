variable "repository" {
  description = "Repository name (without the owner)."
  type        = string
}

variable "environment" {
  description = "GitHub Actions environment to create for this deployment environment (staging or production)."
  type        = string
}

variable "manage_repository" {
  description = "True in the one environment that owns the repository settings (production). The repository is imported by the environment root."
  type        = bool
  default     = false
}

variable "repository_description" {
  type    = string
  default = "Manbitna: school management for Algerian private schools"
}

variable "repository_visibility" {
  description = "private or public. Private by default so that a plan can never publish the repository by accident."
  type        = string
  default     = "private"

  validation {
    condition     = contains(["private", "public"], var.repository_visibility)
    error_message = "repository_visibility must be private or public."
  }
}

variable "environment_variables" {
  description = "Actions variables of the environment (not secret): account id, environment names, Worker name."
  type        = map(string)
  default     = {}
}

variable "environment_secrets" {
  description = "Actions secrets of the environment, passed through from variables of the environment root."
  type        = map(string)
  default     = {}
  sensitive   = true
}
