locals {
  environment = "staging"
}

# Credentials come from the environment: CLOUDFLARE_API_TOKEN, NEON_API_KEY, GITHUB_TOKEN.
provider "cloudflare" {}

provider "neon" {}

# ADC or the CI-provided Google credential; configured only for the optional Firebase module.
provider "google-beta" {
  project               = var.firebase_project_id
  billing_project       = var.firebase_project_id
  user_project_override = true
}

provider "google-beta" {
  alias                 = "bootstrap"
  user_project_override = false
}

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

# Opt in only after the staging CI identity is bootstrapped and the plan is reviewed.
module "firebase" {
  count  = var.firebase_project_id == "" ? 0 : 1
  source = "../../modules/firebase"

  providers = {
    google-beta           = google-beta
    google-beta.bootstrap = google-beta.bootstrap
  }

  project_id  = var.firebase_project_id
  environment = local.environment
}

module "neon" {
  source = "../../modules/neon"

  project_name = "manbitna-${local.environment}"
  branch_name  = local.environment
}

module "cloudflare" {
  source = "../../modules/cloudflare"

  # 036: store reviewer sign-in, off unless store_review_email is set.
  store_review_email = var.store_review_email
  store_review_code  = var.store_review_code

  environment      = local.environment
  account_id       = var.cloudflare_account_id
  zone_name        = var.zone_name
  worker_subdomain = "staging"

  # Feature 005's projector is deployed; staging handles fictional data only.
  # The consumer is attached by the application deploy after the database migrations.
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
    var.firebase_project_id == "" ? {} : {
      INBOX_FCM_PROJECT           = module.firebase[0].project_id
      ANDROID_FIREBASE_APP_ID     = module.firebase[0].android_app_id
      ANDROID_FIREBASE_PROJECT_ID = module.firebase[0].project_id
      ANDROID_FIREBASE_API_KEY    = module.firebase[0].android_api_key
      ANDROID_FIREBASE_SENDER_ID  = module.firebase[0].android_sender_id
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
    var.firebase_project_id == "" ? {} : { INBOX_FCM_CLIENT_EMAIL = module.firebase[0].sender_email },
    nonsensitive(var.inbox_apns_private_key != "") ? { INBOX_APNS_PRIVATE_KEY = var.inbox_apns_private_key } : {},
  )
}

# 055: release flags. The deploy binds the app to the Worker as FLAGS (tools/deploy/render-wrangler.sh).
module "flagship" {
  source = "../../modules/flagship"

  account_id = var.cloudflare_account_id
  name       = "manbitna-${local.environment}"
}
