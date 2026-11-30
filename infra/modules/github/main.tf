# Repository settings: owned by one environment only (production). The repository exists already;
# it is imported by the environment root.
resource "github_repository" "this" {
  count = var.manage_repository ? 1 : 0

  name        = var.repository
  description = var.repository_description
  visibility  = var.repository_visibility

  has_issues   = true
  has_projects = false
  has_wiki     = false

  # The project pushes to main and uses no pull requests for now (AGENTS.md); no branch protection here.
  allow_merge_commit     = true
  allow_squash_merge     = true
  allow_rebase_merge     = true
  delete_branch_on_merge = true

  lifecycle {
    prevent_destroy = true
  }
}

resource "github_repository_environment" "this" {
  repository  = var.repository
  environment = var.environment
}

resource "github_actions_environment_variable" "this" {
  for_each = var.environment_variables

  repository    = var.repository
  environment   = github_repository_environment.this.environment
  variable_name = each.key
  value         = each.value
}

resource "github_actions_environment_secret" "this" {
  # Only the names are used as keys; the values stay sensitive.
  for_each = toset(nonsensitive(keys(var.environment_secrets)))

  repository  = var.repository
  environment = github_repository_environment.this.environment
  secret_name = each.key
  value       = var.environment_secrets[each.key]
}
