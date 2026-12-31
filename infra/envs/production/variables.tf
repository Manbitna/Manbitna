variable "cloudflare_account_id" {
  description = "Cloudflare account id. CI passes it from the Actions variable CLOUDFLARE_ACCOUNT_ID."
  type        = string
}

variable "cloudflare_zone_id" {
  description = "Id of the existing manbitna.com zone, imported on the first apply. CI passes it from the Actions variable CLOUDFLARE_ZONE_ID."
  type        = string
}

variable "zone_name" {
  type    = string
  default = "manbitna.com"
}

variable "manage_registrar" {
  description = "Manage the registrar settings (auto-renew, transfer lock, privacy). Off until the CI token has a registrar permission (infra/bootstrap: no account-token permission group of that name exists)."
  type        = bool
  default     = false
}

variable "email_dns_records" {
  description = "SPF, DKIM, MX and DMARC records of the email provider, copied from its domain page (infra/README.md, Resend). Public values, not secrets. Names are relative to the zone."
  type = map(object({
    type     = string
    name     = string
    content  = string
    ttl      = optional(number, 1)
    priority = optional(number)
    comment  = optional(string)
  }))
  default = {}
}

variable "github_owner" {
  description = "Owner of the repository. CI passes it from the workflow context."
  type        = string
}

variable "github_repository" {
  description = "Repository name without the owner. CI passes it from the workflow context."
  type        = string
}

variable "email_api_key" {
  description = "Resend API key, from the CI secret EMAIL_API_KEY. Passed through to the Worker and to the GitHub environment."
  type        = string
  sensitive   = true
}

variable "inbox_apns_team_id" {
  description = "Apple developer team id that signs APNs provider tokens. Empty until the Apple membership exists."
  type        = string
  default     = ""
}

variable "inbox_apns_key_id" {
  description = "Id of the APNs authentication key (.p8). Empty until the key exists."
  type        = string
  default     = ""
}

variable "inbox_apns_topic" {
  description = "APNs topic: the iOS app's bundle identifier."
  type        = string
  default     = "com.manbitna.app"
}

variable "inbox_apns_host" {
  description = "APNs host: the sandbox for development builds, the production host for the store build."
  type        = string
  default     = "api.push.apple.com"
}

variable "ios_app_ids" {
  description = "Comma-separated iOS app ids (TEAMID.bundleid) published for universal links. Empty publishes none."
  type        = string
  default     = ""
}

variable "inbox_apns_private_key" {
  description = "APNs authentication key (.p8 contents), from the CI secret INBOX_APNS_PRIVATE_KEY. Empty until the key exists."
  type        = string
  sensitive   = true
  default     = ""
}

variable "sentry_token" {
  description = "Sentry API token for the provider (feature 032), from the CI secret TOFU_SENTRY_TOKEN. An internal-integration token with project, team and alert write scopes is enough unless sentry_create_ci_token is true."
  type        = string
  sensitive   = true
}

variable "sentry_organization" {
  type    = string
  default = "dogganidhal"
}

variable "sentry_create_ci_token" {
  description = "Create the organisation token SENTRY_AUTH_TOKEN. Needs an OAuth provider token with org:tokens (infra/README.md, Sentry)."
  type        = bool
  default     = false
}

variable "privacy_forward_to" {
  description = "035: where privacy@manbitna.com forwards. CI passes the secret PRIVACY_FORWARD_TO; empty disables it."
  type        = string
  default     = ""
  sensitive   = true
}

variable "contact_forward_to" {
  description = "064: optional override where contact@manbitna.com forwards. CI passes CONTACT_FORWARD_TO; empty reuses privacy_forward_to."
  type        = string
  default     = ""
  sensitive   = true
}

variable "store_review_email" {
  description = "036: the store reviewer's sign-in address; empty keeps reviewer access off. Set only while a store review needs it (infra/README.md)."
  type        = string
  default     = ""
}

variable "store_review_code" {
  description = "036: the reviewer's six-digit code, from the GitHub repository variable STORE_REVIEW_CODE (readable in the repository settings)."
  type        = string
  default     = ""
  sensitive   = true
}

variable "firebase_project_id" {
  description = "Optional globally unique Firebase production project ID; empty disables provisioning."
  type        = string
  default     = ""
}
