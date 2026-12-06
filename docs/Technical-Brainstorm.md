# Manbitna: technical direction

**Status**: founder decisions of 2026-11-30 are recorded in the constitution (v1.2.0,
"Technology Constraints"). This document explains them and is the input to `/speckit-plan`.
Each plan's `research.md` records the final detailed choices.

---

## 1. Decisions so far

| Question | Decision |
|---|---|
| Stack | Lightning fast, smallest CPU and memory footprint, Rust or Go → **Rust on Cloudflare Workers** (section 3) |
| Web or mobile | **Both from the start**: **native Android** (Kotlin, Jetpack Compose); iOS deferred (superseded 2026-12-05: native iPhone app, Swift and SwiftUI, feature 017) |
| Web stack | **Speed above all** → HTML rendered by the Rust Worker (Askama + htmx), no front-end framework |
| Hosting | **Free for the pilot** (Cloudflare, Neon) |
| Sign-in | **Email one-time codes first**; WhatsApp only if free; SMS later |
| Receipts | Low priority: HTML printed from the browser |
| Team | The founder + Claude |
| Infrastructure | **All as code**: OpenTofu in `infra/` (Cloudflare, Neon, GitHub), encrypted state in R2, applied from CI; staging and production (constitution v1.5.0, 001 research R15) |

## 2. Architecture

```text
   Android app (Kotlin, Compose)          Office browser · iPhone (installable web app)
              │ JSON API (OpenAPI)                    │ HTML pages + htmx (≤ 30 KB JS)
              └──────────────────────┬────────────────┘
                     Cloudflare Worker: Rust compiled to WebAssembly
             ┌──── thin Workers adapter (HTTP, JSON API, Askama pages, queues) ─┐
             │ domain crates: policy · records · timetable · attendance ·       │
             │ inbox · tuition · pay · onboarding · arabic · money · audit      │
             │ (plain Rust, no Workers dependency, tested with cargo test)      │
             └──────────────────────────────────────────────────────────────────┘
                 │ Hyperdrive (pooling)     │ Queues + Cron       │ R2 (files)
            Neon PostgreSQL (EU)       push / email fan-out     logos, imports, exports
```

- **No server to run, no cold start.** Workers start in milliseconds and are billed per request.
  The free plan allows 100k requests a day.
- **Same crates, other runtime.** If Workers stops fitting, the domain and SQL crates can be
  served by a native Rust server (e.g. axum) on any host. Only the adapter changes.

## 3. Why Rust on Workers, and what was rejected

| Option | Verdict |
|---|---|
| **Rust on Cloudflare Workers + Neon via Hyperdrive** | ✅ Chosen. Free, no servers, no cold starts. Tiny footprint. The compiler catches mistakes in money and permission code. Cloudflare's Hyperdrive docs list `rust-postgres` as a supported driver. |
| Go on Render free | ❌ Render's free web services spin down after 15 minutes idle and take about a minute to wake: a teacher opening the 08:00 register would wait. Render's free Postgres is deleted after 30 days. |
| Go on Google Cloud Run | Viable: fast cold starts, 2M requests/month free. Rejected for now because it needs a Google Cloud billing account, and it is a fourth vendor. This is the fallback if Workers limits bite. |
| Go on Cloudflare Workers | ❌ Go doesn't run well as a Worker (needs TinyGo, and Postgres drivers don't work). |
| TypeScript or Rails | ❌ Founder wants Rust/Go-level footprint. |
| Single-page app (Svelte, React, Solid) | ❌ for speed: 3 round trips and a JS bundle before the first screen, versus 1 round trip for a server-rendered page. |
| Rust front end (Leptos, Dioxus) | ❌ Larger WebAssembly downloads on low-end phones. Less mature ecosystem for push, RTL components and Arabic i18n. |
| Capacitor / Flutter / React Native for mobile | ❌ Founder chose a native Android app. |

**Main risk**: `workers-rs` + `rust-postgres` over Hyperdrive is less common than JavaScript on
Workers. A compile-level spike passed on 2026-11-30: 469 KB gzip against the 3 MB limit, and the
business-logic crates stay free of Workers code (see `specs/001-school-workspace-access/research.md`,
R1). **The first implementation task (T001) is the runtime spike**, which proves:
- a Rust Worker can run a transaction against Neon through Hyperdrive,
- with `SET LOCAL app.school_id` and row-level security,
- and that a typical request stays under 5 ms of CPU.

If the spike fails, the fallback is the same crates as a native axum server on Cloud Run.

## 4. Living inside the free tiers

