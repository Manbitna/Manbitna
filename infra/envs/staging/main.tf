locals {
  environment = "staging"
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

module "neon" {
  source = "../../modules/neon"

  project_name = "manbitna-${local.environment}"
  branch_name  = local.environment
}

module "cloudflare" {
  source = "../../modules/cloudflare"

  environment      = local.environment
  account_id       = var.cloudflare_account_id
  zone_name        = var.zone_name
  worker_subdomain = "staging"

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

  repository  = var.github_repository
  environment = local.environment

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
