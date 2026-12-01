terraform {
  required_version = ">= 1.10.0"

  required_providers {
    # Community provider, last stable release. The official "neondatabase/neon" (beta) removed the role
    # password from state, which Hyperdrive and the deploy step need. See infra/README.md, "Provider
    # choices", and research R15.
    neon = {
      source  = "kislerdm/neon"
      version = "0.18.0"
    }
    # The app role is created by SQL as the owner (see main.tf), through this provider.
    postgresql = {
      source  = "cyrilgdn/postgresql"
      version = "~> 1.25.0"
    }
    random = {
      source  = "hashicorp/random"
      version = "~> 3.8.1"
    }
  }
}
