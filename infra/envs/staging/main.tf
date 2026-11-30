locals {
  environment = "staging"
}

# Credentials come from the environment: CLOUDFLARE_API_TOKEN, NEON_API_KEY, GITHUB_TOKEN.
provider "cloudflare" {}

provider "neon" {}

provider "github" {
  owner = var.github_owner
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
