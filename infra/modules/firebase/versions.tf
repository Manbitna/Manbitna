terraform {
  required_providers {
    google-beta = {
      source                = "hashicorp/google-beta"
      version               = "~> 7.20"
      configuration_aliases = [google-beta.bootstrap]
    }
  }
}
