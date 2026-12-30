output "folder_uid" {
  description = "UID of the Manbitna business monitoring folder in Grafana."
  value       = grafana_folder.manbitna.uid
}

output "dashboard_urls" {
  description = "Relative URLs of provisioned dashboards."
  value       = { for k, d in grafana_dashboard.this : k => d.url }
}
