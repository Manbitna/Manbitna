# Research: mobile school office redesign

Checked against the code on 2026-12-16.

## R1 · What the server already provides

**Decision** Add no endpoint. Server changes are the late scoped scan (R2), its `arrival_alert_until` field, and per-session register progress (R7). Suggestions use the 030 API as it is: states, corrections and ordering already match FR-029 and FR-030.

The JSON API already has home summary, today, outstanding registers, register reminder (`…/register/remind`), week calendar, group roster by date, entrance scan, recent scans, scan capabilities, drafts with `audienceDigest` preview and publish, tuition and programmes. The contracts are the OpenAPI files of 004, 005, 006 and 012 that both apps generate from.

**Verify per slice** that each M-screen's fields are present in its payload (in particular current and upcoming rows for M02 and occupied-seat totals for M08). A missing field is added to the owning contract in that slice, not in a new API.

**Alternatives** A mobile-specific aggregate endpoint: rejected, it duplicates reads and their access checks.

## R2 · Late scoped scan

**Decision** One pure function in `crates/domain/src/attendance/check_in.rs` answers, for a scan inside a selected register: refused, accepted with alert, or accepted without alert. Inputs: the existing scan window, `now`, and whether the actor may still mark by hand (office: register not submitted; teacher of record or cover: also inside `correction_window_end`). A scoped check beside `SessionContext::card_scan_open` calls it for in-class writes, `can_scan_cards` and the web class scanner, so web and apps change together. `card_scan_open` itself does not change, because a confirmed entrance choice goes through the same write function.

**Rationale** The hand-marking rule already exists (`teacher_can_write`, `can_submit_late`); reusing it gives one rule. Entrance scanning keeps `scan_open`, so an expired class is never matched automatically.

**Alert leeway** 30 minutes after the window closes: covers packing up and a slow queue, short enough that the parent reads "arrived" about the class that just happened. A constant, not a school setting.

**Alternatives** Same school day only (rejected by the owner); a new school setting (not asked).

**Late context** FR-027 has the screen say before capture whether an arrival alert will still be sent. That depends on the daily cutoff and the leeway, so the server answers it: `arrival_alert_until` on the register read and on the class scan session. Clients compare it with the current time. Past it they show the "no arrival alert" wording; before it they say nothing about alerts, because delivery is never promised.

## R3 · Upcoming sessions

`check_session_openable` refuses a register for a future date (`session_in_future`), and keeps doing so. M04's upcoming state composes the occurrence from the week or today payload with `GET /groups/{groupId}/roster?on=<date>`. If the actor may not read the roster on that date (possible for a future cover), show the lesson details and the opening guidance without names.

## R4 · Phone camera

**Decision** Android: CameraX plus ML Kit barcode scanning from Play services (the unbundled artifact), replacing `play-services-code-scanner`. iPhone: extend the existing `AVCaptureSession` scanner to stay running, switch cameras and stop on background.

**Rationale** FR-010 and M05 need continuous scanning, camera choice, a framed preview and a recent list; Google's scan sheet gives none of these.

**Alternatives** Keep the code scanner (fails FR-010); ZXing (second decoder); bundled ML Kit model (several MB against the 15 MB cap).

**Check** APK size before and after (027 T004).

## R5 · Navigation

Today office roles use a drawer; teacher, guardian and student use a bottom bar. **Decision** office roles get the M01 five-destination bar and the drawer's sections move into المزيد. Teacher keeps its current destinations and gains المسح when scan capability says so (FR-003). Guardian and student are unchanged.

## R6 · Drafts and offline

Register drafts keep the 004 offline store and sync endpoint. Announcement drafts keep the 005 server drafts and `DraftRecovery` / `ScreenDrafts`. No new storage.

## R7 · Register progress

FR-025 needs marked and total counts per live class, and a completed figure that counts submitted registers only. Today the two apps derive "completed" from different reads. **Decision** the today payload carries `marked` and `total` per session, only for actors who may read that register, and both apps count from it.
