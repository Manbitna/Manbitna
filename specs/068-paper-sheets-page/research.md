# Research

## Week control and page count
- **Decision**: one htmx request to a new preview route returns the dialog's week block: hidden `week`, the three
  buttons, the dates in the school's format, the page count and who is left out. The same block serves the sheets
  page and the teacher page.
- **Rationale**: dates and digits are formatted by the server; no date code in the browser.
- **Rejected**: links that reload the page (closes the dialog); client-side date arithmetic.

## List
- **Decision**: the 046 list component with views `waiting`, `not_returned`, `unprinted`, `entered` and filters
  `teacher`, `kind`. Move `in_view` and the "still missing" label from the API module so web and phones share them.
- **Rationale**: same rules and words as the apps (061 FR-040).

## Groups on the teachers tab
- **Decision**: one query in `db::paper` returns the group labels of current assignments for all listed teachers.
- **Rationale**: `db::paper::Teacher` has no groups; one query keeps the round trips flat.
- **Rejected**: dropping the column (it tells two teachers apart at a glance).

## Search shortcut
- **Decision**: keep the `office/sheets#print` address; a few lines of script open the dialog when the page is reached
  with it. `#sheets` stays on the list.
- **Rationale**: Spotlight, the apps and saved links need no change.

## Print from a teacher's row
- **Decision**: one dialog per paper teacher, from the shared partial; the page count loads when it opens.
- **Rationale**: works with `command="show-modal"`, no script. A school has a handful of paper teachers.
- **Rejected**: one dialog filled by script.

## Attendance choice
- **Finding**: the server always prints attendance; the Android checkbox only disables the print button.
- **Decision**: web shows it as always included. No print option added.

## Hand scanner
- **Decision**: on check-in, keystrokes outside a field are buffered and submitted to the check-in form on Enter.
- **Rationale**: a hand scanner is a keyboard. A hidden focused input would trap screen readers.

## Progress in the header
- **Decision**: a native `<progress>` styled along the header's bottom edge, beside the count sentence.
- **Rationale**: accessible, and needs no inline width (CSP).

## Past weeks
- **Finding**: printing already accepts any date. Teachers offered are those assigned today, so a teacher who has
  left cannot be printed for; their old sheets stay enterable (061). No change.

## Phones
- **Decision**: previous / this week / next replaces this / next in the print sheet. No API change.
