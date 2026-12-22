# Feature 032. The production environment imports the existing team and mobile projects.
resource "sentry_team" "this" {
  organization = var.organization
  name         = var.team_slug
  slug         = var.team_slug
}

resource "sentry_project" "this" {
  for_each = var.app_projects

  organization = var.organization
  name         = each.key
  slug         = each.key
  teams        = [sentry_team.this.slug]
  platform     = lookup({ manbitna-web = "javascript", manbitna-android = "android" }, each.key, "apple-ios")

  # No IP address and no data scrubbing gaps: the apps already send no person identifier (FR-013).
  scrub_ip_addresses     = true
  data_scrubber          = true
  data_scrubber_defaults = true
}

# One release key per project. Sentry may also create a default key.
resource "sentry_key" "this" {
  for_each = var.app_projects

  organization = var.organization
  project      = sentry_project.this[each.key].slug
  name         = "manbitna-release"
}

# FR-019 alerts are not declared here: creating a rule through the provider's `sentry_issue_alert` returns
# 404 from Sentry's current API (the resource is deprecated). Each new project already carries Sentry's
# default issue alert, which emails issue owners about new issues; infra/README.md says what to check.

# Release and debug-file upload (R16). Gated: see var.create_ci_token.
resource "sentry_organization_auth_token" "ci" {
  count = var.create_ci_token ? 1 : 0

  organization = var.organization
  name         = "manbitna-github-actions"
}
