# Implementation Plan: Mobile Push Notifications

**Feature**: 037 · **Spec**: [spec.md](spec.md) · **Date**: 2026-12-20 · **Status**: Design

## Summary

Reuse feature 005's inbox, device registrations and push port and 017's iPhone APNs integration. Add a typed event catalogue, membership-scoped optional preferences, privacy-preserving queued delivery, and equivalent Android and iPhone settings and routing. Add producers for the inventory, including 029 and 030, without exposing feature content in push payloads.

## Technical Context

Rust domain/app/db with Workers and PostgreSQL; Cloudflare Queues/Cron for bounded asynchronous dispatch; Kotlin/Compose Android and Swift/SwiftUI iPhone; Fluent translations; OpenAPI mobile API. FCM for Android and APNs for iPhone through the existing adapter. Existing 005 web push continues. Demo sender goes to isolated mailbox. See [research](research.md), [data model](data-model.md), [API contract](contracts/openapi.yaml), and [quickstart](quickstart.md).

## Constitution Check

- Arabic RTL and translations: shared labels and notification prompts, Arabic school review and parity checks.
- Isolation and access: school context exclusively from 001 request context; RLS and current relationship checks before dispatch and destination reads; negative cross-school, expired role and separate payer tests. Background jobs enter a verified tenant context; no cross-tenant fan-out query.
- History: source events and decisions remain immutable; corrections append source events; preferences are current state, not a rewrite of source history.
- Demo: fictional event fixtures and mailbox port, no external sends.
- Mobile parity: both apps in the same change; run tokens parity. Phone OS permission can block all categories.
- Budgets: event creation transactional and bounded, delivery queued with explicit per-job caps and measured staging CPU/subrequests; no request fan-out. Free tier volume measured before rollout.
- Infrastructure/secrets: OpenTofu and CI; no manual provider changes except documented runbook exceptions. Legal transfer and retention gate remains before real data.
- SQL functions revoked from PUBLIC; only app-callable functions granted to manbitna_app and added to allowlist test. New tables use RLS; test under real app role.

## Phase 0: Research

Provider choice and limitations documented in [research.md](research.md); no unresolved technical clarification is required for design. Real-device APNs and production free-tier volumes remain validation gates, not proven outcomes.

## Phase 1: Design

1. Inventory source events and existing producers; extend domain event mapping with immutable source identity, relevance checks and explicit category. Ensure existing 005 events are not emitted twice.
2. Add membership/category preferences and device lifecycle changes; enforce tenant RLS and reject unknown or mandatory category writes. Define absent row as enabled, making new categories default on.
3. Persist an outbox alongside source transactions. Resolve recipients under school context and enqueue small idempotent jobs; recheck current access, preference, source visibility and expiry immediately before sending. Store logical idempotency key and attempt state. Retry unknown provider outcomes within bounds while accepting possible duplicate device notifications; never claim exactly-once provider delivery. Aggregate progress and suggestions in the 15-minute window using per-school keys. Implement poison-message bounds and cleanup.
4. Extend 005 notification adapter with generic payloads and safe opaque links, FCM/APNs errors, token refresh and cleanup. Validate transport HTTP/2 compatibility on Workers before rollout; if existing adapter cannot provide it, document a conforming adapter and free-tier cost decision before building.
5. Add 029 and 030 producers with the spec's audience and privacy conditions. Retain source record as the only authority; never send suggestion content or counts. Create demo fixtures and mailbox implementations for every event.
6. Extend generated OpenAPI clients and build matching settings and permission guidance in Android/iPhone; handle sign-in, role switch, token rotation, sign-out, revoked permission, safe navigation and background/foreground delivery. Integrate with existing 017 routing and 005 registration.
   Android and iPhone first-login onboarding present an optional explanation after a school role is selected, then use the existing permission and registration paths. Account preferences exposes notification settings on both platforms.
7. Validate unit, access, demo, API, mobile parity and RTL tests; device checks on Android and a signed iPhone; two-school access matrix, replay and queue budget; Arabic school review. Re-run Spec Kit analysis against affected features 005, 017, 020, 029, 030 and 031 after tasks are written.

## Firebase staging provision (owner decision: new project)

For Android notification presentation, use the existing brand mark as a white-on-transparent vector small icon, sized for system notification surfaces (FR-015).

Define a separate Firebase-enabled Google Cloud staging project, Cloud Messaging API, Android registration and least-privilege sender identity as OpenTofu, with CI authentication and state protected under the existing infrastructure workflow. Do not put credential key material into OpenTofu state or source. Document the one-time bootstrap and credential issue/rotation as an infrastructure exception. CI creates the dedicated sender and CI keys outside Terraform state, stores them as staging environment secrets, and cleans temporary files. Wire nonsecret Firebase client values and project ID through environment-scoped CI variables and the sender credential through CI secrets; the demo remains mailbox-only. The Android app and Worker must use the same staging project. Enable the events consumer only after the 005 cutover and recovery checks pass. Free Spark use, account ownership, data transfer and per-environment isolation must be checked before applying. Test using fictional staging data.

## Complexity Tracking

FCM and APNs are existing constitution-selected vendor dependencies; the Google/OpenTofu provider is needed to declare the new Firebase project and Android app in code; no additional notification vendor or framework is justified. Preferences, outbox and bounded queue processing are needed to honour per-role controls and avoid lost or duplicated events. Measure their free-tier consumption and document retention before production.

## Post-design Constitution Check

Pass in design, conditional on the explicit legal, real-device, budget, Arabic review and 005/029/030 consistency gates above. No production delivery or claims of successful delivery are implied by this plan.

## Remaining optional delivery

Extend the 005 intents and dispatches with push-only feature sources and membership destinations. Write source identifiers in the source transaction and recover through the existing scheduled sweep. Use one window intent per school and grouped category and deduplicate eligible deliveries by membership, device and pupil where applicable. Resolve opaque dispatch references through the existing authenticated link endpoint and route through both native shells. Preserve existing notice responses and email policy. Validate Android staging after deployment and record APNs setup separately.
