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

  # 036: store reviewer sign-in, off unless store_review_email is set.
  store_review_email    = var.store_review_email
  store_review_rotation = var.store_review_rotation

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
