output "project_id" {
  value = google_project.staging.project_id
}

output "android_app_id" {
  value = google_firebase_android_app.staging.app_id
}

output "sender_email" {
  value = google_service_account.sender.email
}

output "infra_ci_email" {
  value = google_service_account.infra_ci.email
}

# Firebase Android client configuration is public app configuration, not the
# server credential. The remote state remains encrypted by the staging root.
output "android_api_key" {
  value = jsondecode(base64decode(data.google_firebase_android_app_config.staging.config_file_contents)).client[0].api_key[0].current_key
}

output "android_sender_id" {
  value = jsondecode(base64decode(data.google_firebase_android_app_config.staging.config_file_contents)).project_info.project_number
}
