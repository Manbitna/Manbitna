variable "organization" {
  description = "Sentry organisation slug."
  type        = string
  default     = "dogganidhal"
}

variable "team_slug" {
  type    = string
  default = "manbitna"
}

variable "app_projects" {
  description = "Projects that receive app crash reports (feature 032, R9). manbitna-server is not here: the server has no Sentry source in v1 (R11)."
  type        = set(string)
  default     = ["manbitna-android", "manbitna-ios"]
}

variable "create_ci_token" {
  description = "Create the organisation token for release and debug-file upload. Sentry refuses this call (403) with an internal-integration token: set true only when the provider token is an OAuth token with org:tokens, org:read, org:write and org:ci scopes (infra/README.md, Sentry runbook)."
  type        = bool
  default     = false
}
