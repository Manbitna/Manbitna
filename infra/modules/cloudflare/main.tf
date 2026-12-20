locals {
  name_prefix     = "manbitna-${var.environment}"
  worker_name     = local.name_prefix
  worker_hostname = var.worker_subdomain == null ? var.zone_name : "${var.worker_subdomain}.${var.zone_name}"
  zone_id         = var.manage_zone ? cloudflare_zone.this[0].id : var.zone_id
}

# ---------------------------------------------------------------------------------------------
# Zone, registrar settings and DNS: owned by one environment only (production)
# ---------------------------------------------------------------------------------------------

# The zone already exists (created when the domain was registered). It is imported by the
# environment root (envs/production/main.tf), never created here.
resource "cloudflare_zone" "this" {
  count = var.manage_zone ? 1 : 0

  account = {
    id = var.account_id
  }
  name = var.zone_name
  type = "full"

  lifecycle {
    prevent_destroy = true
  }
}

# Registrar settings of the existing registration. The resource has no import: its first apply
# updates the existing registration. Read the plan first (infra/README.md, "Registrar settings").
resource "cloudflare_registrar_domain" "this" {
  count = var.manage_zone && var.manage_registrar ? 1 : 0

  account_id  = var.account_id
  domain_name = var.zone_name
  auto_renew  = true
  locked      = true
  privacy     = true
}

resource "cloudflare_dns_record" "extra" {
  for_each = var.manage_zone ? var.dns_records : {}

  zone_id  = local.zone_id
  type     = each.value.type
  name     = each.value.name
  content  = each.value.content
  ttl      = each.value.ttl
  priority = each.value.priority
  comment  = each.value.comment
  proxied  = false
}

# A zone route takes precedence over a Custom Domain. No script means the exact host bypasses
# the school wildcard and keeps its existing Custom Domain or DNS origin (014 FR-005).
# Keep these even with school routing disabled, so a rollback cannot expose the other Workers.
resource "cloudflare_workers_route" "school_host_exclusions" {
  for_each = var.manage_zone && var.environment == "production" ? toset(["demo", "staging", "send", "rsend", "www"]) : toset([])

  zone_id = local.zone_id
  pattern = "${each.key}.${var.zone_name}/*"
}

resource "cloudflare_dns_record" "school_hosts" {
  count = var.enable_school_hosts ? 1 : 0

  zone_id = local.zone_id
  name    = "*.${var.zone_name}"
  type    = "A"
  content = "192.0.2.1" # Documentation-only address: the Worker, not an origin server, handles requests.
  ttl     = 1
  proxied = true
  comment = "014 FR-001: school hosts, served by the production Worker wildcard route."

  depends_on = [cloudflare_workers_route.school_host_exclusions]

  lifecycle {
    precondition {
      condition     = var.environment == "production" && var.manage_zone && var.worker_subdomain == null
      error_message = "School hosts require the production zone owner and its apex Worker."
    }
  }
}

# ---------------------------------------------------------------------------------------------
# Storage and messaging
# ---------------------------------------------------------------------------------------------

resource "cloudflare_r2_bucket" "logos" {
  account_id = var.account_id
  name       = "${local.name_prefix}-logos"
  location   = var.r2_location
}

# 024 FR-007. Access goes through the Worker binding and school profile authorisation.
resource "cloudflare_r2_bucket" "profile_photos" {
  account_id = var.account_id
  name       = "${local.name_prefix}-profile-photos"
  location   = var.r2_location
}

resource "cloudflare_r2_bucket_lifecycle" "demo_profile_photos" {
  count       = var.environment == "demo" ? 1 : 0
  account_id  = var.account_id
  bucket_name = cloudflare_r2_bucket.profile_photos.name
  rules = [{
    id         = "expire-demo-profile-photos"
    enabled    = true
    conditions = { prefix = "" }
    delete_objects_transition = {
      condition = { type = "Age", max_age = 604800 }
    }
  }]
}

resource "cloudflare_r2_bucket" "exports" {
  account_id = var.account_id
  name       = "${local.name_prefix}-exports"
  location   = var.r2_location
}

