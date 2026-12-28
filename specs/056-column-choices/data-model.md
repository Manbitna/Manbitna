# Data model

Nothing is stored on the server.

| Entity | Fields | Rules |
|---|---|---|
| Field | key, label, kind: fixed, recommended or additional | Per list, role and layout; only fields the request may show |
| Saved choice | list, layout, membership, role, chosen keys | On the device. Unknown keys ignored; a new key follows its recommendation; none left means the recommendation |
| Order | one column key and direction, or none | In the address. Cleared when the column is hidden or unavailable |
| Print title | text, at most 120 characters | One document. Blank means the list's title |
