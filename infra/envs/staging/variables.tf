variable "cloudflare_account_id" {
  description = "Cloudflare account id. CI passes it from the Actions variable CLOUDFLARE_ACCOUNT_ID."
  type        = string
}

variable "zone_name" {
  type    = string
  default = "manbitna.com"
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
  default     = "api.sandbox.push.apple.com"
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
  description = "Optional globally unique Firebase staging project ID; empty disables provisioning."
  type        = string
  default     = ""
}
