# Contracts

## Web
- `sort={key}` or `sort=-{key}`; absent means the list's order. A heading link goes ascending, descending, absent.
- Print form: existing fields plus optional `title`, and `layout=compact` from a narrow screen.
- `POST {list}/columns` (M2): `layout`, `field` repeated, or `reset`; sets or removes the cookie and returns to the list's address. No school data changes.

## API (office, teacher and family clients)
Every `…/print` body gains optional `title` (string, at most 120). From M2 it also gains optional `columns` (array of keys); unknown keys are ignored and insurance is printed only when listed and permitted. The owning OpenAPI files are edited in place.

## Component rules
- A data heading always sorts. Selection and action headings never do.
- The picker shows only when at least one field can change.
