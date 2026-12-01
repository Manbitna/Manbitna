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
