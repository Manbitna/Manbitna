locals {
  environment = "demo"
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
  worker_subdomain = "demo"

  # Feature 010 (FR-012, research R11): no email queue and no email secret in the demo environment.
  enable_email_queue      = false
  events_consumer_enabled = true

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

  environment_secrets = {}
}
