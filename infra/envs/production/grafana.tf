# 032 FR-041: production's logs and traces also go to the founder's Grafana Cloud. The provider (5.27) has
# no resource for Workers Observability destinations, so the API is called here. CLOUDFLARE_API_TOKEN needs
# "Workers Observability Write". Unset either secret and nothing is exported.
variable "grafana_otlp_endpoint" {
  description = "Grafana Cloud OTLP base URL, ending in /otlp (CI secret GRAFANA_OTLP_ENDPOINT)."
  type        = string
  default     = ""
  sensitive   = true
}

variable "grafana_otlp_authorization" {
  description = "Value of the Authorization header, \"Basic ...\" (CI secret GRAFANA_OTLP_AUTHORIZATION)."
  type        = string
  default     = ""
  sensitive   = true
}

locals {
  grafana_export = nonsensitive(var.grafana_otlp_endpoint != "" && var.grafana_otlp_authorization != "")
}

resource "terraform_data" "grafana_destination" {
  for_each = toset(local.grafana_export ? ["logs", "traces"] : [])

  triggers_replace = sha256("${var.grafana_otlp_endpoint} ${var.grafana_otlp_authorization}")

  provisioner "local-exec" {
    interpreter = ["/bin/bash", "-c"]
    environment = {
      NAME          = "grafana-${each.key}"
      SIGNAL        = each.key
      ENDPOINT      = var.grafana_otlp_endpoint
      AUTHORIZATION = var.grafana_otlp_authorization
      API           = "https://api.cloudflare.com/client/v4/accounts/${var.cloudflare_account_id}/workers/observability/destinations"
    }
    command = <<-EOT
      set -euo pipefail
      call() { curl -sS --fail-with-body -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" -H "Content-Type: application/json" "$@"; }
      slug=$(call "$API?perPage=50" | jq -r --arg n "$NAME" '.result[] | select(.name == $n) | .slug')
      config=$(jq -n '{type: "logpush", url: "\(env.ENDPOINT | rtrimstr("/"))/v1/\(env.SIGNAL)", headers: {Authorization: env.AUTHORIZATION}}')
      if [ -n "$slug" ]; then
        jq -n --argjson c "$config" '{enabled: true, configuration: ($c + {replaceHeaders: true})}' |
          call -X PATCH --data-binary @- "$API/$slug" >/dev/null
      else
        jq -n --argjson c "$config" '{name: env.NAME, enabled: true, configuration: ($c + {logpushDataset: "opentelemetry-\(env.SIGNAL)"})}' |
          call -X POST --data-binary @- "$API" >/dev/null
      fi
    EOT
  }
}
