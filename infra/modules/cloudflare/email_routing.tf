# 035: privacy@<zone> (the privacy policy contact) forwards to the founder. Production only, and only
# when PRIVACY_FORWARD_TO is set. Cloudflare emails the destination a verification link once; the
# rule forwards only after it is clicked. Root MX and SPF are added by Email Routing; Resend sends
# from `send.` and is unaffected.
locals {
  privacy_forward = var.manage_zone && nonsensitive(var.privacy_forward_to != "")
}

resource "cloudflare_email_routing_settings" "this" {
  count   = local.privacy_forward ? 1 : 0
  zone_id = local.zone_id
}

resource "cloudflare_email_routing_dns" "this" {
  count   = local.privacy_forward ? 1 : 0
  zone_id = local.zone_id
  name    = var.zone_name

  depends_on = [cloudflare_email_routing_settings.this]
}

resource "cloudflare_email_routing_address" "founder" {
  count      = local.privacy_forward ? 1 : 0
  account_id = var.account_id
  email      = var.privacy_forward_to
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
