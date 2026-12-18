terraform {
  required_version = ">= 1.10.0"

  required_providers {
    sentry = {
      source  = "jianyuan/sentry"
      version = "~> 0.19.0"
    }
  }
}
