# Prerequisites of 002 (T001)

Checked on 2026-11-30 against the repository at the start of 002 Phase 1, from plan.md "002 needs →
From 001" and "From 009". **Met** means the code or schema is there and 002 can build on it; **open**
means it is not, with what 002 does meanwhile.

| # | Prerequisite | Status | Where it is |
|---|---|---|---|
| 1 | `schools.phone_region` (001 T018) | Met | `migrations/0002_schools_campuses.sql`: `char(2) NOT NULL DEFAULT 'DZ' CHECK (phone_region ~ '^[A-Z]{2}$')`, updatable by `manbitna_app`; returned in `db::context::SchoolContext.phone_region`. 002 adds no column to `schools`. |
| 2 | `persons.name_search` and its `pg_trgm` index (001 T019) | Met | `migrations/0003_people_memberships.sql`: a stored `text NOT NULL` column (not a generated one) with `persons_name_search_trgm` (GIN, `gin_trgm_ops`); `pg_trgm` is created by 0001. Written only by `db::persons`, which computes it with `arabic::normalise`. |
| 3 | `crates/db/src/persons.rs` helpers and `audit_many` (001 T027) | Met | `db::persons::insert_person(tx, school_id, &NewPerson)` and `update_person_names(tx, person_id, name_ar, name_latin)`; `db::audit::audit_many(tx, actor, request_id, &[AuditEvent])`. The signatures differ from plan.md's sketch `insert_person(name_ar, name_latin, email)`: the school and the transaction are explicit parameters. There is no `set_person_email` yet (001 T044). |
| 4 | `RelationshipProvider` with the plan's method names (001 T060) | Met (trait) / open (use) | `crates/domain/src/policy.rs` declares all seven methods (`guardian_can_view_child`, `guardian_can_see_charges`, `guardian_receives_attendance`, `student_owns_record`, `teacher_reaches_group`, `teacher_reaches_student`, `is_cover_coordinator`), each denying by default, with `DenyAll`. Nothing in `crates/app` uses a provider yet: the family homes of 001 T060 are not built, so 002 defines the application's provider as the type alias `app::Relationships` (the family side, T018) and 001 T060 should use it instead of `DenyAll`. |
| 5 | `app.begin_job` and `app.active_school_ids` (001 T023) | Met | `migrations/0007_entry_functions.sql`, rewritten by `0008` to write the unforgeable request context; both are in `APP_CALLABLE_FUNCTIONS`. |
| 6 | The dispatch table in `crates/worker/src/schedule.rs` (001 T030) | Met | `JOBS: [Job; 4]` (a fixed-size array: 002 T083 registered the daily `import_purge`, which grew it from 3). One `*/10 * * * *` cron; daily jobs run in the 02:00 UTC tick. |
| 7 | The 009 `ui::file_picker` (open item that does not block 002) | Met (web) / open (Android) | The macro `file_picker` exists in `crates/app/templates/components/inputs.html` (shown on `/design`). Its signature is richer than the plan's `ui::file_picker(name, label, accept, help?)`: `file_picker(name, label, accept, choose_label, empty_label, help, max_bytes, type_error, size_error, error, required, disabled, chosen_name, chosen_size, digits)`. The import page uses it (002 T082), not the plain `<label>` the plan allowed. `MbFilePicker` (Android) is not checked here: no Android SDK. |

## Also relied on, and met

- The unforgeable request context: `app.current_school_id()`, `app.current_person_id()`,
  `app.current_permissions()`, `app.current_actor_role()`, `app.current_actor_kind()` (0008). The 002
  functions read nothing else.
- `permission_grants` with `contact_visibility`, which the director holds by default and the
  administrator does not (`domain::roles::default_permissions`).
- `btree_gist`, `citext` and `pg_trgm`, created by 0001, so 002's migration creates no extension.
- `app.enable_tenant_rls(table)`, `app.uuid_v7()` and the append-only pattern of `audit_events`.
- `db::context::Request` and `db::context::Actor` (membership, person, role, permissions, school
  settings), which `db::numbers::change_number` takes.

## Open items that belong to 001 and do not block Phase 1-2

- 001 T044 (people administration): a guardian person's email must be omitted from `GET /admin/people`
  unless the viewer holds `contact_visibility`. Not built; 002 relies on it for FR-012 and checks it
  when T044 lands.
- 001 T045 and T060 (role homes, family homes): fill `enrolment_queue` and the `children` section.
  002 supplies `guardian_children` (T018); the homes are not built.
- 001 T009 (the Worker and Hyperdrive spike, `spikes/worker-hyperdrive/`): the directory does not exist,
  so T008 cannot extend it yet.

## T084: no infrastructure change

002's import adds no cron trigger and no queue, and nothing in `infra/` or `tools/deploy/` changed:

- `infra/modules/cloudflare/variables.tf` still allows exactly one cron schedule (`tick = "*/10 * * * *"`,
  validated by `length(var.cron_schedules) == 1`), and `tools/deploy/render-wrangler.sh` still renders
  `triggers: { crons: $d.cron_schedules }` from it. 001's email queue is the only queue.
- The daily purge is the row `import_purge` of the dispatch table `crates/worker/src/schedule.rs`
  (`Cadence::Daily`, the 02:00 UTC tick). It lists schools with `app.active_school_ids()`, enters each through
  `app.begin_job` and calls `app.purge_stale_imports()`; `tests/access/tests/students_import_purge.rs` checks
  the row and that no cron of its own exists.
- Applying an import is driven by the client in 50-row chunks over ordinary requests: no Queue consumer, no R2
  object (the file is never uploaded).
