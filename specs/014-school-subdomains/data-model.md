# School address data

- `schools.slug` remains the only address key: unique, 3–40 lowercase ASCII letters, digits or
  hyphens, beginning and ending with a letter or digit. Reserved platform labels cannot be assigned.
  The migration validates existing rows; it does not rename them.
- `app.school_host_id(text)` returns the UUID for one exact nonclosed slug, or null. It returns no
  school profile, does not create request context, and is not an authorization check.
- Sessions, memberships, invitations, logos and inbox locators keep their existing representations.
  Host selection introduces no school data to seed.
