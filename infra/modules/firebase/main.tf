# 037 FR-014, FR-024: one project per environment (the resource labels say staging for state
# continuity). No billing account, analytics, databases, or credential
# keys are declared here. The sender key is never written to OpenTofu state.
resource "google_project" "staging" {
  provider   = google-beta.bootstrap
  # Google caps project names at 30 characters.
  name       = "Manbitna notifications ${var.environment == "production" ? "prod" : var.environment}"
  project_id = var.project_id
  # FR-014: false makes the Google provider enable Compute Engine to delete
  # the default network, which requires billing even when FCM itself is free.
  # Leave the provider default alone; this project creates no compute resources.
  auto_create_network = true
  deletion_policy     = "PREVENT"
}

resource "google_project_service" "firebase" {
  provider           = google-beta.bootstrap
  project            = google_project.staging.project_id
  service            = "firebase.googleapis.com"
  disable_on_destroy = false
}

resource "google_project_service" "messaging" {
  provider           = google-beta
  project            = google_project.staging.project_id
  service            = "fcm.googleapis.com"
  disable_on_destroy = false

  depends_on = [google_firebase_project.staging]
}

resource "google_project_service" "serviceusage" {
  provider           = google-beta.bootstrap
  project            = google_project.staging.project_id
  service            = "serviceusage.googleapis.com"
  disable_on_destroy = false
}

resource "google_project_service" "iam" {
  provider           = google-beta.bootstrap
  project            = google_project.staging.project_id
  service            = "iam.googleapis.com"
  disable_on_destroy = false

  depends_on = [google_project_service.serviceusage]
}

resource "google_firebase_project" "staging" {
  provider = google-beta
  project  = google_project.staging.project_id

  depends_on = [google_project_service.firebase, google_project_service.serviceusage]
}

resource "google_firebase_android_app" "staging" {
  provider        = google-beta
  project         = google_project.staging.project_id
  display_name    = "Manbitna Android ${var.environment}"
  package_name    = var.android_package_name
  deletion_policy = "PREVENT"

  depends_on = [google_firebase_project.staging]
}

resource "google_service_account" "sender" {
  provider     = google-beta
  project      = google_project.staging.project_id
  account_id   = "push-sender"
  display_name = "Manbitna ${var.environment} push sender"

  depends_on = [google_project_service.iam]
}

resource "google_project_iam_custom_role" "sender" {
  provider    = google-beta
  project     = google_project.staging.project_id
  role_id     = "manbitnaPushSender"
  title       = "Manbitna push sender"
  permissions = ["cloudmessaging.messages.create"]

  depends_on = [google_project_service.messaging]
}

resource "google_project_iam_member" "sender" {
  provider = google-beta
  project  = google_project.staging.project_id
  role     = google_project_iam_custom_role.sender.name
  member   = "serviceAccount:${google_service_account.sender.email}"
}

# CI manages only this project after the one-time project-creation bootstrap. The
# bootstrap credential and all service-account keys are supplied outside state.
resource "google_service_account" "infra_ci" {
  provider     = google-beta
  project      = google_project.staging.project_id
  account_id   = "infra-ci"
  display_name = "Manbitna ${var.environment} infrastructure CI"

  depends_on = [google_project_service.iam]
}

resource "google_project_iam_member" "infra_ci" {
  provider = google-beta
  for_each = toset([
    "roles/browser",
    "roles/firebase.admin",
    "roles/iam.roleAdmin",
    "roles/iam.serviceAccountAdmin",
    "roles/resourcemanager.projectIamAdmin",
    "roles/serviceusage.serviceUsageAdmin",
  ])
  project = google_project.staging.project_id
  role    = each.value
  member  = "serviceAccount:${google_service_account.infra_ci.email}"
}

data "google_firebase_android_app_config" "staging" {
  provider = google-beta
  project  = google_project.staging.project_id
  app_id   = google_firebase_android_app.staging.app_id
}

resource "google_project_iam_custom_role" "infra_project_metadata" {
  provider    = google-beta
  project     = google_project.staging.project_id
  role_id     = "manbitnaInfraProjectMetadata"
  title       = "Manbitna infrastructure project metadata"
  permissions = ["resourcemanager.projects.get", "resourcemanager.projects.update"]

  depends_on = [google_project_service.serviceusage]
}

resource "google_project_iam_member" "infra_project_metadata" {
  provider = google-beta
  project  = google_project.staging.project_id
  role     = google_project_iam_custom_role.infra_project_metadata.name
  member   = "serviceAccount:${google_service_account.infra_ci.email}"
}
