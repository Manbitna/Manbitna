mock_provider "google-beta" {}
mock_provider "google-beta" {
  alias = "bootstrap"
}

run "staging_is_free_and_scoped" {
  command = plan

  variables {
    project_id = "manbitna-notify-test"
  }

  assert {
    condition     = google_project_service.messaging.service == "fcm.googleapis.com" && google_project_service.serviceusage.service == "serviceusage.googleapis.com"
    error_message = "FR-014: enable the correct FCM and quota services for staging."
  }

  assert {
    condition     = google_project.staging.auto_create_network == true
    error_message = "FR-014: disabling the default network makes the provider require Compute billing."
  }

  assert {
    condition     = google_project.staging.deletion_policy == "PREVENT"
    error_message = "The staging project must be protected from accidental deletion."
  }

  assert {
    condition     = google_firebase_android_app.staging.package_name == "com.manbitna.app"
    error_message = "The staging Firebase app must match the Android package."
  }

  assert {
    condition     = google_project_iam_custom_role.sender.permissions == toset(["cloudmessaging.messages.create"])
    error_message = "The FCM sender must have only the send permission."
  }
}
