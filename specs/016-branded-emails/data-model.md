# Data model: Branded emails

No new table, stored personal field or delivery state.

| Value | Source | Constraints |
|---|---|---|
| Public code identity | One exact nonclosed school matched by validated host | ID, Arabic/Latin names, catalog palette, optional logo key only; no tenant context |
| Invitation identity | Existing queued `InvitationContent.school` snapshot | Preserve JSON compatibility and contacts already carried by invitations |
| Inbox identity | Existing `job_school` CTE in current system-job context | Current sending school only; no private content or contacts added |
| Provider identity | Existing Manbitna name, ink palette and mark | Used only outside school context or as small endorsement |
| Email | Existing `Email` value | Recipient, subject, HTML, plain text, existing idempotency key |

Palette IDs must resolve through the catalog; preserve the existing ink fallback for
legacy unknown values. School logo URLs must use configured origins and the existing
school-owned logo key, never a recipient-supplied URL. No changes to consent, invitation
validity, sign-in validity, dispatch claims or retry transitions.