# Binding name in the Worker: EMAIL_QUEUE. Producer and consumer are the same Worker, wired in the
# rendered wrangler.jsonc. Omitted in the demo environment (enable_email_queue = false, 010 FR-012).
resource "cloudflare_queue" "email" {
  count = var.enable_email_queue ? 1 : 0

  account_id = var.account_id
  queue_name = "${local.name_prefix}-email"
}

# Dead-letter queue of EMAIL_QUEUE: a message that used up its retries lands here instead of
# vanishing, so an invitation that never went out can be found and sent again. The consumer
# settings (batch size, concurrency, retries, this queue) are rendered into wrangler.jsonc.
resource "cloudflare_queue" "email_dlq" {
  count = var.enable_email_queue ? 1 : 0

  account_id = var.account_id
  queue_name = "${local.name_prefix}-email-dlq"
}

# Binding name in the Worker: TIMETABLE_QUEUE (feature 003, research R4 and R17). Session generation
# runs through it in 14-day windows, one school per message. Producer and consumer are the same
# Worker, wired in the rendered wrangler.jsonc. 003 adds no cron trigger: the daily catch-up is a row
# of the dispatch table behind the single `*/10 * * * *` schedule.
resource "cloudflare_queue" "timetable" {
  account_id = var.account_id
  queue_name = "${local.name_prefix}-timetable"
}

# Dead-letter queue of TIMETABLE_QUEUE: a window that used up its retries lands here instead of
# vanishing; the daily catch-up repairs the gap either way. Consumer settings are rendered into
# wrangler.jsonc.
resource "cloudflare_queue" "timetable_dlq" {
  account_id = var.account_id
  queue_name = "${local.name_prefix}-timetable-dlq"
}

# Binding name in the Worker: EVENTS_QUEUE (feature 004, research R12, R18, R19). The transactional outbox of
# teacher absence, cover and attendance announces its events here, in messages of at most 25 outbox ids of
# one school. 004 only PRODUCES: feature 005 adds the consumer that resolves the recipients and delivers, and
# reuses this queue and binding. 004 adds no cron trigger: the outbox sweep is a row of the dispatch table
# behind the single `*/10 * * * *` schedule.
resource "cloudflare_queue" "events" {
  account_id = var.account_id
  queue_name = "${local.name_prefix}-events"
}

# Dead-letter queue of EVENTS_QUEUE: a message that used up its retries lands here instead of vanishing. It is
# declared with the queue so that 005 only has to name it in the consumer settings it renders; the outbox
# keeps every event either way, and the sweep re-enqueues what was never processed.
resource "cloudflare_queue" "events_dlq" {
  account_id = var.account_id
  queue_name = "${local.name_prefix}-events-dlq"
}

# The deploy renderer uses these limits for the existing Events queue and its DLQ.
locals {
  events_consumer = {
    enabled         = var.events_consumer_enabled
    max_batch_size  = 1
    max_concurrency = 1
    max_retries     = 5
  }
}


# ---------------------------------------------------------------------------------------------
# Hyperdrive: the Worker's only way to the database
# ---------------------------------------------------------------------------------------------

resource "cloudflare_hyperdrive_config" "db" {
  account_id = var.account_id
  name       = "${local.name_prefix}-db"

  origin = {
    scheme   = "postgres"
    host     = var.hyperdrive_origin.host
    port     = 5432
    database = var.hyperdrive_origin.database
    user     = var.hyperdrive_origin.user
    password = var.hyperdrive_origin.password
  }

  # Cached reads could show revoked access, which breaks constitution III (research R2).
  caching = {
    disabled = true
  }
}

# ---------------------------------------------------------------------------------------------
# Worker secret generated here
# ---------------------------------------------------------------------------------------------

resource "random_password" "otp_pepper" {
  length  = 48
  special = false
}

# 036: the store reviewer's six-digit code, only while reviewer access is on (research R3).
resource "random_password" "review_code" {
  count   = var.store_review_email == "" ? 0 : 1
  length  = 6
  special = false
  upper   = false
  lower   = false
  numeric = true
  keepers = {
    email    = var.store_review_email
    rotation = var.store_review_rotation
  }
}

# Root of the self check-in code keys (feature 020 research R1).
resource "random_password" "check_in_secret" {
  length  = 48
  special = false
}
