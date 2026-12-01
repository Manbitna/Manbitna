# Resend's records for sending from manbitna.com (public DNS data, not secrets; infra/README.md,
# "Resend"). They were first written by Resend's "Auto configure" (2026-12-01) and are adopted by the
# import blocks in main.tf. TXT contents keep the quotes Cloudflare stores, so plans stay empty.
# Names are full names, as the Cloudflare API returns them. No MX: the domain receives no mail (001 R5).
email_dns_records = {
  dkim = {
    type    = "TXT"
    name    = "resend._domainkey.manbitna.com"
    content = "\"p=MIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQDbyCTCmDzgnyYPWwsVzJVr/rHe1UilIPEemDJDzm4ldIayhxOfQIsmINXHVz6C9TmFgC/Ka2TA6yyFwAgVAszsttnAawRy9AQbeswz6Uv0hCvl5TpzdSy3re+T1qc8c3zC10VOegXC78A9Kb/ORh2Qc1n8gh579E7G6aA9yh5rDQIDAQAB\""
    ttl     = 3600
  }
  send = {
    type    = "CNAME"
    name    = "send.manbitna.com"
    content = "send.forge.rmta.net"
    ttl     = 3600
  }
  rsend = {
    type    = "CNAME"
    name    = "rsend.manbitna.com"
    content = "rsend-euw1.forge.rmta.net"
    ttl     = 3600
  }
  dmarc = {
    type    = "TXT"
    name    = "_dmarc.manbitna.com"
    content = "\"v=DMARC1; p=reject;\""
    ttl     = 1
  }
}
