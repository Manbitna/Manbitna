# One-time bootstrap, applied from a laptop (infra/README.md, "Bootstrap").
#
# Creates what the CI pipeline needs before it can run: the R2 bucket that holds the OpenTofu
# state of every environment, and the scoped Cloudflare API token CI uses (also the source of
# the R2 S3 credentials). The state of this directory is small, holds no database secret, is
# encrypted with the passphrase and is committed to the repository.
terraform {
  required_version = ">= 1.10.0"

  required_providers {
    cloudflare = {
      source  = "cloudflare/cloudflare"
      version = "~> 5.27.0"
    }
  }

  backend "local" {
    path = "terraform.tfstate"
  }

  # Key provider declared in TF_ENCRYPTION (see infra/README.md): OpenTofu forbids variables here.
  encryption {
    method "aes_gcm" "main" {
      keys = key_provider.pbkdf2.main
    }

    state {
      method   = method.aes_gcm.main
      enforced = true
    }

    plan {
      method   = method.aes_gcm.main
      enforced = true
    }
  }
}

# Authenticated with CLOUDFLARE_API_TOKEN: a one-off token created by hand in the dashboard with
# "Account API Tokens Write" and R2 write permission. Delete it after the bootstrap.
provider "cloudflare" {}

variable "cloudflare_account_id" {
  description = "Cloudflare account id."
  type        = string
}

variable "state_bucket_name" {
  type    = string
  default = "manbitna-tofu-state"
}

variable "r2_location" {
  type    = string
  default = "weur"
}

variable "ci_token_expires_on" {
  description = "Expiry of the CI token (RFC 3339). Rotate by changing this and applying again."
  type        = string
  default     = null
}

# Account-scoped permission groups the CI token gets. Names are looked up, not hard-coded ids.
variable "account_permissions" {
  description = "Permission group names on the account scope."
  type        = set(string)
  default = [
    "Workers Scripts Write",
    "Workers R2 Storage Write",
    "Queues Write",
    "Hyperdrive Write",
    "Account Settings Read",
    # 055: the release flags.
    "Flagship Write",
    # No registrar permission yet: "Registrar Domains Write" does not exist for account tokens (first
    # bootstrap, 2026-12-01). The output `registrar_permission_candidates` lists the names that might
    # fit; production keeps manage_registrar = false until one is chosen (infra/README.md).
  ]
}

variable "zone_permissions" {
  description = "Permission group names on the zone scope."
  type        = set(string)
  default = [
    "Zone Read",
    "Zone Write",
    "Zone Settings Write",
    "DNS Write",
    "Workers Routes Write",
  ]
}

resource "cloudflare_r2_bucket" "state" {
  account_id = var.cloudflare_account_id
  name       = var.state_bucket_name
  location   = var.r2_location

  lifecycle {
    prevent_destroy = true
  }
}

data "cloudflare_account_api_token_permission_groups_list" "all" {
  account_id = var.cloudflare_account_id
}

locals {
  account_scope = "com.cloudflare.api.account"
  zone_scope    = "com.cloudflare.api.account.zone"

  # name => id, per scope. A name missing from the scope is a plan error naming the permission.
  account_groups = {
    for g in data.cloudflare_account_api_token_permission_groups_list.all.result :
    g.name => g.id if contains(g.scopes, local.account_scope)
  }
  zone_groups = {
    for g in data.cloudflare_account_api_token_permission_groups_list.all.result :
    g.name => g.id if contains(g.scopes, local.zone_scope)
  }
}

resource "cloudflare_account_token" "ci" {
  account_id = var.cloudflare_account_id
  name       = "manbitna-ci"

  lifecycle {
    precondition {
      condition     = length(setsubtract(var.account_permissions, keys(local.account_groups))) == 0
      error_message = "Unknown account permission groups: ${join(", ", tolist(setsubtract(var.account_permissions, keys(local.account_groups))))}. See the output names or the dashboard's token editor."
    }
    precondition {
      condition     = length(setsubtract(var.zone_permissions, keys(local.zone_groups))) == 0
      error_message = "Unknown zone permission groups: ${join(", ", tolist(setsubtract(var.zone_permissions, keys(local.zone_groups))))}."
    }
  }

  policies = [
    {
      effect = "allow"
      permission_groups = [
        for n in sort(tolist(var.account_permissions)) : { id = try(local.account_groups[n], "unknown") }
      ]
      resources = jsonencode({
        "${local.account_scope}.${var.cloudflare_account_id}" = "*"
      })
    },
    {
      effect = "allow"
      permission_groups = [
        for n in sort(tolist(var.zone_permissions)) : { id = try(local.zone_groups[n], "unknown") }
      ]
      resources = jsonencode({
        "${local.account_scope}.${var.cloudflare_account_id}" = {
          "${local.zone_scope}.*" = "*"
        }
      })
    },
  ]

  expires_on = var.ci_token_expires_on
}

# Permission group names (not secret) that could carry the registrar settings, to pick the right one.
output "registrar_permission_candidates" {
  value = sort([for n in keys(local.account_groups) : n if can(regex("(?i)regist|domain", n))])
}

output "state_bucket" {
  value = cloudflare_r2_bucket.state.name
}

output "ci_api_token" {
  description = "Store as the GitHub secret CLOUDFLARE_API_TOKEN."
  value       = cloudflare_account_token.ci.value
  sensitive   = true
}

# R2's S3 API credentials are derived from an API token: the access key id is the token id and the
# secret access key is the SHA-256 of the token value.
output "r2_access_key_id" {
  description = "Store as the GitHub secret R2_ACCESS_KEY_ID (AWS_ACCESS_KEY_ID for the state backend)."
  value       = cloudflare_account_token.ci.id
}

output "r2_secret_access_key" {
  description = "Store as the GitHub secret R2_SECRET_ACCESS_KEY (AWS_SECRET_ACCESS_KEY for the state backend)."
  value       = sha256(cloudflare_account_token.ci.value)
  sensitive   = true
}
