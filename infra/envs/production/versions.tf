terraform {
  required_version = ">= 1.10.0"

  required_providers {
    google-beta = {
      source  = "hashicorp/google-beta"
      version = "~> 7.20"
    }
    cloudflare = {
      source  = "cloudflare/cloudflare"
      version = "~> 5.27.0"
    }
    neon = {
      source  = "kislerdm/neon"
      version = "0.18.0"
    }
    github = {
      source  = "integrations/github"
      version = "~> 6.13.0"
    }
    sentry = {
      source  = "jianyuan/sentry"
      version = "~> 0.19.0"
    }
    grafana = {
      source  = "grafana/grafana"
      version = "~> 3.25"
    }
    random = {
      source  = "hashicorp/random"
      version = "~> 3.8.1"
    }
    postgresql = {
      source  = "cyrilgdn/postgresql"
      version = "~> 1.25.0"
    }
  }

  # State on the R2 bucket created by infra/bootstrap. OpenTofu cannot read variables in a backend
  # block, so the two account-specific settings come from the environment (CI sets them):
  #   AWS_ENDPOINT_URL_S3     = https://<cloudflare account id>.r2.cloudflarestorage.com
  #   AWS_ACCESS_KEY_ID / AWS_SECRET_ACCESS_KEY = the R2 state credentials (bootstrap outputs)
  backend "s3" {
    bucket = "manbitna-tofu-state"
    key    = "envs/production/terraform.tfstate"
    region = "auto"

    use_path_style              = true
    skip_credentials_validation = true
    skip_region_validation      = true
    skip_requesting_account_id  = true
    skip_metadata_api_check     = true
    skip_s3_checksum            = true

    # Native S3 locking: R2 enforces the conditional writes it needs (check-conditional-writes.sh
    # passed in the first infra-bootstrap run, 2026-12-01). The concurrency groups stay as well.
    use_lockfile = true
  }

  # Client-side encryption of state and plans. The key provider is declared in the TF_ENCRYPTION
  # environment variable, because OpenTofu forbids variables here and the passphrase is a CI secret:
  #   key_provider "pbkdf2" "main" { passphrase = "<TOFU_STATE_PASSPHRASE>" }
  # enforced = true makes OpenTofu refuse unencrypted state or plans.
  encryption {
    method "aes_gcm" "main" {
      keys = key_provider.pbkdf2.main
    }

    state {
      method   = method.aes_gcm.main
      enforced = true
    }

    plan {
      method   = method.aes_gcm.main
      enforced = true
    }
  }
}
