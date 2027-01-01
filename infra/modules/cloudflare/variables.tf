variable "environment" {
  description = "Environment name: staging, demo or production. Used in resource names."
  type        = string
}

variable "account_id" {
  description = "Cloudflare account id (a variable, never committed)."
  type        = string
}

variable "zone_name" {
  description = "The registered domain."
  type        = string
  default     = "manbitna.com"
}

variable "manage_zone" {
  description = "True in the one environment that owns the zone, its registrar settings and its DNS (production). The others leave it false."
  type        = bool
  default     = false
}

variable "zone_id" {
  description = "Id of the existing zone. Needed by the environment that sets manage_zone (it is imported), optional elsewhere."
  type        = string
  default     = null
}

variable "manage_registrar" {
  description = "Manage auto-renew, transfer lock and privacy with cloudflare_registrar_domain. Only with manage_zone. The resource cannot be imported: review the plan before the first apply."
  type        = bool
  default     = false
}

variable "dns_records" {
  description = "Extra DNS records in the zone, keyed by a stable label: the email provider's SPF, DKIM, MX and DMARC records. Names are relative to the zone (use @ for the apex). Not for the Worker hostname: its record is created by the custom domain at deploy time."
  type = map(object({
    type     = string
    name     = string
    content  = string
    ttl      = optional(number, 1)
    priority = optional(number)
    comment  = optional(string)
  }))
  default = {}
}

variable "worker_subdomain" {
  description = "Subdomain the Worker answers on; null for the zone apex."
  type        = string
  default     = null
}

variable "enable_school_hosts" {
  description = "Enable wildcard school DNS and emit the Wrangler route. Only the production zone owner on the apex can enable it, after the 014 application and slug migration are ready."
  type        = bool
  default     = false
}

variable "r2_location" {
  description = "R2 location hint for the buckets."
  type        = string
  default     = "weur"
}

variable "hyperdrive_origin" {
  description = "The Neon app role, as Hyperdrive connects to it."
  type = object({
    host     = string
    database = string
    user     = string
    password = string
  })
  sensitive = true
}

variable "compatibility_date" {
  description = "Workers compatibility date rendered into wrangler.jsonc."
  type        = string
  default     = "2026-11-01"
}

variable "cron_schedules" {
  description = "Cron triggers (UTC), rendered into wrangler.jsonc. Every tick wakes the database, and Neon bills the time it stays awake, so the default is one tick a day, which runs every job. Workers Free allows 5 triggers per account, shared by all environments. The schedules must include a 02:00 tick (the daily jobs) and never fire twice in the same minute (001 research R16)."
  type        = map(string)
  default = {
    daily = "0 2 * * *"
  }
  validation {
    condition     = contains([1, 2], length(var.cron_schedules))
    error_message = "Use one or two cron triggers per Worker and register jobs in crates/worker/src/schedule.rs (research R16)."
  }
}

variable "code_limiter" {
  description = "Workers rate-limit binding CODE_LIMITER (research R4). Cloudflare allows a period of 10 or 60 seconds."
  type = object({
    namespace_id = string
    limit        = number
    period       = number
  })
  default = {
    namespace_id = "1001"
    limit        = 10
    period       = 60
  }
}

variable "email_consumer" {
  description = "Consumer settings of EMAIL_QUEUE, rendered into wrangler.jsonc (001 research R5). A small batch, because each message costs a database transaction and an HTTP call within the 50 subrequests of a free-plan invocation. One consumer at a time, because the day's email count is read and written without a lock. More than the default 3 retries, because a held invitation is redelivered once per quota day; a message that runs out of retries goes to the dead-letter queue."
  type = object({
    max_batch_size  = number
    max_concurrency = number
    max_retries     = number
  })
  default = {
    max_batch_size  = 5
    max_concurrency = 1
    max_retries     = 20
  }
  validation {
    condition     = var.email_consumer.max_concurrency == 1 && var.email_consumer.max_retries > 3 && var.email_consumer.max_batch_size >= 1 && var.email_consumer.max_batch_size <= 10
    error_message = "EMAIL_QUEUE needs max_concurrency 1, max_retries above 3 and a small max_batch_size (1 to 10)."
  }
}

