# UI contract

The JSON API is unchanged ([061 openapi](../../061-paper-teachers/contracts/openapi.yaml)).

## Web routes, under `/s/{slug}/{role}/office/sheets` (all ask `ManagePaper`)

| Route | Change |
|---|---|
| `GET /?tab=sheets\|teachers&view=&q=&teacher=&kind=` | list views and filters; teachers tab |
| `POST /print/preview` (new) | form fields of `/print` plus `step` (-1, 0, 1); returns the week block; creates and records nothing |
| `POST /print` | unchanged |
| `POST /work` | returns to `tab=teachers` |
| `GET, POST /check-in` | new header; same fields |

Test ids kept: `sheet-{number}`, `staff-print-form`, `staff-print-sheets`. New: `print-open`, `print-week`,
`print-pages`, `check-in-progress`, `check-in-type`.
