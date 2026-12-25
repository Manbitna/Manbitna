# Implementation Plan: Email and Push for Every Notification

**Branch**: `050-email-notifications` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Summary

Three changes to the existing delivery pipeline, no new one:

1. **Channel**: every dispatch path (notice, feature, staff alert) can create an email row beside its push rows, each gated by its own preference. The fallback rule goes.
2. **Wording**: at claim time, read the facts of the source record and build one line (push body, email subject) plus detail rows. Nothing new is stored.
3. **Preferences**: one email switch per category on web, Android, iPhone and the assistant connector.

## Decided: titles (founder, 2026-12-25)

Optional title (1 to 120 characters) on notices, suggestions and private threads, on every client that writes them. Optional so that old app versions and existing rows keep working. Titles are free text shown on lock screens and in email, so each field carries a hint (FR-022). Body excerpts stay excluded (FR-011).

## Technical Context

**Language**: Rust (Workers), Kotlin, Swift · **Storage**: Postgres (Neon), hand-written SQL, RLS · **Queue**: existing events queue · **Email**: Resend behind the existing mail port · **Testing**: `cargo test`, `access-tests`, Android and iPhone tests · **Limits**: 10 ms CPU, 50 subrequests; `DISPATCH_BATCH` stays 3 · **New dependencies**: none.

## Constitution Check

| Gate | Result |
|---|---|
| I Arabic first | Pass: all lines and labels in the Fluent catalog; native review before release (FR-013) |
| II Tenant isolation | Pass: new table has RLS; facts are read inside the school job context |
| III Verified relationships | Pass: facts come from the same eligibility query as the send, re-checked at claim |
| VII Notification events | Pass: inventory in spec |
| VIII Simplicity | Pass: no new service or layer |
| Data protection | **Open for real data**: child first names and details reach the email provider; same pending hosting and transfer decision |
| Cost | Paid email plan: recorded here (R5), to confirm with the provider's current price before release |

Re-check after design: unchanged.

## Structure

```text
migrations/            next number: email preferences, channel columns, titles
crates/domain/src/     notifications.rs + new message.rs (facts to line and detail rows)
crates/db/src/         notifications.rs; inbox/{dispatch,staff_dispatch}.rs, dispatch_scope.sql, feature_scope.sql; new inbox/facts.rs
crates/app/src/        inbox/delivery.rs, mail.rs, api/inbox.rs, web/inbox/preferences.rs, mcp/
crates/app/templates/  email/inbox.html, inbox/preferences.html
locales/{ar,fr,en}.ftl
notice, suggestion and thread composers, lists and item pages (web, Android, iPhone, MCP)
android/.../inbox/     NotificationPreferencesScreen.kt
ios/.../Pages/Inbox/   InboxSettingsViews.swift
tools/seed/src/demo/   demo preferences
tests/access/          new module
```

## Slices, in order

0. **Titles**: columns, composers, lists and item pages.
1. **Wording (US1)**: facts + message builder, push only. Ships alone.
   Includes every fact in the data model table; a row is done only when it matches [contracts/content.md](contracts/content.md).
2. **Email channel (US2)**: preferences, expansion, claim, demo mailbox, clients.
3. **Email details (US3)**: template with detail table and preference link.
4. **Release gates**: paid plan and configurable daily limit, Arabic review, data decision.

## Risks

- A missed eligibility path would put a name in front of the wrong person: access tests per inventory row.
- Email volume multiplies with adoption: skipped sends are recorded (FR-016) and shown in the operator console.
- Three dispatch paths diverge: the message builder is the single place for wording.
