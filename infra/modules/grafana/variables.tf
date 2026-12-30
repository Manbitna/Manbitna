variable "alert_email" {
  description = "Owner email address for Grafana Cloud alert notifications."
  type        = string
  sensitive   = true
}

variable "folder_title" {
  description = "Grafana folder containing Manbitna business monitoring dashboards and alert rules."
  type        = string
  default     = "Manbitna - Business Monitoring"
}

variable "prometheus_datasource_uid" {
  description = "UID of the Grafana Cloud Mimir/Prometheus datasource."
  type        = string
  default     = "grafanacloud-prom"
}

variable "loki_datasource_uid" {
  description = "UID of the Grafana Cloud Loki logs datasource."
  type        = string
  default     = "grafanacloud-logs"
}

variable "email_daily_limit" {
  description = "Configured daily email cap for free-tier runway alerts."
  type        = number
  default     = 100
}
