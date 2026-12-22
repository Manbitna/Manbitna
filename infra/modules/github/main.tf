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

  # Changes reach main through pull requests (AGENTS.md); the required check is the ruleset below.
  allow_merge_commit     = true
  allow_squash_merge     = true
  allow_rebase_merge     = true
  delete_branch_on_merge = true

  lifecycle {
    prevent_destroy = true
  }
}

# 042 FR-001: a pull request merges only when `ci-ok` of ci.yml passed. It adds to the hand-made
# "Main" ruleset (pull requests, linear history) and does not replace it.
resource "github_repository_ruleset" "required_checks" {
  count = var.manage_repository ? 1 : 0

  name        = "Required checks"
  repository  = github_repository.this[0].name
  target      = "branch"
  enforcement = "active"

  conditions {
    ref_name {
      include = ["~DEFAULT_BRANCH"]
      exclude = []
    }
  }

  # For emergencies only, and only through a pull request.
  bypass_actors {
    actor_id    = 1
    actor_type  = "OrganizationAdmin"
    bypass_mode = "pull_request"
  }

  rules {
    required_status_checks {
      required_check {
        context        = "ci-ok"
        integration_id = 15368 # GitHub Actions
      }
    }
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
