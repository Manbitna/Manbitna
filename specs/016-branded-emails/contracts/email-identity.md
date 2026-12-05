# Email identity contract

## Public school lookup

`app.school_email_identity(text)` resolves one exact, case-sensitive school slug with
`status <> closed`. It returns at most one row containing school ID, Arabic name,
optional Latin name, palette ID and optional logo object key.

It is stable, strict, SECURITY DEFINER with a fixed safe search path. EXECUTE is revoked
from PUBLIC and granted only to `manbitna_app`, with the function in the access-test
allowlist. It does not set `app.current_school_id()` or return contacts, memberships,
people, configuration outside branding, or records from other schools.

The app uses it only after the existing host validation. Unknown/closed hosts still
return the existing 404. Host/path mismatch, foreign logo paths and unsupported school-host
routes retain the 014 behavior. The native code-request JSON contract does not change.

## Rendering and transport

| Message | Leading identity | Content retained |
|---|---|---|
| Invitation | Invitation's school snapshot | Greeting, school/role, acceptance link, expiry, ignore note, configured contacts |
| Code on validated school host | That host's public school identity | Copyable code, expiry, ignore note; no contacts or membership disclosure |
| Generic code | Manbitna, ink | Existing generic code content |
| Inbox alert | Current sending school from job context | Existing school subject, generic prompt, authenticated notice link |

All school messages include the existing translated provider endorsement. Every message
has an HTML and meaningful plain-text alternative, using existing translation catalogs.
Dynamic values are escaped; codes, Latin names, URLs and contacts are bidi isolated.

The renderer uses absolute configured-origin PNG URLs and visible text identity. Image
blocking cannot hide the message purpose, school name, code or action. School logo absence
uses the existing catalog-coloured provider mark rather than inventing a school logo.

`Email.to`, idempotency keys, queues, quotas and demo mailbox ports retain their contracts.
The inbox retry fingerprint continues to include the rendered HTML and text.
