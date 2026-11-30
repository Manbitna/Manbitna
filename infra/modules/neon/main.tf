# One Neon project per environment, so that each OpenTofu state owns everything it manages.
# The project's root branch carries the environment name; its default database is owned by the
# owner role. Grants, RLS and everything inside the database stay in migrations.
resource "neon_project" "this" {
  name       = var.project_name
  region_id  = var.region_id
  pg_version = var.pg_version
  org_id     = var.org_id

  store_password = "yes"

  branch {
    name          = var.branch_name
    database_name = var.database_name
    role_name     = var.owner_role
  }

  lifecycle {
    # Destroying the project deletes the data. Remove this line in a reviewed change to tear one down.
    prevent_destroy = true
  }
}

resource "neon_role" "app" {
  project_id = neon_project.this.id
  branch_id  = neon_project.this.default_branch_id
  name       = var.app_role
}

locals {
  host = neon_project.this.database_host
}
