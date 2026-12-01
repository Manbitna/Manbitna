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

  environment_variables = {
    CLOUDFLARE_ACCOUNT_ID = var.cloudflare_account_id
    TOFU_ENVIRONMENT      = local.environment
    WORKER_NAME           = module.cloudflare.deploy.worker_name
    APP_ORIGIN            = "https://${module.cloudflare.worker_hostname}"
  }

  environment_secrets = {
    EMAIL_API_KEY = var.email_api_key
  }
}
