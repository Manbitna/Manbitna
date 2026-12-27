# 055: the release flags of one environment (specs/055-gradual-rollout/contracts/flags.md).
# Who a flag targets is changed in the Flagship dashboard (constitution, Infrastructure as code), so
# `rules` and `enabled` are created once and then ignored.
#
# The variations are the strings "on" and "off": cloudflare 5.27 only takes a map of strings, and 5.28
# cannot be used yet (modules/cloudflare/versions.tf).

terraform {
  required_version = ">= 1.10.0"

  required_providers {
    cloudflare = {
      source  = "cloudflare/cloudflare"
      version = "~> 5.27.0"
    }
  }
}

variable "account_id" {
  type = string
}

variable "name" {
  description = "Flagship application name, one per environment."
  type        = string
}

resource "cloudflare_flagship_app" "this" {
  account_id = var.account_id
  name       = var.name
}

locals {
  # `voice-lessons` releases a school. `voice-lessons-teachers` narrows a released school, so it
  # answers on until someone narrows it.
  flags = {
    "voice-lessons"          = { default = "off", description = "055: live voice lessons, by school." }
    "voice-lessons-teachers" = { default = "on", description = "055: narrows voice-lessons to some teachers." }
  }
}

resource "cloudflare_flagship_flag" "this" {
  for_each = local.flags

  account_id        = var.account_id
  app_id            = cloudflare_flagship_app.this.id
  key               = each.key
  description       = each.value.description
  default_variation = each.value.default
  variations        = { on = "on", off = "off" }
  # Disabled serves the default. Enable in the dashboard before adding rules.
  enabled = false
  rules   = []

  lifecycle {
    ignore_changes = [enabled, rules]
  }
}

output "app_id" {
  value = cloudflare_flagship_app.this.id
}
