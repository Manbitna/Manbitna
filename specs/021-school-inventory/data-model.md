# Data model: School inventory

## `inventory_items`

| Column | Type | Rules |
|---|---|---|
| `id` | uuid | UUIDv7 from the caller |
| `school_id` | uuid | tenant, row-level security |
| `number` | integer | 1 to 999999, unique per school, retired items included |
| `kind` | text | 1 to 60 characters, the school's word |
| `room_id` | uuid, null | `(school_id, room_id)` references `rooms`; an archived room cannot be newly assigned |
| `needs_repair` | boolean | default false |
| `note` | text, null | at most 200 characters; no email address or phone number |
| `retired_at` | timestamptz, null | set by retire, cleared by restore; a retired item cannot change |

The application role may select and insert, and update every column except `id` and `school_id`.
It may not delete.

## History

`audit_events` with `entity_type = 'inventory_item'`:
`inventory_item.created`, `.updated`, `.retired` (reason), `.restored` (reason). `changes` holds
`item_number`, `type`, `room` (the room's name at that time), `needs_repair` and `note`.

No personal data is added.
