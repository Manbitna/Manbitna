# Message contract

Exact lines and detail rows: [content.md](content.md). A test renders every row and variant and compares it to that file.

- One builder turns facts into `line` and ordered `details` (label key, value).
- Push: title = school name, prompt = `line`. Email: subject = heading = `line`, then `details`, one button, category, preference link, school identity.
- Fluent keys: `notify-<row>-<variant>`, `notify-label-<field>`; every row of the spec inventory and every variant has one in ar, fr and en (a test fails otherwise).
- `title` is optional on the create and correct requests of notice drafts, suggestions and threads, and returned on list and item reads (additive to 005 and 030 contracts).
- A missing optional fact uses the shorter variant of the line, never an empty slot.
- Child names only when the source item is about that child and the recipient is linked to them at claim.
- Connector: tools `notification_preferences_get` and `notification_preferences_set`, same shape as the API.
