variable "project_id" {
  description = "Globally unique ID of this environment's dedicated Firebase project."
  type        = string
}

variable "android_package_name" {
  description = "Package name of the Android build."
  type        = string
  default     = "com.manbitna.app"
}

variable "environment" {
  description = "Environment name, used in display names."
  type        = string
}
