terraform {
  required_version = ">= 1.10.0"

  required_providers {
    # 5.27.x is the last line that still has cloudflare_registrar_domain (removed in 5.28.0, with no
    # replacement). Move to a newer minor only after the registrar settings have another home.
    cloudflare = {
      source  = "cloudflare/cloudflare"
      version = "~> 5.27.0"
    }
    random = {
      source  = "hashicorp/random"
      version = "~> 3.8.1"
    }
  }
}
