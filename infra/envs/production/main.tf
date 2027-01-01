locals {
  environment = "production"
}

# Credentials come from the environment: CLOUDFLARE_API_TOKEN, NEON_API_KEY, GITHUB_TOKEN.
provider "cloudflare" {}

provider "neon" {}

# Feature 032: token from TF_VAR_sentry_token (CI secret TOFU_SENTRY_TOKEN), never written here.
provider "sentry" {
  token = var.sentry_token
}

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

# 037 FR-024: production's own project, never staging's.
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

  # The destinations must exist before a deploy names them.
  depends_on = [terraform_data.grafana_destination]

  # 036: store reviewer sign-in, off unless store_review_email is set.
  store_review_email = var.store_review_email
  store_review_code  = var.store_review_code

  environment      = local.environment
  account_id       = var.cloudflare_account_id
  zone_name        = var.zone_name
  zone_id          = var.cloudflare_zone_id
  manage_zone      = true
  manage_registrar = var.manage_registrar
  dns_records      = var.email_dns_records
  # 035 & 064: privacy@ and contact@ email forwards (infra/README.md).
  privacy_forward_to = var.privacy_forward_to
  contact_forward_to = var.contact_forward_to
  worker_subdomain   = null

  # 032: business steps (policy decisions, data changes) are debug lines. Set back to "info" to stop
  # them if the log volume nears the free allowance.
  log_level = "debug"

  # 032 FR-041: grafana.tf makes the destinations; production only.
  otlp_destinations = local.grafana_export ? {
    logs   = { destinations = ["grafana-logs"] }
    traces = { destinations = ["grafana-traces"] }
  } : null

  # 001 research R16: every 10 minutes during the school day (07:00 to 18:59 in Algeria), hourly outside
  # it so that the database can sleep. The daily jobs run in the hourly 02:00 UTC tick.
  cron_schedules = {
    hourly     = "0 * * * *"
    school_day = "10,20,30,40,50 6-17 * * *"
  }

  # 014: production CI approval gates rollout; deploy validates slugs before attaching the route.
  enable_school_hosts = true

  # 037 FR-025: inbox push dispatch runs on this consumer (005 cutover: the deploy applies migrations first).
  events_consumer_enabled = true

  hyperdrive_origin = {
    host     = module.neon.host
    database = module.neon.database_name
    user     = module.neon.app_role
    password = module.neon.app_password
  }
}

# The Sentry team and projects were created with the CLI on 2026-12-17 (feature 032, R9): adopted, not recreated.
import {
  to = module.sentry.sentry_team.this
  id = "${var.sentry_organization}/manbitna"
}

import {
  for_each = toset(["manbitna-android", "manbitna-ios"])
  to       = module.sentry.sentry_project.this[each.key]
  id       = "${var.sentry_organization}/${each.key}"
}

# manbitna-server exists too but has no error source in v1 (R11): it is not managed. Delete it once with the
# runbook in infra/README.md ("Sentry").
module "sentry" {
  source = "../../modules/sentry"

  organization    = var.sentry_organization
  create_ci_token = var.sentry_create_ci_token
}

module "github" {
  source = "../../modules/github"

  repository        = var.github_repository
  environment       = local.environment
  manage_repository = true
  # The repository is public and has no description (the module defaults are private and a tagline).
  repository_visibility  = "public"
  repository_description = ""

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
    # Release-job inputs of the apps (feature 032, FR-017, FR-021). The token only when the module made it.
    {
      SENTRY_DSN_ANDROID = module.sentry.dsn["manbitna-android"]
      SENTRY_DSN_IOS     = module.sentry.dsn["manbitna-ios"]
    },
    var.sentry_create_ci_token ? { SENTRY_AUTH_TOKEN = module.sentry.ci_auth_token } : {},
  )
}

# 055: release flags. The deploy binds the app to the Worker as FLAGS (tools/deploy/render-wrangler.sh).
module "flagship" {
  source = "../../modules/flagship"

  account_id = var.cloudflare_account_id
  name       = "manbitna-${local.environment}"
}
