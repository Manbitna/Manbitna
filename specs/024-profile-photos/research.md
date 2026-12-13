# Research — School profile photos

## Storage and delivery

**Decision**. Bind a dedicated private R2 bucket to each environment as `PROFILE_PHOTOS`. Authorise each read in the application and serve the bounded bytes with `Cache-Control: private, no-store` and `X-Content-Type-Options: nosniff`.

**Rationale**. A copied URL must lose access when the relationship ends. The Worker can use its binding without enabling a public bucket URL. This keeps the read behind the existing school session and permits replacing R2 through the existing object storage interface.

**Alternatives considered**. Public R2 URLs, signed URLs that remain valid after access is revoked, and PostgreSQL blob storage.

[Cloudflare R2 Workers API](https://developers.cloudflare.com/r2/api/workers/workers-api-reference/) · [Public buckets](https://developers.cloudflare.com/r2/buckets/public-buckets/)

## Upload size and format

**Decision**. Use client-side orientation and resize into a still JPEG within 384 × 384 pixels and 96 KiB. Server-side parsing checks image structure, dimensions and size and strips metadata before storing. The existing form posts and JSON mutations carry an optional image so the enrolment or invitation and its photo reference can commit together.

**Rationale**. Bound transfer, parsing and memory on Workers Free. The clients already have image decoders for photo selection. A deliberately smaller image still fits the physical card.

**Alternatives considered**. Full-resolution uploads and server-side resizing with a new image processing dependency.

[Workers limits](https://developers.cloudflare.com/workers/platform/limits/)

## Permissions, printing and retention

**Decision**. Carry a portrait revision in application URLs; authorise the context and look up only the current revision. Authorise and resolve all references in the print batch before accessing any image. Keep feature 020's card layout, batch size and QR quiet zone. Each supported client keeps the existing card usable through image failure.

**Rationale**. This gives current relationships authority over media and avoids opening a parallel permission model. The printed copy is subject to the same school's existing attendance-card handling.

**Alternatives considered**. Authorising from the object key, using a long-lived media URL and putting images in invitation email.

**Pilot data gate**. Use fictional portraits until the school's existing retention and cross-border transfer arrangements have been confirmed to cover portrait bytes, history, deletion at exit and printed copies. The gate is inherited from the [constitution](../../.specify/memory/constitution.md).
