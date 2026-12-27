# Research

## Where choices are stored on web
**Decision**: one cookie per list and layout, `dvf_{list}_{w|c}_{membership}_{role}`, `Path` the list's address, holding the chosen column keys. Removed when the choice equals the recommendation.
**Rationale**: the server renders the table and the PDF, so it must read the choice. No flash, works without JavaScript, sent only to that list.
**Alternatives**: localStorage (server cannot read it, print and no-script break); a database row (spec says this device).

## Wide and compact on one page
**Decision**: the server applies the wide choice to the table columns and the compact choice to the second line; CSS already switches between them. The script posts `layout=compact` with print below 600 px.
**Alternatives**: a width cookie (wrong after a rotation or resize).

## Sorting

- A list paged by its query is read whole when a heading is chosen, up to the print limit of 1,000 rows. Past it only the first 1,000 in the usual order are sorted and the count reads «1000+». Sorting a longer list in full needs `ORDER BY` per column.
**Decision**: sort the built rows in Rust, stably, before paging. `Cell` gets an optional order key for dates, amounts and numbers; other cells compare folded text with numeric runs as numbers (`crates/arabic` folding). Empty and "–" come last both ways. Day lists sort within each day. No `sort` parameter means the list's own order.
**Alternatives**: `ORDER BY` per column per list (dozens of queries, and Postgres collation differs by column); sorting in the browser (only the loaded page, breaks print and no-script).

## Print title
**Decision**: an optional `title` in the print form and API body, trimmed, cut at 120 characters, applied in `directory_print`. Web: the script opens a `<dialog>` whose input belongs to the print form; without script Print submits as today. Apps: one prompt in the shared list, reused by the screens with their own print button. Not saved, not audited, not in the file name.

## Phones
**Decision**: `MbDataRow` gains keyed details; the second line joins the chosen ones. Rows that only pass `second` keep working and offer no picker.
