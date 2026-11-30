variable "environment" {
  description = "Environment name: staging or production. Used in resource names."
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
  description = "Cron triggers (UTC), rendered into wrangler.jsonc. Names document each schedule; the Worker's scheduled handler routes on the cron string."
  type        = map(string)
  default = {
    email_quota_release = "5 0 * * *"   # daily, just after the email provider's quota resets (research R5)
    code_cleanup        = "20 3 * * *"  # daily: rows older than 24 h (data model)
    usage_daily         = "40 23 * * *" # daily: requests, queries and emails into usage_daily (research R14)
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
