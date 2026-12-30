# MCP Contract: Manbitna Director MCP Server

## 1. Streamable HTTP Endpoint

- **URL**: `POST /mcp` (also available on school subdomains `https://{slug}.manbitna.com/mcp`, where the token's school MUST match `{slug}`).
- **Methods**:
  - `POST /mcp`: JSON-RPC 2.0 request/notification (`Content-Type: application/json`, returns `application/json`, `Cache-Control: no-store`). Notifications (no `id`) return `202 Accepted` with empty body.
  - `GET /mcp`, `DELETE /mcp`: `405 Method Not Allowed` (stateless Streamable HTTP server).
- **Authentication**: `Authorization: Bearer <32-byte-base64url-PAT>`. Missing/invalid/revoked/expired/non-MCP/non-director token returns `401 Unauthorized` (RFC 9457 `application/problem+json`). Subdomain mismatch returns `403 Forbidden`.
- **Protocol**: MCP `2025-03-26` JSON-RPC 2.0:
  - `initialize` → server info (`name: "manbitna"`, `version`), capabilities (`tools: {}`, `resources: {}`), `protocolVersion: "2025-03-26"`.
  - `notifications/initialized` → `202 Accepted`.
  - `ping` → `{}`.
  - `tools/list` → full director tool catalog with JSON Schema `inputSchema` and MCP `annotations` (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint: false`).
  - `tools/call` → executes tool in-process against `/api/v1/m/{membershipId}/...`, returning `{ content: [{ type: "text", text: <JSON> }], structuredContent: <JSON>, isError: <bool> }`.
  - `resources/list` → read-only director context resources.
  - `resources/read` → fetches resource in-process.

## 2. Personal Access Token Management

### JSON API (requires interactive non-MCP Bearer session)
- `GET /api/v1/auth/mcp-tokens` → list active MCP tokens of the signed-in account.
- `POST /api/v1/auth/mcp-tokens` → `{ membership_id, label, expires_in_days }` (1..=365, default 90) → `201 Created` `{ id, token, membership_id, label, expires_at }` (plain `token` returned **once**).
- `POST /api/v1/auth/mcp-tokens/{tokenId}/revoke` → `{ reason? }` → `200 OK` `{ revoked: true }`.

### Web Account Page (`/account`)
- New "رموز الوصول (MCP)" / "MCP Access Tokens" section on `GET /account` (shown when the account has at least one active `director` membership):
  - `POST /account/mcp-tokens` — create token for a chosen director membership with label & expiry; renders the created token once with copy guidance.
  - `POST /account/mcp-tokens/{tokenId}/revoke` — revoke token immediately.

## 3. Director MCP Resources

| URI | Description | Underlying API Route |
|---|---|---|
| `manbitna://context` | Active school settings, director role, and granted permissions | `GET /api/v1/m/{m}/context` |
| `manbitna://home` | Live director home summary KPIs and attention items | `GET /api/v1/m/{m}/home/summary` |
| `manbitna://today` | Today's sessions, absences, cover, and attendance snapshot | `GET /api/v1/m/{m}/today` |
| `manbitna://settings` | School identity, branding, timezone, currency, and preferences | `GET /api/v1/m/{m}/admin/settings` |

## 4. Director MCP Tool Catalog (Full Web-App Parity)

Every tool carries `annotations`:
- Read tools: `readOnlyHint: true, destructiveHint: false`
- Additive/update tools: `readOnlyHint: false, destructiveHint: false`
- High-impact/irreversible tools (send notice, reverse/refund payment, adjust charge, revoke/end membership/grant, archive/retire, publish timetable/changes, apply import, approve support grant): `readOnlyHint: false, destructiveHint: true`

### Domain 1: Context, Home & Search (FR-006)
- `school_get_context` (`GET /context`)
- `school_get_home_summary` (`GET /home/summary`)
- `school_search` (`GET /search`)

### Domain 2: Students, Guardians, Links, Duplicates, Imports & QR Check-in (FR-007)
- `students_list` (`GET /students`)
- `students_get` (`GET /students/{studentId}`)
- `students_create` (`POST /students`)
- `students_update` (`PATCH /students/{studentId}`)
- `students_change_status` (`POST /students/{studentId}/status`) [destructive]
- `students_get_history` (`GET /students/{studentId}/history`)
- `students_set_insurance` (`POST /students/insurance`) (049)
- `guardians_list` (`GET /guardians`)
- `guardians_get` (`GET /guardians/{guardianId}`)
- `guardians_update` (`PATCH /guardians/{guardianId}`)
- `guardians_set_number` (`POST /guardians/{guardianId}/number`)
- `guardians_verify` (`POST /guardians/{guardianId}/verify`)
- `student_guardians_list` (`GET /students/{studentId}/guardians`)
- `student_guardians_add` (`POST /students/{studentId}/guardians`)
- `student_guardians_change` (`POST /students/{studentId}/guardians/{guardianId}/change`)
- `student_guardians_end` (`POST /students/{studentId}/guardians/{guardianId}/end`) [destructive]
- `student_guardians_reorder` (`POST /students/{studentId}/guardians/reorder`)
- `guardian_candidates_search` (`GET /guardian-candidates`)
- `student_duplicates_list` (`GET /student-duplicates`)
- `student_duplicates_resolve` (`POST /student-duplicates/resolve`) [destructive]
- `student_imports_list` (`GET /student-imports`)
- `student_imports_create` (`POST /student-imports`)
- `student_imports_get` (`GET /student-imports/{importId}`)
- `student_imports_upload_chunk` (`PUT /student-imports/{importId}/chunks/{chunkIndex}`)
- `student_imports_analyse` (`POST /student-imports/{importId}/analyse`)
- `student_imports_rows` (`GET /student-imports/{importId}/rows`)
- `student_imports_decisions` (`POST /student-imports/{importId}/decisions`)
- `student_imports_confirm` (`POST /student-imports/{importId}/confirm`)
- `student_imports_apply` (`POST /student-imports/{importId}/apply`) [destructive]
- `student_imports_cancel` (`POST /student-imports/{importId}/cancel`) [destructive]
- `attendance_check_in` (`POST /check-ins`)

### Domain 3: Staff, Groups, Rooms & Academic Calendar (FR-008)
- `staff_list` (`GET /staff`)
- `staff_get` (`GET /staff/{staffId}`)
- `staff_create` (`POST /staff`)
- `staff_update` (`PATCH /staff/{staffId}`)
- `staff_end` (`POST /staff/{staffId}/end`) [destructive]
- `staff_set_availability` (`PUT /staff/{staffId}/availability`)
- `staff_set_contact` (`PUT /staff/{staffId}/contact`)
- `staff_set_insurance` (`POST /staff/insurance`) (049)
- `groups_list` (`GET /groups`)
- `groups_get` (`GET /groups/{groupId}`)
- `groups_create` (`POST /groups`)
- `groups_update` (`PATCH /groups/{groupId}`)
- `groups_archive` (`POST /groups/{groupId}/archive`) [destructive]
- `group_teachers_list` (`GET /groups/{groupId}/teachers`)
- `group_teachers_assign` (`POST /groups/{groupId}/teachers`)
- `teaching_assignment_end` (`POST /teaching-assignments/{assignmentId}/end`) [destructive]
- `group_enrolments_list` (`GET /groups/{groupId}/enrolments`)
- `group_enrolments_add` (`POST /groups/{groupId}/enrolments`)
- `group_enrolments_transfer` (`POST /group-enrolments/transfer`)
- `group_enrolments_end` (`POST /group-enrolments/{enrolmentId}/end`) [destructive]
- `group_roster_get` (`GET /groups/{groupId}/roster`)
- `student_enrolments_list` (`GET /students/{studentId}/enrolments`)
- `academic_years_list` (`GET /academic-years`)
- `academic_years_create` (`POST /academic-years`)
- `academic_years_update` (`PATCH /academic-years/{yearId}`)
- `terms_create` (`POST /academic-years/{yearId}/terms`)
- `terms_update` (`PATCH /terms/{termId}`)
- `programmes_list` (`GET /programmes`)
- `programmes_create` (`POST /programmes`)
- `programmes_update` (`PATCH /programmes/{programmeId}`)
- `rooms_list` (`GET /rooms`)
- `rooms_create` (`POST /rooms`)
- `rooms_update` (`PATCH /rooms/{roomId}`)
- `rooms_archive` (`POST /rooms/{roomId}/archive`) [destructive]
- `calendar_exceptions_list` (`GET /calendar-exceptions`)
- `calendar_exceptions_create` (`POST /calendar-exceptions`)
- `calendar_exceptions_update` (`PATCH /calendar-exceptions/{exceptionId}`)
- `calendar_exceptions_withdraw` (`POST /calendar-exceptions/{exceptionId}/withdraw`) [destructive]

### Domain 4: Timetables & Daily Schedule (FR-009)
- `timetables_list` (`GET /timetables`)
- `timetables_get` (`GET /timetables/{timetableId}`)
- `timetables_create` (`POST /timetables`)
- `timetables_update` (`PATCH /timetables/{timetableId}`)
- `timetables_discard` (`POST /timetables/{timetableId}/discard`) [destructive]
- `timetables_withdraw` (`POST /timetables/{timetableId}/withdraw`) [destructive]
- `timetable_slots_add` (`POST /timetables/{timetableId}/slots`)
- `timetable_slots_update` (`PATCH /timetable-slots/{slotId}`)
- `timetable_slots_remove` (`POST /timetable-slots/{slotId}/remove`) [destructive]
- `timetables_check` (`GET /timetables/{timetableId}/check`)
- `timetables_projection` (`GET /timetables/{timetableId}/projection`)
- `timetables_publish_preview` (`POST /timetables/{timetableId}/publish-preview`)
- `timetables_publish` (`POST /timetables/{timetableId}/publish`) [destructive]
- `staff_free_list` (`GET /staff/free`)
- `publications_list` (`GET /publications`)
- `publications_get` (`GET /publications/{publicationId}`)
- `schedule_today` (`GET /today`)
- `schedule_week` (`GET /calendar/week`)
- `sessions_list` (`GET /sessions`)
- `sessions_get` (`GET /sessions/{sessionId}`)
- `student_sessions_list` (`GET /students/{studentId}/sessions`)
- `group_sessions_list` (`GET /groups/{groupId}/sessions`)
- `session_changes_list` (`GET /session-changes`)
- `session_changes_create` (`POST /session-changes`)
- `session_changes_discard` (`POST /session-changes/{changeId}/discard`) [destructive]
- `changes_publish_preview` (`POST /changes/publish-preview`)
- `changes_publish` (`POST /changes/publish`) [destructive]

### Domain 5: Absences, Cover & Student Attendance (FR-010)
- `absences_list` (`GET /absences`)
- `absences_get` (`GET /absences/{absenceId}`)
- `absences_report` (`POST /absences`)
- `absences_update` (`PATCH /absences/{absenceId}`)
- `absences_confirm` (`POST /absences/{absenceId}/confirm`)
- `absences_withdraw` (`POST /absences/{absenceId}/withdraw`) [destructive]
- `absences_amend` (`POST /absences/{absenceId}/amend`)
- `cover_desk_get` (`GET /cover/desk`)
- `cover_options_get` (`GET /sessions/{sessionId}/cover-options`)
- `cover_history_get` (`GET /sessions/{sessionId}/cover`)
- `cover_decide` (`PUT /sessions/{sessionId}/cover`)
- `registers_outstanding_list` (`GET /registers/outstanding`)
- `registers_awaiting_release_list` (`GET /registers/awaiting-release`)
- `register_get` (`GET /sessions/{sessionId}/register`)
- `register_sync` (`POST /sessions/{sessionId}/register/sync`)
- `register_correct` (`POST /sessions/{sessionId}/register/corrections`) [destructive]
- `register_history_get` (`GET /sessions/{sessionId}/register/history`)
- `register_release` (`POST /sessions/{sessionId}/register/release`) [destructive]
- `register_remind` (`POST /sessions/{sessionId}/register/remind`)
- `attendance_today_get` (`GET /attendance/today`)
- `attendance_absent_pupils_list` (`GET /attendance/absent-pupils`)
- `pupil_absence_notices_list` (`GET /children/{studentId}/absence-notices`), without the reasons (059 FR-013)
- `pupil_absence_notice_report` (`POST /children/{studentId}/absence-notices`)
- `pupil_absence_notice_change` (`PUT /absence-notices/{noticeId}`)
- `pupil_absence_notice_cancel` (`POST /absence-notices/{noticeId}/cancel`) [destructive]
- `student_attendance_get` (`GET /students/{studentId}/attendance`)
- `student_contact_attempts_list` (`GET /students/{studentId}/contact-attempts`)
- `student_contact_attempt_start` (`POST /students/{studentId}/contact-attempts`)
- `contact_attempt_record_outcome` (`POST /contact-attempts/{attemptId}/outcome`)
- `attendance_settings_get` (`GET /admin/attendance-settings`)
- `attendance_settings_update` (`PUT /admin/attendance-settings`)

### Domain 6: School Inbox & Notices (FR-011)
- `inbox_options_get` (`GET /inbox/options`)
- `inbox_notices_list` (`GET /inbox/notices`)
- `inbox_notice_get` (`GET /inbox/notices/{noticeId}`)
- `inbox_notice_recipients_get` (`GET /inbox/notices/{noticeId}/recipients`)
- `inbox_notice_history_get` (`GET /inbox/notices/{noticeId}/history`)
- `inbox_notice_correct` (`POST /inbox/notices/{noticeId}/corrections`) [destructive]
- `inbox_notice_archive` (`POST /inbox/notices/{noticeId}/archive`) [destructive]
- `inbox_notice_remind` (`POST /inbox/notices/{noticeId}/reminders`) [destructive]
- `inbox_drafts_list` (`GET /inbox/drafts`)
- `inbox_drafts_create` (`POST /inbox/drafts`)
- `inbox_draft_get` (`GET /inbox/drafts/{draftId}`)
- `inbox_draft_update` (`PATCH /inbox/drafts/{draftId}`)
- `inbox_draft_preview` (`POST /inbox/drafts/{draftId}/preview`)
- `inbox_draft_publish` (`POST /inbox/drafts/{draftId}/publish`) [destructive]
- `inbox_threads_list` (`GET /inbox/threads`)
- `inbox_thread_get` (`GET /inbox/threads/{threadId}`)
- `inbox_thread_reply` (`POST /inbox/threads/{threadId}/messages`)
- `inbox_thread_assign` (`PUT /inbox/threads/{threadId}/assignment`)
- `inbox_thread_resolve` (`POST /inbox/threads/{threadId}/resolve`)
- `inbox_thread_review` (`POST /inbox/threads/{threadId}/reviews`)
- `inbox_settings_get` (`GET /inbox/settings`)
- `inbox_settings_update` (`PUT /inbox/settings`)

### Domain 7: Family Tuition & Reconciliation (FR-012, requires `tuition` permission)
- `tuition_summary_get` (`GET /tuition/summary`)
- `tuition_charges_list` (`GET /tuition/charges`)
- `tuition_charge_get` (`GET /tuition/charges/{chargeId}`)
- `tuition_charge_create` (`POST /tuition/charges`)
- `tuition_charge_adjust` (`POST /tuition/charges/{chargeId}/adjustments`) [destructive]
- `tuition_fee_schedules_list` (`GET /tuition/fee-schedules`)
- `tuition_fee_schedule_create` (`POST /tuition/fee-schedules`)
- `tuition_fee_schedule_archive` (`POST /tuition/fee-schedules/{scheduleId}/archive`) [destructive]
- `tuition_generation_preview` (`GET /tuition/generations/preview`)
- `tuition_generation_run` (`POST /tuition/generations`) [destructive]
- `tuition_student_balance_get` (`GET /tuition/students/{studentId}`)
- `tuition_payer_get` (`GET /tuition/payers/{payerId}`)
- `tuition_payment_record` (`POST /tuition/payments`)
- `tuition_payment_allocate` (`POST /tuition/payments/{paymentId}/allocations`)
- `tuition_payment_reverse` (`POST /tuition/payments/{paymentId}/reversal`) [destructive]
- `tuition_refund_record` (`POST /tuition/refunds`) [destructive]
- `tuition_reconciliation_get` (`GET /tuition/reconciliation`)
- `tuition_settings_get` (`GET /tuition/settings`)
- `tuition_settings_update` (`PUT /tuition/settings`)

### Domain 8: School Inventory (FR-013)
- `inventory_options_get` (`GET /inventory/options`)
- `inventory_list` (`GET /inventory`)
- `inventory_get` (`GET /inventory/{itemId}`)
- `inventory_add` (`POST /inventory`)
- `inventory_update` (`PUT /inventory/{itemId}`)
- `inventory_change_many` (`POST /inventory/bulk`) [destructive]
- `inventory_retire` (`POST /inventory/{itemId}/retire`) [destructive]
- `inventory_restore` (`POST /inventory/{itemId}/restore`)

### Domain 9: Administration, Settings, Support Grants & Audit (FR-014)
- `admin_people_list` (`GET /admin/people`)
- `admin_person_create` (`POST /admin/people`)
- `admin_person_set_email` (`PUT /admin/people/{personId}/email`)
- `admin_people_set_insurance` (`POST /admin/people/insurance`) (049)
- `admin_invitation_create` (`POST /admin/invitations`)
- `admin_invitation_resend` (`POST /admin/invitations/{invitationId}/resend`)
- `admin_invitation_revoke` (`POST /admin/invitations/{invitationId}/revoke`) [destructive]
- `admin_membership_end` (`POST /admin/memberships/{targetMembershipId}/end`) [destructive]
- `admin_membership_end_sessions` (`POST /admin/memberships/{targetMembershipId}/end-sessions`) [destructive]
- `admin_grants_list` (`GET /admin/grants`)
- `admin_grant_create` (`POST /admin/grants`) [destructive]
- `admin_grant_revoke` (`POST /admin/grants/{grantId}/revoke`) [destructive]
- `admin_settings_get` (`GET /admin/settings`)
- `admin_settings_update` (`PATCH /admin/settings`)
- `admin_campuses_list` (`GET /admin/campuses`)
- `admin_campus_create` (`POST /admin/campuses`)
- `admin_campus_archive` (`POST /admin/campuses/{campusId}/archive`) [destructive]
- `admin_support_grants_list` (`GET /admin/support-grants`)
- `admin_support_grant_create` (`POST /admin/support-grants`) [destructive]
- `admin_support_grant_revoke` (`POST /admin/support-grants/{supportGrantId}/revoke`) [destructive]
- `admin_audit_list` (`GET /admin/audit`)

## 5. Documented Exclusions (FR-019)
- Browser-rendered printable HTML layouts (`students/print`, `staff/print`, printable QR card sheets) — MCP exposes the underlying structured data (`students_list`, `staff_list`).
- Binary image uploads (school logo upload `PUT /admin/settings/logo`, profile photo multipart upload) — deferred until MCP binary attachment handling is needed.
- Unbuilt features: Teacher pay (Feature 007) and numbered printed receipts (deferred in Feature 006).