| Resource | Free limit (checked 2026-11-30) | How we stay inside |
|---|---|---|
| Workers requests | 100,000 / day | A pilot school is a few thousand requests a day |
| Workers CPU | 10 ms per request (time spent waiting on the database doesn't count) | No password hashing (email codes). Cache the push-service token. Heavy work in queues or in the browser. |
| Subrequests | 50 per request | Push and email fan-out in queue chunks of ≤ 40 |
| Hyperdrive | 100,000 queries / day | ≤ 5 round trips per request. Batch `BEGIN` + school setting into one round trip if the spike shows it counts. |
| Queues | 10,000 operations / day (≈ 3,300 messages) | Each message carries a batch of recipients |
| Neon | 100 CU-hours/month, 1 GB storage per project, scales to zero after 5 minutes idle | Short idle connection timeouts; one project for prod, branches for dev |
| Email (Resend free) | 100 / day, 3,000 / month | Invitations sent in daily batches. Brevo (300/day, branded footer) is the backup. Cloudflare's own email sending needs the paid plan. |

**First paid upgrade, when measured usage gets close**: Cloudflare Workers Paid at $5/month.
It removes the CPU, subrequest, Hyperdrive and queue limits, and adds Cloudflare email sending.

**One-off costs**: Google Play developer registration ($25 once) for the Android app.
The Apple developer program ($99/year) is deferred, so iPhone users use the installable web
app, which supports web push on iOS 16.4+.

## 5. Design rules (unchanged from the first brainstorm)

- **Tenancy**: `school_id` on every table, row-level security, composite foreign keys, and
  isolation tests with two fixture schools.
- **Authorisation**: one policy crate (`can(actor, action, resource)`) over relationship
  tables, re-checked on every read. An access-matrix test is generated from roles ×
  resources × relationship cases.
- **History**: effective dating (`daterange` + exclusion constraints), corrections as linked
  rows, append-only `audit_events` written in the same transaction.
- **Timetable**: recurring slots expanded into dated sessions on publish. Double-booking is
  blocked by Postgres exclusion constraints.
- **Money**: integer minor units, a small double-entry journal, gapless per-school receipt
  counters (`SELECT … FOR UPDATE`), and closed periods enforced by a trigger. Pay tables are
  separate from tuition.
- **Arabic**:
  - **Search**: a normalisation crate on the server plus Postgres `pg_trgm`. The Android app
    searches through the API, so there is a single implementation.
  - **Translations**: one Fluent catalog with Arabic's six plural forms and gender, used by
    the Rust pages and exported to Android string resources.
  - **Digits**: an explicit digit setting per school (`ar-DZ` defaults to Western digits).
  - **Hijri dates**: display only.
  - **Layout**: CSS logical properties and `<bdi>` for names and numbers. Noto Arabic and Kufi
    (OFL) are bundled.
- **Push**:
  - Native Android app via FCM. The FCM access token is cached for an hour, because signing a new one
    each time is CPU-heavy.
  - Web push for the installable web app.
  - The payload is just a notice ID and a generic text. The inbox is the source of truth.
- **Offline**: only attendance. On Android, marks are stored on the phone and synced in the
  background with idempotency keys. On the web (iPhone), a small service worker queues them.
- **Receipts**: an HTML page with a print stylesheet. No PDF service.

## 6. Sign-in

- Everyone signs in with a **6-digit code sent by email**: valid 10 minutes, 5 attempts.
  The code is stored hashed (SHA-256 is cheap enough for the 10 ms CPU limit).
- Sessions: 30 days on a phone for families and teachers. 12 hours idle for anyone with
  tuition or salary access.
- **WhatsApp, if free**: Meta now charges per message, including service replies since
  October 2026, so sending codes costs money. A possibly free route is **reverse
  verification**:
  - the guardian taps a link that opens WhatsApp with a code prefilled, and sends it to the
    school's number;
  - we only receive it, and WhatsApp has already verified that phone number.

  Check Meta's terms and the business-verification steps before building it.
- **SMS**: later, when a paying school justifies the cost.

## 7. Hosting and the law

The free tiers put data in Neon's EU region and on Cloudflare's network, i.e. outside Algeria.
Algeria's Law 18-07 (amended by Law 25-11, July 2025) requires prior authorisation from the
ANPDP, Algeria's data-protection authority, for most transfers abroad. So:
- **Fictional data only** until an Algerian lawyer confirms the route: ANPDP authorisation,
  or Algerian hosting.
- **Portability**: the adapter design keeps the database portable (standard Postgres), so
  moving to an Algerian host later is a data migration, not a rewrite.

## 8. Testing

- **Fixture schools**: two in every run.
  - **مدرسة السدر**: Algeria, DA, Fri–Sat weekend, Western digits.
  - **A fictional second school**: EUR, Sat–Sun weekend, Arabic-Indic digits.
- **Native Rust tests** (`cargo test`): domain crates, plus SQL against a local Postgres.
- **Worker tests**: `wrangler dev` with a local Hyperdrive connection string.
- **Mandatory suites**: access matrix, tenant isolation, ledger invariants, Arabic search
  cases.
- **CPU-budget check**: each common request is measured against the 5 ms target.
- **End-to-end**: Playwright tests of the "operating day" storyline, plus RTL screenshots of
  every role's home screen.

## 9. Delivery slices

1. **Spike + 001 + 002 + 003 + 004**: sign-in, enrolment, timetable, registers on phones.
2. **005**: inbox, push, acknowledgements.
3. **006 + 007**: tuition, receipts, pay, month-end.
4. **008**: onboarding, demo workspace, export. This is the path to school two.

## Sources checked on 2026-11-30

- [Render free tier](https://render.com/docs/free)
- [Neon free plan](https://neon.com/faqs/free-plan-limits-and-quotas)
- [Workers limits](https://developers.cloudflare.com/workers/platform/limits)
- [Hyperdrive pricing](https://developers.cloudflare.com/hyperdrive/platform/pricing)
- [Queues on the free plan](https://developers.cloudflare.com/changelog/post/2026-02-04-queues-free-plan/)
- [Cloudflare Email Service](https://developers.cloudflare.com/email-service/)
- [WhatsApp pricing](https://developers.facebook.com/documentation/business-messaging/whatsapp/pricing)
- [Cloud Run pricing](https://cloud.google.com/run/pricing)
- Resend free tier, from [a free-tier comparison](https://freetier.co/articles/free-email-sending-tiers-2026)
