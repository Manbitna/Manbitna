# Feature 032 (R9). The team and the three projects were created with the Sentry CLI on 2026-12-17; the
# environment root imports them (import blocks live in the root, OpenTofu allows them nowhere else).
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
  platform     = endswith(each.key, "android") ? "android" : "apple-ios"

  # No IP address and no data scrubbing gaps: the apps already send no person identifier (FR-013).
  scrub_ip_addresses     = true
  data_scrubber          = true
  data_scrubber_defaults = true
}

# One key per project, named for this module. The key Sentry made with each project ("Default") stays
# unmanaged; revoke it once the apps use this one.
resource "sentry_key" "this" {
  for_each = var.app_projects

  organization = var.organization
  project      = sentry_project.this[each.key].slug
  name         = "manbitna-release"
}

# FR-019: a first-seen error or crash type, or one back after a fix, emails the owner; the same issue is
# not sent again within 24 hours (frequency is in minutes).
resource "sentry_issue_alert" "new_issue" {
  for_each = var.app_projects

  organization = var.organization
  project      = sentry_project.this[each.key].slug
  name         = "New or regressed issue"

  action_match = "any"
  filter_match = "all"
  frequency    = 1440

  conditions_v2 = [
    { first_seen_event = {} },
    { regression_event = {} },
  ]

  actions_v2 = [
    {
      notify_email = {
        target_type      = "IssueOwners"
        fallthrough_type = "ActiveMembers"
      }
    },
  ]
}

# Release and debug-file upload (R16). Gated: see var.create_ci_token.
resource "sentry_organization_auth_token" "ci" {
  count = var.create_ci_token ? 1 : 0

  organization = var.organization
  name         = "manbitna-github-actions"
}
