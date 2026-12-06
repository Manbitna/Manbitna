locals {
  environment = "production"
}

# Credentials come from the environment: CLOUDFLARE_API_TOKEN, NEON_API_KEY, GITHUB_TOKEN.
provider "cloudflare" {}

provider "neon" {}

provider "github" {
  owner = var.github_owner
}

# Connects as the owner, directly (not pooled), to create the app role by SQL (modules/neon).
provider "postgresql" {
  host            = module.neon.host
  port            = 5432
  database        = module.neon.database_name
  username        = module.neon.owner_role
  password        = module.neon.owner_password
  sslmode         = "require"
  superuser       = false
  connect_timeout = 15
}

# The API-created app role of staging's first apply leaves the state without an API call; the module
# deletes it (terraform_data.drop_api_app_role) before creating the SQL role. A no-op where it never existed.
removed {
  from = module.neon.neon_role.app

  lifecycle {
    destroy = false
  }
}

# Production owns the pieces that exist once per domain and once per repository: the zone and
# its registrar settings and DNS, and the repository settings. Both already exist, so they are
# imported. An import block is a no-op once the resource is in state.
import {
  to = module.cloudflare.cloudflare_zone.this[0]
  id = var.cloudflare_zone_id
}

import {
  to = module.github.github_repository.this[0]
  id = var.github_repository
}

module "neon" {
  source = "../../modules/neon"

  project_name = "manbitna-${local.environment}"
  branch_name  = "main"
}

# The email records already exist (written by Resend's "Auto configure"); they are adopted, not created
# twice. Ids from the infra-diagnose workflow (2026-12-01). A no-op once they are in the state.
locals {
  email_dns_record_ids = {
    dkim  = "9c930f1cf94011a6a651f002c218e2fd"
    send  = "c718fadbfe81f3bd5227f73ac4f6ce7a"
    rsend = "7a3454945a11d856302e33c9bdeb774d"
    dmarc = "fd27809d984edc580aaaab3cb28ca1d5"
  }
}

import {
  for_each = local.email_dns_record_ids
  to       = module.cloudflare.cloudflare_dns_record.extra[each.key]
  id       = "${var.cloudflare_zone_id}/${each.value}"
}

module "cloudflare" {
  source = "../../modules/cloudflare"

  environment      = local.environment
  account_id       = var.cloudflare_account_id
  zone_name        = var.zone_name
  zone_id          = var.cloudflare_zone_id
  manage_zone      = true
  manage_registrar = var.manage_registrar
  dns_records      = var.email_dns_records
  worker_subdomain = null

  # 014: production CI approval gates rollout; deploy validates slugs before attaching the route.
  enable_school_hosts = true

  # Enable when feature 004's audience projectors and cutover are ready.
  events_consumer_enabled = false

  hyperdrive_origin = {
    host     = module.neon.host
    database = module.neon.database_name
    user     = module.neon.app_role
    password = module.neon.app_password
  }
}

module "github" {
  source = "../../modules/github"

  repository        = var.github_repository
  environment       = local.environment
  manage_repository = true

  # The iOS app (feature 017): APNs sender settings and universal-link app IDs. A value left empty is not
  # created, because GitHub does not take blank variables or secrets; the Worker then reports APNs as not
  # configured and publishes no app IDs.
  environment_variables = merge(
    {
      CLOUDFLARE_ACCOUNT_ID = var.cloudflare_account_id
      TOFU_ENVIRONMENT      = local.environment
      WORKER_NAME           = module.cloudflare.deploy.worker_name
      APP_ORIGIN            = "https://${module.cloudflare.worker_hostname}"
    },
    {
      for name, value in {
        INBOX_APNS_TEAM_ID = var.inbox_apns_team_id
        INBOX_APNS_KEY_ID  = var.inbox_apns_key_id
        INBOX_APNS_TOPIC   = var.inbox_apns_topic
        INBOX_APNS_HOST    = var.inbox_apns_host
        IOS_APP_IDS        = var.ios_app_ids
      } : name => value if value != ""
    },
  )

  environment_secrets = merge(
    { EMAIL_API_KEY = var.email_api_key },
    nonsensitive(var.inbox_apns_private_key != "") ? { INBOX_APNS_PRIVATE_KEY = var.inbox_apns_private_key } : {},
  )
}
