# 022 data model

No new tables, grants, files containing school data, device registrations or session
types. The following are a transient presentation of 001/014 and local UI state.

## SchoolInstall

| Canonical field | Source and constraints |
| --- | --- |
| `SchoolInstall.origin` | Validated 014 HTTPS school host only. One school per origin. Identity, start and scope resolve to its root, without a query or fragment. |
| `SchoolInstall.name` | Current public Arabic school name unchanged, JSON escaped and isolated in HTML. No account or role suffix. |
| `SchoolInstall.palette` | Existing curated palette with the design system default on an unrecognised value. Only catalog colours and asset paths. |
| `SchoolInstall.logo` | Optional current public key from that host's projection. Require school ID prefix, valid parsed PNG key, existing upload limit and a PNG signature with a well-formed 512 × 512 IHDR header. Otherwise omit it and use the palette assets. |

The browser binds a local installation to one origin. A name, palette or logo update
changes the next response without changing that binding. Removal of the installation
has no server-side effect. A school without an eligible public projection has no identity.

## InstallVisit

| Canonical field | Source and constraints |
| --- | --- |
| `InstallVisit.dismissed` | Boolean, false initially. Only a fixed non-personal flag in tab session storage for this origin. If storage is unavailable, keep in memory for the page. |
| `InstallVisit.prompt` | Optional browser event held in memory only. Replace on a new event and clear on use, installation or page disposal. |

A member may open help even after dismissal. A cancellation dismisses the suggestion.
A reported installation or standalone display hides promotion. A missing event leaves
manual guidance available. No persistent installed flag, analytics or school list.
