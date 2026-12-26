# Research

**R1. Where the email row is made.** In the existing expansion of each path. *Why*: eligibility, grouping, retries and fingerprints are already there. *Rejected*: a separate email consumer, which would duplicate the access rules.

**R2. Email preference storage.** New table `notification_email_preferences`; absent row means off. *Why*: opposite default to push and covers the mandatory categories, which push rows never hold. *Rejected*: a `channel` column on `notification_preferences` (changes its key and every read for no gain).

**R3. Old fallback consent.** Backfill `essential_notices` and `school_notices` rows for enabled `inbox_email_preferences` (FR-007); stop reading the old table; drop it in a later migration.

**R4. Wording.** Build at claim time from source records; store no rendered text. *Why*: access and content are checked at the same instant and corrections show the current value. *Rejected*: storing lines on the intent, which copies personal data.

**R5. Daily limit.** `Quota` reads a Worker variable set by OpenTofu, default 100 (today), raised with the paid plan. The sign-in code reserve stays. Ops console reads the same value.

**R6. Push payload.** Unchanged shape; only `prompt` gets the new line. Clients display it as today.

**R7. Line length.** Titles are cut at 60 characters with an ellipsis in the push line; the email shows them whole.
