variable "project_id" {
  description = "Globally unique ID for the dedicated staging Firebase project."
  type        = string
}

variable "android_package_name" {
  description = "Package name of the staging Android build."
  type        = string
  default     = "com.manbitna.app"
}
