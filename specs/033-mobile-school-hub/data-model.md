# Data model · 033

No stored data and no server data. Everything is a compile-time table or transient UI state.

| Entity | Fields | Source |
|---|---|---|
| `RoleLayout` | `role → kind (Hub \| Simple)`, bar destinations, favourites | table in `contracts/layouts.md`; unknown role → Simple |
| `SchoolSection` | `key`, Fluent label key, ordered `pages` | table in `contracts/layouts.md` |
| `MessagesSegment` | `Announcements \| Chats \| Suggestions`, page, visible when | derived from `SchoolAccess`, school opt-ins |
| Badge count | `inboxUnread + Σ unread(room) where !muted` | existing inbox and rooms reads |
| UI state | expanded section keys, search text, selected segment | saved with `SchoolNavigation` scope; dropped on role, school or session change |

Validation rules: a page appears in at most one section; a section with no allowed page is not shown; favourites that are not allowed are skipped; a Simple layout never shows a School tab; grants never change the bar except the scanner.
