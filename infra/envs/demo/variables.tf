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
