# Quickstart: validate 039

Fictional data only: the demo school «مدرسة النور النموذجية», teacher أمينة بوزيد, director نبيلة حداد,
guardian persona of ياسين. Routes in [contracts/web-routes.md](contracts/web-routes.md), API in
[contracts/openapi.yaml](contracts/openapi.yaml), MCP tools in [contracts/mcp-tools.md](contracts/mcp-tools.md).

## Prerequisites

- The foundation phase is merged (005 FR-029/FR-036 audience, 037 FR-020/FR-022 categories, 027 FR-028
  to FR-033 attention list). Without it, scenarios 3 and 4 cannot run.
- Local database migrated and the demo seed loaded at the new seed version.

## Automated checks

```bash
cargo test -p domain extra_sessions
```

```bash
cargo test -p db extra_sessions
```

```bash
cargo test -p access-tests --test access -- extra_sessions::
```

```bash
cargo test -p access-tests --test access -- demo_template::
```

```bash
cargo test -p app --test demo_mailbox
```

```bash
cargo run -p tokens -- parity
```

Expected: all pass. The access suite covers FR-037 and FR-044; the demo-mailbox test covers the family
notice, update, cancel follow-up and the two staff pushes (FR-043).

## Manual scenarios (demo server)

1. **Teacher adds (US1).** As أمينة, «جدولي» → «إضافة حصة إضافية»: «الأولى أ», tomorrow 13:30–14:30, room
   «غرفة 5» (taken in the seed). Expect the room error on the field with free rooms and no name of the
   holder, the pupil warning with two own pupils only. Pick «بلا غرفة», save. Expect the banner, the gold
   mark with plus icon and «حصة إضافية» in her week, and a due register.
2. **Refusals (US1).** Try a past date, a published holiday, a group she does not teach (edit the URL).
   Expect field errors, and a 403 with no data for the group.
3. **Direction (US2) [foundation].** As نبيلة, office home: a «يحتاج انتباهك» card for new extra sessions.
   Open the list, the row opens a modal (desktop) or a bottom sheet (narrow): reason line or «لم يذكر
   المعلّم سببًا», check with names, history with channel. «اطّلعت»; sign in as the administrator: still
   unseen there.
4. **Families (US3) [foundation].** Demo mailbox: the guardian notice and push for the group; no reason in
   either. Cancel the session as أمينة: follow-up notice and push to the same guardians; week shows the
   cancelled style.
5. **Edit window (US4).** Edit room then time; history grows, direction card returns. After the start time,
   edit and cancel are refused.
6. **Office add and types (US5).** As نبيلة, add for a teacher outside availability: warning, save allowed;
   that teacher gets a push. Rename «مراجعة إضافية», hide «نشاط أو تقييم»: the form offers the renamed
   label only; old sessions keep theirs.
7. **Phones.** Repeat 1, 3 and 6 on the Android and iPhone demo builds: same screens, mark and copy.
8. **MCP.** List, check, add, cancel (destructive hint shown by the client) and mark seen against the demo
   copy; messages land in the demo mailbox.

## Not verifiable locally

- Arabic copy review by a school user (rollout gate).
- Push delivery on physical Android and iPhone devices (staging, 037 FR-014).
- CPU per request on real Workers: measure add, check and cancel on staging against 10 ms.
- Law 18-07 retention and transfer decision before real data (FR-035a).
