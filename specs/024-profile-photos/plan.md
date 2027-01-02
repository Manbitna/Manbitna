# Implementation Plan: School profile photos

**Branch**: `codex/024-profile-photos` | **Date**: 2026-12-13 | **Spec**: [spec.md](spec.md)

## Summary

Store one optional portrait per school person, with a history of replacements and removals. Integrate with existing profiles, enrolment and staff forms, school invitations and feature 020 cards. Use private R2 with an authenticated media route.

## Technical Context

Rust/Askama and htmx, PostgreSQL, Cloudflare Workers and R2, Android Compose and SwiftUI. Reuse the existing object storage interface, tenant identity, existing profile access, translation catalog and photo pickers. PostgreSQL holds revisions and authorisation data. R2 holds bounded JPEG bytes. See [research](research.md).

## Constitution Check

| Gate | Design |
|---|---|
| Arabic RTL | Localised copy, logical CSS, both native clients and Arabic school-user review. |
| Tenant and relationship access | Forced RLS plus existing record guards at each image read. Negative tests cover another school, unrelated guardian, payer-only sibling and expired cover. |
| Preserved history | Append-only revisions, actor membership, server timestamp and reason. |
| Money and configuration | No money changes. Access uses the active school context and fixtures exercise two schools. |
| Phone-first and parity | Both native clients, bounded images, display fallback, existing offline QR behaviour. |
| Infrastructure and footprint | OpenTofu and deploy rendering, one bucket per environment, bounded parsing, one object read per image. Validate the pilot limits on staging. |
| Privacy and demo | Private binding, no-store delivery, no email attachments, metadata stripping, fictional demo photos, and the documented pilot data gate. |

## Project Structure

- `migrations/`, `crates/db/src/` and `crates/app/src/` hold revision storage, policy and the application port.
- `infra/modules/cloudflare/`, `tools/deploy/`, `crates/worker/` and `wrangler.dev.jsonc` provide the binding.
- `crates/app/templates/`, `static/`, `locales/`, `android/` and `ios/` supply the UI.
- `tests/access/tests/`, `tests/e2e/` and mobile tests verify access, RTL and cards.

## Design

1. Define the [data model](data-model.md) and [shared HTTP contract](contracts/openapi.yaml).
2. Connect profile, form and card [surfaces](contracts/surfaces.md).
3. Verify using [quickstart](quickstart.md).
4. Camera capture (FR-011): Android uses `FileProvider` (`cache-path`) with `ActivityResultContracts.TakePicture` after runtime `CAMERA` permission check; iPhone uses `UIImagePickerController` (`.camera`) in `.fullScreenCover` after `AVCaptureDevice` permission check and updated `NSCameraUsageDescription`; Web uses `<input type="file" accept="image/*" capture="environment">` on coarse-pointer/mobile browsers plus a lightweight inline `getUserMedia` capture flow on desktop, feeding the existing 384px JPEG canvas pipeline and existing multipart/JSON routes.

## Complexity Tracking

A dedicated private bucket is required by the feature. Versioned keys and append-only rows prevent one write or retry from overwriting a concurrent photo. Its lifecycle follows the portrait metadata. The existing Worker adapter and local memory store avoid a new SDK.
