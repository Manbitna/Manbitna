# One Neon project per environment, so that each OpenTofu state owns everything it manages.
# The project's root branch carries the environment name; its default database is owned by the
# owner role. Grants, RLS and everything inside the database stay in migrations.
resource "neon_project" "this" {
  name       = var.project_name
  region_id  = var.region_id
  pg_version = var.pg_version
  org_id     = var.org_id

  store_password = "yes"

  # Point-in-time restore window. The free plan allows at most 6 hours (21600 s); the provider's
  # default of 24 hours is refused there (first staging apply, 2026-12-01).
  history_retention_seconds = var.history_retention_seconds

  branch {
    name          = var.branch_name
    database_name = var.database_name
    role_name     = var.owner_role
  }

  # Neon bills CPU size times hours awake, so the cap bounds the bill (001 research R16). The project's own
  # autoscaling limits would not do: they apply only to computes created later.
  primary_compute {
    autoscaling_limit_min_cu = 0.25
    autoscaling_limit_max_cu = 0.5
  }

  lifecycle {
    # Destroying the project deletes the data. Remove this line in a reviewed change to tear one down.
    prevent_destroy = true
  }
}

# The app role is created by SQL, as the owner, never through the Neon API. A role the API creates is a
# member of neon_superuser and holds BYPASSRLS, CREATEROLE, CREATEDB and REPLICATION, and only Neon's own
# admin could take them away: row-level security would not apply to the Worker (first staging deploy,
# 2026-12-01; research R15). A role created by the owner has none of them, and the owner keeps the
# ADMIN option on it, so migration 0001 can set its attributes.

# Staging's first apply made the app role through the API. This deletes such a role, once, before the
# SQL role takes its name; for a new project there is nothing to delete.
resource "terraform_data" "drop_api_app_role" {
  input = "${neon_project.this.id}/${neon_project.this.default_branch_id}/${var.app_role}"

  provisioner "local-exec" {
    interpreter = ["/bin/bash", "-c"]
    command     = <<-EOT
      set -euo pipefail
      url="https://console.neon.tech/api/v2/projects/${neon_project.this.id}/branches/${neon_project.this.default_branch_id}/roles/${var.app_role}"
      code=$(curl -sS -o /dev/null -w '%%{http_code}' -H "Authorization: Bearer $NEON_API_KEY" "$url")
      if [ "$code" = "404" ]; then echo "no API-created ${var.app_role}: nothing to delete"; exit 0; fi
      [ "$code" = "200" ] || { echo "unexpected answer $code from the Neon API"; exit 1; }
      curl -sS -f -X DELETE -H "Authorization: Bearer $NEON_API_KEY" "$url" >/dev/null
      for i in $(seq 1 30); do
        code=$(curl -sS -o /dev/null -w '%%{http_code}' -H "Authorization: Bearer $NEON_API_KEY" "$url")
        [ "$code" = "404" ] && { echo "deleted the API-created ${var.app_role}"; exit 0; }
        sleep 2
      done
      echo "the API-created ${var.app_role} was not deleted in time"; exit 1
    EOT
  }
}

resource "random_password" "app" {
  length  = 40
  special = false
}

resource "postgresql_role" "app" {
  name     = var.app_role
  login    = true
  password = random_password.app.result
  # The defaults are what the app needs: no SUPERUSER, CREATEDB, CREATEROLE, REPLICATION or BYPASSRLS.

  depends_on = [terraform_data.drop_api_app_role]
}

locals {
  host = neon_project.this.database_host
}
