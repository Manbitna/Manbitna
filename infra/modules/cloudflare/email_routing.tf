# 035 & 064: privacy@<zone> and contact@<zone> forward to the founder (or dedicated contact_forward_to).
# Production only, and only when an address is set. Cloudflare emails each destination a verification link
# once; a rule forwards only after it is clicked. Root MX and SPF are added by Email Routing; Resend sends
# from `send.` and is unaffected.
locals {
  privacy_forward     = var.manage_zone && nonsensitive(var.privacy_forward_to != "")
  contact_destination = var.contact_forward_to != "" ? var.contact_forward_to : var.privacy_forward_to
  contact_forward     = var.manage_zone && nonsensitive(local.contact_destination != "")
  separate_contact    = var.manage_zone && nonsensitive(var.contact_forward_to != "" && var.contact_forward_to != var.privacy_forward_to)
  email_routing_on    = local.privacy_forward || local.contact_forward
}

resource "cloudflare_email_routing_settings" "this" {
  count   = local.email_routing_on ? 1 : 0
  zone_id = local.zone_id
}

resource "cloudflare_email_routing_dns" "this" {
  count   = local.email_routing_on ? 1 : 0
  zone_id = local.zone_id
  name    = var.zone_name

  depends_on = [cloudflare_email_routing_settings.this]
}

resource "cloudflare_email_routing_address" "founder" {
  count      = local.privacy_forward ? 1 : 0
  account_id = var.account_id
  email      = var.privacy_forward_to
}

resource "cloudflare_email_routing_address" "contact" {
  count      = local.separate_contact ? 1 : 0
  account_id = var.account_id
  email      = var.contact_forward_to
}

resource "cloudflare_email_routing_rule" "privacy" {
  count   = local.privacy_forward ? 1 : 0
  zone_id = local.zone_id
  name    = "privacy contact (035)"
  enabled = true

  matchers = [{ type = "literal", field = "to", value = "privacy@${var.zone_name}" }]
  actions  = [{ type = "forward", value = [var.privacy_forward_to] }]

  depends_on = [cloudflare_email_routing_address.founder, cloudflare_email_routing_dns.this]
}

resource "cloudflare_email_routing_rule" "contact" {
  count   = local.contact_forward ? 1 : 0
  zone_id = local.zone_id
  name    = "school onboarding contact (064)"
  enabled = true

  matchers = [{ type = "literal", field = "to", value = "contact@${var.zone_name}" }]
  actions  = [{ type = "forward", value = [local.contact_destination] }]

  depends_on = [
    cloudflare_email_routing_address.founder,
    cloudflare_email_routing_address.contact,
    cloudflare_email_routing_dns.this,
  ]
}