variable "timetable_consumer" {
  description = "Consumer settings of TIMETABLE_QUEUE, rendered into wrangler.jsonc (003 research R4). One message is one 14-day generation window of one school (at most about 300 rows), so a handler run takes one message: a larger batch would put several windows in one invocation. One consumer at a time, because two windows of the same school would take row locks on the same sessions in a different order. Retries above the default 3, because a window is idempotent and the dead-letter queue is the last resort."
  type = object({
    max_batch_size  = number
    max_concurrency = number
    max_retries     = number
  })
  default = {
    max_batch_size  = 1
    max_concurrency = 1
    max_retries     = 5
  }
  validation {
    condition     = var.timetable_consumer.max_batch_size == 1 && var.timetable_consumer.max_concurrency == 1 && var.timetable_consumer.max_retries > 3
    error_message = "TIMETABLE_QUEUE needs max_batch_size 1, max_concurrency 1 and max_retries above 3."
  }
}

variable "email_daily_limit" {
  description = "Emails a day, sign-in codes included, rendered as the EMAIL_DAILY_LIMIT Worker variable (050 research R5). 100 is Resend's free plan; raise it with the paid plan."
  type        = number
  default     = 100
}

variable "enable_email_queue" {
  description = "Provision EMAIL_QUEUE and its dead-letter queue. False in the demo environment, which sends no outbound mail (feature 010 FR-012)."
  type        = bool
  default     = true
}

variable "events_consumer_enabled" {
  description = "Enable the shared attendance and inbox Events consumer after the 004 projector cutover."
  type        = bool
  default     = false
}

variable "conversations_live_enabled" {
  description = "Enable the SchoolLive Durable Object WebSocket wake path (feature 031 FR-009–011). Leave false until the staging capacity and hibernation checks pass."
  type        = bool
  default     = false
}

variable "log_level" {
  description = "Minimum level of the Worker's own log lines (feature 032): error, warn, info or debug. Debug is off unless an environment sets it here; no code change is needed."
  type        = string
  default     = "info"

  validation {
    condition     = contains(["error", "warn", "info", "debug"], var.log_level)
    error_message = "log_level must be error, warn, info or debug."
  }
}

variable "observability" {
  description = "Workers Observability settings rendered into wrangler.jsonc (logs, invocation logs and traces persisted to the dashboard)."
  type = object({
    logs = object({
      enabled         = bool
      invocation_logs = bool
    })
    traces = object({
      enabled = bool
    })
  })
  default = {
    logs = {
      enabled         = true
      invocation_logs = true
    }
    traces = {
      enabled = true
    }
  }
}

variable "otlp_destinations" {
  description = "032 FR-041: names of the Workers Observability destinations to export to, merged into observability. Null: no export."
  type = object({
    logs   = object({ destinations = list(string) })
    traces = object({ destinations = list(string) })
  })
  default = null
}

variable "privacy_forward_to" {
  description = "035: mailbox that privacy@<zone> forwards to (the founder's). Empty: no Email Routing. A secret, never in the repository."
  type        = string
  default     = ""
  sensitive   = true
}

variable "contact_forward_to" {
  description = "064: mailbox that contact@<zone> forwards to. Empty (the default): reuses privacy_forward_to when set."
  type        = string
  default     = ""
  sensitive   = true
}

variable "store_review_email" {
  description = "036: the store reviewer's sign-in address. Empty (the default): reviewer access is off (REVIEW_SIGN_IN is pushed as `off:store-review`)."
  type        = string
  default     = ""
}

variable "store_review_code" {
  description = "036: the reviewer's six-digit code, from the GitHub repository variable STORE_REVIEW_CODE. Not six digits: access stays off."
  type        = string
  default     = ""
  sensitive   = true
}
