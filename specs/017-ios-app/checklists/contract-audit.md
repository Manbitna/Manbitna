# Contract audit for the iPhone client (T012)

**Feature**: 017 native iPhone app · **Research**: R3 · **Date**: 2026-12-06
**Scope**: every HTTP operation the Android app calls (hand-written clients `AttendanceApi.kt`,
`SchedulingApi.kt`, `HttpStudentsApi.kt`, `ManbitnaApi.kt`, `InboxApi.kt`, `DemoApi.kt`, and the
generated models of 001 and 005) against `specs/{001,002,003,004,005,010}-*/contracts/openapi.yaml`
and against the server (`crates/app/src/api/**`, `crates/app/src/demo/api.rs`), which is the truth.
Contracts were corrected first; the server and the Android code were not touched.

**Method**: route inventory (server routes against contract paths, mechanically), then every response
shape and request reader read in the handler, then the strict-decoding rules of Apple's generator
(a required property must always be present and non-null, an enum must list every value, a status
the contract does not list becomes an "undocumented" outcome). Static only: no server was started.
The contract tests of T014 must replay the demo data against the generated clients to confirm.

**Result**: 192 server operations, 193 contract operations. Paths and verbs now agree one to one,
except `startInboxGuardianCall` (contract only, never served, now marked deprecated) and the web-only
`GET /demo/mailbox/{id}` (HTML, not API).

## Operations by contract

"Android calls it" is `yes` when a client in `android/api` or `android/app/.../api` builds that path.
The iPhone app must cover the same functions (spec FR parity), so the generated client carries all of
them. `operationId` is the name of the generated Swift method. The Android app does not call
`updateTerm`, `listFreeStaff`, `archiveGroup` or `listStudentEnrolments` (they exist on the server and
in the contract); `startInboxGuardianCall` is called by Android and not served.

### 001 — Workspace001

| operationId | Operation | Android calls it | Server |
|---|---|---|---|
| `requestSignInCode` | `POST /auth/code/request` | yes | `api/auth.rs` |
| `verifySignInCode` | `POST /auth/code/verify` | yes | `api/auth.rs` |
| `acceptInvitation` | `POST /auth/invitations/accept` | yes | `api/auth.rs` |
| `signOut` | `POST /auth/sign-out` | yes | `api/auth.rs` |
| `signOutEverywhere` | `POST /auth/sign-out-all` | yes | `api/auth.rs` |
| `getMe` | `GET /me` | yes | `api/context.rs` |
| `updateMyPreferences` | `PATCH /me` | yes | `api/context.rs` |
| `getContext` | `GET /m/{membershipId}/context` | yes | `api/context.rs` |
| `getHome` | `GET /m/{membershipId}/home` | yes | `api/context.rs` |
| `listChildren` | `GET /m/{membershipId}/children` | yes | `api/family.rs` |
| `getBrandingCatalog` | `GET /branding/catalog` | yes | `api/admin/settings.rs` |
| `getSchoolSettings` | `GET /m/{membershipId}/admin/settings` | yes | `api/admin/settings.rs` |
| `updateSchoolSettings` | `PATCH /m/{membershipId}/admin/settings` | yes | `api/admin/settings.rs` |
| `uploadSchoolLogo` | `PUT /m/{membershipId}/admin/settings/logo` | yes | `api/admin/settings.rs` |
| `deleteSchoolLogo` | `DELETE /m/{membershipId}/admin/settings/logo` | yes | `api/admin/settings.rs` |
| `listCampuses` | `GET /m/{membershipId}/admin/campuses` | yes | `api/admin/settings.rs` |
| `createCampus` | `POST /m/{membershipId}/admin/campuses` | yes | `api/admin/settings.rs` |
| `archiveCampus` | `POST /m/{membershipId}/admin/campuses/{campusId}/archive` | yes | `api/admin/settings.rs` |
| `listPeople` | `GET /m/{membershipId}/admin/people` | yes | `api/admin/people.rs` |
| `createPerson` | `POST /m/{membershipId}/admin/people` | yes | `api/admin/people.rs` |
| `setPersonEmail` | `PUT /m/{membershipId}/admin/people/{personId}/email` | yes | `api/admin/people.rs` |
| `createInvitation` | `POST /m/{membershipId}/admin/invitations` | yes | `api/admin/people.rs` |
| `revokeInvitation` | `POST /m/{membershipId}/admin/invitations/{invitationId}/revoke` | yes | `api/admin/people.rs` |
| `resendInvitation` | `POST /m/{membershipId}/admin/invitations/{invitationId}/resend` | yes | `api/admin/people.rs` |
| `endMembership` | `POST /m/{membershipId}/admin/memberships/{targetMembershipId}/end` | yes | `api/admin/memberships.rs` |
| `endMembershipSessions` | `POST /m/{membershipId}/admin/memberships/{targetMembershipId}/end-sessions` | yes | `api/admin/memberships.rs` |
| `listGrants` | `GET /m/{membershipId}/admin/grants` | yes | `api/admin/grants.rs` |
| `createGrant` | `POST /m/{membershipId}/admin/grants` | yes | `api/admin/grants.rs` |
| `revokeGrant` | `POST /m/{membershipId}/admin/grants/{grantId}/revoke` | yes | `api/admin/grants.rs` |
| `listAuditEvents` | `GET /m/{membershipId}/admin/audit` | yes | `api/admin/audit.rs` |
| `listSupportGrants` | `GET /m/{membershipId}/admin/support-grants` | yes | `api/admin/support.rs` |
| `createSupportGrant` | `POST /m/{membershipId}/admin/support-grants` | yes | `api/admin/support.rs` |
| `revokeSupportGrant` | `POST /m/{membershipId}/admin/support-grants/{supportGrantId}/revoke` | yes | `api/admin/support.rs` |

### 002 — Students002

| operationId | Operation | Android calls it | Server |
|---|---|---|---|
| `listStudents` | `GET /m/{membershipId}/students` | yes | `api/students/students.rs` |
| `createStudent` | `POST /m/{membershipId}/students` | yes | `api/students/students.rs` |
| `getStudent` | `GET /m/{membershipId}/students/{studentId}` | yes | `api/students/students.rs` |
| `updateStudent` | `PATCH /m/{membershipId}/students/{studentId}` | yes | `api/students/students.rs` |
| `changeStudentStatus` | `POST /m/{membershipId}/students/{studentId}/status` | yes | `api/students/students.rs` |
| `listStudentHistory` | `GET /m/{membershipId}/students/{studentId}/history` | yes | `api/students/students.rs` |
| `listStudentGuardians` | `GET /m/{membershipId}/students/{studentId}/guardians` | yes | `api/students/links.rs` |
| `attachGuardian` | `POST /m/{membershipId}/students/{studentId}/guardians` | yes | `api/students/links.rs` |
| `changeGuardianLink` | `POST /m/{membershipId}/students/{studentId}/guardians/{guardianId}/change` | yes | `api/students/links.rs` |
| `endGuardianLink` | `POST /m/{membershipId}/students/{studentId}/guardians/{guardianId}/end` | yes | `api/students/links.rs` |
| `reorderGuardianLinks` | `POST /m/{membershipId}/students/{studentId}/guardians/reorder` | yes | `api/students/links.rs` |
| `listGuardians` | `GET /m/{membershipId}/guardians` | yes | `api/students/guardians.rs` |
| `getGuardian` | `GET /m/{membershipId}/guardians/{guardianId}` | yes | `api/students/guardians.rs` |
| `updateGuardian` | `PATCH /m/{membershipId}/guardians/{guardianId}` | yes | `api/students/guardians.rs` |
| `changeGuardianNumber` | `POST /m/{membershipId}/guardians/{guardianId}/number` | yes | `api/students/guardians.rs` |
| `verifyGuardian` | `POST /m/{membershipId}/guardians/{guardianId}/verify` | yes | `api/students/guardians.rs` |
| `listGuardianCandidates` | `GET /m/{membershipId}/guardian-candidates` | yes | `api/students/links.rs` |
| `listStudentDuplicates` | `GET /m/{membershipId}/student-duplicates` | yes | `api/students/duplicates.rs` |
| `resolveStudentDuplicate` | `POST /m/{membershipId}/student-duplicates/resolve` | yes | `api/students/duplicates.rs` |
| `listStudentImports` | `GET /m/{membershipId}/student-imports` | yes | `api/students/imports.rs` |
| `createStudentImport` | `POST /m/{membershipId}/student-imports` | yes | `api/students/imports.rs` |
| `getStudentImport` | `GET /m/{membershipId}/student-imports/{batchId}` | yes | `**none**` |
| `putStudentImportChunk` | `PUT /m/{membershipId}/student-imports/{batchId}/chunks/{chunkIndex}` | yes | `api/students/imports.rs` |
| `analyseStudentImport` | `POST /m/{membershipId}/student-imports/{batchId}/analyse` | yes | `api/students/imports.rs` |
| `listStudentImportRows` | `GET /m/{membershipId}/student-imports/{batchId}/rows` | yes | `api/students/imports.rs` |
| `decideStudentImportRows` | `POST /m/{membershipId}/student-imports/{batchId}/decisions` | yes | `api/students/imports.rs` |
| `confirmStudentImport` | `POST /m/{membershipId}/student-imports/{batchId}/confirm` | yes | `api/students/imports.rs` |
| `applyStudentImport` | `POST /m/{membershipId}/student-imports/{batchId}/apply` | yes | `api/students/imports.rs` |
| `cancelStudentImport` | `POST /m/{membershipId}/student-imports/{batchId}/cancel` | yes | `api/students/imports.rs` |
| `getChildProfile` | `GET /m/{membershipId}/children/{studentId}` | yes | `api/family.rs` |
| `getMyStudentProfile` | `GET /m/{membershipId}/me/student` | yes | `api/family.rs` |

### 003 — Scheduling003

| operationId | Operation | Android calls it | Server |
|---|---|---|---|
| `listAcademicYears` | `GET /m/{membershipId}/academic-years` | yes | `api/calendar.rs` |
| `createAcademicYear` | `POST /m/{membershipId}/academic-years` | yes | `api/calendar.rs` |
| `updateAcademicYear` | `PATCH /m/{membershipId}/academic-years/{yearId}` | yes | `api/calendar.rs` |
| `createTerm` | `POST /m/{membershipId}/academic-years/{yearId}/terms` | yes | `api/calendar.rs` |
| `updateTerm` | `PATCH /m/{membershipId}/terms/{termId}` | no | `api/calendar.rs` |
| `listProgrammes` | `GET /m/{membershipId}/programmes` | yes | `api/calendar.rs` |
| `createProgramme` | `POST /m/{membershipId}/programmes` | yes | `api/calendar.rs` |
| `updateProgramme` | `PATCH /m/{membershipId}/programmes/{programmeId}` | yes | `api/calendar.rs` |
| `listRooms` | `GET /m/{membershipId}/rooms` | yes | `api/calendar.rs` |
| `createRoom` | `POST /m/{membershipId}/rooms` | yes | `api/calendar.rs` |
| `updateRoom` | `PATCH /m/{membershipId}/rooms/{roomId}` | yes | `api/calendar.rs` |
| `archiveRoom` | `POST /m/{membershipId}/rooms/{roomId}/archive` | yes | `api/calendar.rs` |
| `listCalendarExceptions` | `GET /m/{membershipId}/calendar-exceptions` | yes | `api/calendar.rs` |
| `draftCalendarException` | `POST /m/{membershipId}/calendar-exceptions` | yes | `api/calendar.rs` |
| `updateCalendarException` | `PATCH /m/{membershipId}/calendar-exceptions/{exceptionId}` | yes | `api/calendar.rs` |
| `withdrawCalendarException` | `POST /m/{membershipId}/calendar-exceptions/{exceptionId}/withdraw` | yes | `api/changes.rs` |
| `listStaff` | `GET /m/{membershipId}/staff` | yes | `api/staff.rs` |
| `createStaff` | `POST /m/{membershipId}/staff` | yes | `api/staff.rs` |
| `listFreeStaff` | `GET /m/{membershipId}/staff/free` | no | `api/timetable.rs` |
| `getMyStaff` | `GET /m/{membershipId}/my/staff` | yes | `api/staff.rs` |
| `getStaff` | `GET /m/{membershipId}/staff/{staffId}` | yes | `api/staff.rs` |
| `updateStaff` | `PATCH /m/{membershipId}/staff/{staffId}` | yes | `api/staff.rs` |
| `endStaff` | `POST /m/{membershipId}/staff/{staffId}/end` | yes | `api/staff.rs` |
| `replaceStaffAvailability` | `PUT /m/{membershipId}/staff/{staffId}/availability` | yes | `api/staff.rs` |
| `setStaffContact` | `PUT /m/{membershipId}/staff/{staffId}/contact` | yes | `api/staff.rs` |
| `listGroups` | `GET /m/{membershipId}/groups` | yes | `api/groups.rs` |
| `createGroup` | `POST /m/{membershipId}/groups` | yes | `api/groups.rs` |
| `getGroup` | `GET /m/{membershipId}/groups/{groupId}` | yes | `api/groups.rs` |
| `updateGroup` | `PATCH /m/{membershipId}/groups/{groupId}` | yes | `api/groups.rs` |
| `archiveGroup` | `POST /m/{membershipId}/groups/{groupId}/archive` | no | `api/groups.rs` |
| `listGroupTeachers` | `GET /m/{membershipId}/groups/{groupId}/teachers` | yes | `api/groups.rs` |
| `assignGroupTeacher` | `POST /m/{membershipId}/groups/{groupId}/teachers` | yes | `api/groups.rs` |
| `endTeachingAssignment` | `POST /m/{membershipId}/teaching-assignments/{assignmentId}/end` | yes | `api/groups.rs` |
| `listGroupEnrolments` | `GET /m/{membershipId}/groups/{groupId}/enrolments` | yes | `api/groups.rs` |
| `addStudentToGroup` | `POST /m/{membershipId}/groups/{groupId}/enrolments` | yes | `api/groups.rs` |
| `endGroupEnrolment` | `POST /m/{membershipId}/group-enrolments/{enrolmentId}/end` | yes | `api/groups.rs` |
| `transferStudent` | `POST /m/{membershipId}/group-enrolments/transfer` | yes | `api/groups.rs` |
| `getGroupRoster` | `GET /m/{membershipId}/groups/{groupId}/roster` | yes | `api/groups.rs` |
| `listStudentEnrolments` | `GET /m/{membershipId}/students/{studentId}/enrolments` | no | `api/groups.rs` |
| `listTimetables` | `GET /m/{membershipId}/timetables` | yes | `api/timetable.rs` |
| `createTimetable` | `POST /m/{membershipId}/timetables` | yes | `api/timetable.rs` |
| `getTimetable` | `GET /m/{membershipId}/timetables/{timetableId}` | yes | `api/timetable.rs` |
| `updateTimetable` | `PATCH /m/{membershipId}/timetables/{timetableId}` | yes | `api/timetable.rs` |
| `discardTimetable` | `POST /m/{membershipId}/timetables/{timetableId}/discard` | yes | `api/timetable.rs` |
| `withdrawTimetable` | `POST /m/{membershipId}/timetables/{timetableId}/withdraw` | yes | `api/timetable.rs` |
| `addTimetableSlot` | `POST /m/{membershipId}/timetables/{timetableId}/slots` | yes | `api/timetable.rs` |
| `updateTimetableSlot` | `PATCH /m/{membershipId}/timetable-slots/{slotId}` | yes | `api/timetable.rs` |
| `removeTimetableSlot` | `POST /m/{membershipId}/timetable-slots/{slotId}/remove` | yes | `api/timetable.rs` |
| `checkTimetable` | `GET /m/{membershipId}/timetables/{timetableId}/check` | yes | `api/timetable.rs` |
| `previewTimetablePublish` | `POST /m/{membershipId}/timetables/{timetableId}/publish-preview` | yes | `api/timetable.rs` |
| `publishTimetable` | `POST /m/{membershipId}/timetables/{timetableId}/publish` | yes | `api/timetable.rs` |
| `listSessionChanges` | `GET /m/{membershipId}/session-changes` | yes | `api/changes.rs` |
| `draftSessionChange` | `POST /m/{membershipId}/session-changes` | yes | `api/changes.rs` |
| `discardSessionChange` | `POST /m/{membershipId}/session-changes/{changeId}/discard` | yes | `api/changes.rs` |
| `previewChangesPublish` | `POST /m/{membershipId}/changes/publish-preview` | yes | `api/changes.rs` |
| `publishChanges` | `POST /m/{membershipId}/changes/publish` | yes | `api/changes.rs` |
| `listSessions` | `GET /m/{membershipId}/sessions` | yes | `api/schedule.rs` |
| `getSession` | `GET /m/{membershipId}/sessions/{sessionId}` | yes | `api/schedule.rs` |
| `listMySessions` | `GET /m/{membershipId}/my/sessions` | yes | `api/schedule.rs` |
| `listStudentSessions` | `GET /m/{membershipId}/students/{studentId}/sessions` | yes | `api/schedule.rs` |
| `getToday` | `GET /m/{membershipId}/today` | yes | `api/schedule.rs` |
| `listPublications` | `GET /m/{membershipId}/publications` | yes | `api/timetable.rs` |
| `getPublication` | `GET /m/{membershipId}/publications/{publicationId}` | yes | `api/timetable.rs` |

### 004 — Attendance004

| operationId | Operation | Android calls it | Server |
|---|---|---|---|
| `listMyRegisters` | `GET /m/{membershipId}/registers/mine` | yes | `api/registers.rs` |
| `getRegister` | `GET /m/{membershipId}/sessions/{sessionId}/register` | yes | `api/registers.rs` |
| `syncRegister` | `POST /m/{membershipId}/sessions/{sessionId}/register/sync` | yes | `api/registers.rs` |
| `correctRegister` | `POST /m/{membershipId}/sessions/{sessionId}/register/corrections` | yes | `api/registers.rs` |
| `getRegisterHistory` | `GET /m/{membershipId}/sessions/{sessionId}/register/history` | yes | `api/registers.rs` |
| `releaseRegister` | `POST /m/{membershipId}/sessions/{sessionId}/register/release` | yes | `api/registers.rs` |
| `remindRegisterTeacher` | `POST /m/{membershipId}/sessions/{sessionId}/register/remind` | yes | `api/registers.rs` |
| `listOutstandingRegisters` | `GET /m/{membershipId}/registers/outstanding` | yes | `api/registers.rs` |
| `listAwaitingRelease` | `GET /m/{membershipId}/registers/awaiting-release` | yes | `api/registers.rs` |
| `reportAbsence` | `POST /m/{membershipId}/absences` | yes | `api/absences.rs` |
| `listAbsences` | `GET /m/{membershipId}/absences` | yes | `api/absences.rs` |
| `getAbsence` | `GET /m/{membershipId}/absences/{absenceId}` | yes | `api/absences.rs` |
| `updateAbsence` | `PATCH /m/{membershipId}/absences/{absenceId}` | yes | `api/absences.rs` |
| `confirmAbsence` | `POST /m/{membershipId}/absences/{absenceId}/confirm` | yes | `api/absences.rs` |
| `withdrawAbsence` | `POST /m/{membershipId}/absences/{absenceId}/withdraw` | yes | `api/absences.rs` |
| `amendAbsence` | `POST /m/{membershipId}/absences/{absenceId}/amend` | yes | `api/absences.rs` |
| `getCoverDesk` | `GET /m/{membershipId}/cover/desk` | yes | `api/cover.rs` |
| `getCoverOptions` | `GET /m/{membershipId}/sessions/{sessionId}/cover-options` | yes | `api/cover.rs` |
| `decideCover` | `PUT /m/{membershipId}/sessions/{sessionId}/cover` | yes | `api/cover.rs` |
| `getCoverHistory` | `GET /m/{membershipId}/sessions/{sessionId}/cover` | yes | `api/cover.rs` |
| `getAttendanceToday` | `GET /m/{membershipId}/attendance/today` | yes | `api/attendance.rs` |
| `listAbsentPupils` | `GET /m/{membershipId}/attendance/absent-pupils` | yes | `api/attendance.rs` |
| `getStudentAttendance` | `GET /m/{membershipId}/students/{studentId}/attendance` | yes | `api/attendance.rs` |
| `listContactAttempts` | `GET /m/{membershipId}/students/{studentId}/contact-attempts` | yes | `api/attendance.rs` |
| `startContactAttempt` | `POST /m/{membershipId}/students/{studentId}/contact-attempts` | yes | `api/attendance.rs` |
| `recordContactOutcome` | `POST /m/{membershipId}/contact-attempts/{attemptId}/outcome` | yes | `api/attendance.rs` |
| `getChildAttendance` | `GET /m/{membershipId}/children/{studentId}/attendance` | yes | `api/attendance.rs` |
| `getMyAttendance` | `GET /m/{membershipId}/me/attendance` | yes | `api/attendance.rs` |
| `getAttendanceSettings` | `GET /m/{membershipId}/admin/attendance-settings` | yes | `api/attendance.rs` |
| `updateAttendanceSettings` | `PUT /m/{membershipId}/admin/attendance-settings` | yes | `api/attendance.rs` |

### 005 — Inbox005

| operationId | Operation | Android calls it | Server |
|---|---|---|---|
| `resolveInboxLink` | `GET /inbox/links/{locator}` | yes | `api/inbox.rs` |
| `getInboxOptions` | `GET /m/{membershipId}/inbox/options` | yes | `api/inbox.rs` |
| `listInboxDrafts` | `GET /m/{membershipId}/inbox/drafts` | yes | `api/inbox.rs` |
| `createInboxDraft` | `POST /m/{membershipId}/inbox/drafts` | yes | `api/inbox.rs` |
| `getInboxDraft` | `GET /m/{membershipId}/inbox/drafts/{draftId}` | yes | `api/inbox.rs` |
| `saveInboxDraft` | `PUT /m/{membershipId}/inbox/drafts/{draftId}` | yes | `api/inbox.rs` |
| `previewInboxAudience` | `POST /m/{membershipId}/inbox/drafts/{draftId}/preview` | yes | `api/inbox.rs` |
| `publishInboxNotice` | `POST /m/{membershipId}/inbox/drafts/{draftId}/publish` | yes | `api/inbox.rs` |
| `listInboxNotices` | `GET /m/{membershipId}/inbox/notices` | yes | `api/inbox.rs` |
| `getInboxNotice` | `GET /m/{membershipId}/inbox/notices/{noticeId}` | yes | `api/inbox.rs` |
| `listInboxNoticeHistory` | `GET /m/{membershipId}/inbox/notices/{noticeId}/history` | yes | `api/inbox.rs` |
| `openInboxNotice` | `POST /m/{membershipId}/inbox/notices/{noticeId}/opened` | yes | `api/inbox.rs` |
| `acknowledgeInboxNotice` | `POST /m/{membershipId}/inbox/notices/{noticeId}/acknowledgements` | yes | `api/inbox.rs` |
| `listInboxRecipientStatus` | `GET /m/{membershipId}/inbox/notices/{noticeId}/recipients` | yes | `api/inbox.rs` |
| `remindInboxRecipients` | `POST /m/{membershipId}/inbox/notices/{noticeId}/reminders` | yes | `api/inbox.rs` |
| `startInboxGuardianCall` | `POST /m/{membershipId}/inbox/notices/{noticeId}/recipients/{recipientId}/calls` | yes | `**none**` |
| `correctInboxNotice` | `POST /m/{membershipId}/inbox/notices/{noticeId}/corrections` | yes | `api/inbox.rs` |
| `archiveInboxNotice` | `POST /m/{membershipId}/inbox/notices/{noticeId}/archive` | yes | `api/inbox.rs` |
| `listInboxThreads` | `GET /m/{membershipId}/inbox/threads` | yes | `api/inbox.rs` |
| `createInboxThread` | `POST /m/{membershipId}/inbox/threads` | yes | `api/inbox.rs` |
| `getInboxThread` | `GET /m/{membershipId}/inbox/threads/{threadId}` | yes | `api/inbox.rs` |
| `reviewInboxThread` | `POST /m/{membershipId}/inbox/threads/{threadId}/reviews` | yes | `api/inbox.rs` |
| `postInboxMessage` | `POST /m/{membershipId}/inbox/threads/{threadId}/messages` | yes | `api/inbox.rs` |
| `assignInboxThread` | `PUT /m/{membershipId}/inbox/threads/{threadId}/assignment` | yes | `api/inbox.rs` |
| `resolveInboxThread` | `POST /m/{membershipId}/inbox/threads/{threadId}/resolve` | yes | `api/inbox.rs` |
| `getInboxPreferences` | `GET /m/{membershipId}/inbox/preferences` | yes | `api/inbox.rs` |
| `setInboxEmailPreference` | `PUT /m/{membershipId}/inbox/preferences/email` | yes | `api/inbox.rs` |
| `registerInboxDevice` | `POST /m/{membershipId}/inbox/devices` | yes | `api/inbox.rs` |
| `revokeInboxDevice` | `DELETE /m/{membershipId}/inbox/devices/{registrationId}` | yes | `api/inbox.rs` |
| `getInboxSettings` | `GET /m/{membershipId}/inbox/settings` | yes | `api/inbox.rs` |
| `setInboxSettings` | `PUT /m/{membershipId}/inbox/settings` | yes | `api/inbox.rs` |

### 010 — Demo010

| operationId | Operation | Android calls it | Server |
|---|---|---|---|
| `listDemoPersonas` | `GET /demo/personas` | yes | `demo/api.rs` |
| `enterDemo` | `POST /demo/enter` | yes | `demo/api.rs` |
| `switchDemoRole` | `POST /demo/role` | yes | `demo/api.rs` |
| `startOverDemo` | `POST /demo/start-over` | yes | `demo/api.rs` |
| `listDemoMailbox` | `GET /demo/mailbox` | yes | `demo/api.rs` |

## Corrections made to the contracts

Server references are file and line in this checkout.

### Generator constructs (all contracts)

| # | Correction | Why |
|---|---|---|
| G1 | 90 properties written as `oneOf: [X, {type: 'null'}]` in 002, 003 and 004 became `type: [T, 'null']` (strings, arrays) or a plain `$ref` (references). | Apple's generator answers `Schema "null" is not supported, skipping` and **drops the property from the generated type**. `RosterEntry.mark`, the heart of the register, was missing before this change. Decoding a JSON `null` into an optional property is fine. |
| G2 | Five required-and-nullable references to `Mark` left the `required` list: `RosterEntry.mark`, `MarkOp.mark`, `SyncResult.conflicts[].server_mark`, `CorrectionOp.from_mark`, `CorrectionItem.from_mark`. | A required non-optional Swift `Mark` cannot decode the `null` that `crates/db/src/registers.rs:151` produces. The server reads an absent `mark` like `null` (`registers.rs:282` and `:335`). |
| G3 | 17 request fields where the server tells "absent" (unchanged) from `null` (clear) became free-form values (`OpenAPIValueContainer?`) with a description: `PreferencesUpdate.preferred_language`; `SettingsUpdate.name_latin/contact_phone/contact_email/contact_address`; `StudentUpdate.name_latin`; `GuardianUpdate.name_latin/email`; `StaffUpdate.ends_on`; `GroupUpdate.capacity`; `TimetableUpdate.effective_to`; `SlotUpdate.teacher_id/room_id`; `SessionChangeCreate.room_id/teacher_id`; `AbsenceEdit.reason`; `AttendanceSettingsUpdate.cover_coordinator_membership_id/mark_labels`. | A generated optional that is `nil` is left out of the body; it can never send `null`. A free-form value can (`OpenAPIValueContainer(nilLiteral: ())`). Readers: `context.rs:131-140` (`present`), `admin/settings.rs:117-141`, `students/students.rs:539`, `students/guardians.rs:247`, `staff.rs:283`, `groups.rs:231`, `timetable.rs:230` and `:410` (`nullable`), `changes.rs:117`, `absences.rs:330`, `attendance.rs:162-181`. |
| G4 | `operationId` added to every operation of 001 (33), 002 (31), 003 (63) and 010 (5). 004 and 005 already had them. | Without it the generator names methods after the path (`get_sol_m_sol__lcub_…`). Names follow the Android interfaces where one exists. |
| G5 | `401`, `404`, `422` (and `409` where a coded refusal exists) added to the operations that can answer them; `404` to every 010 operation. | The iPhone app tells `401`, `403` and a refusal apart (015 FR-030). The server answers `401` from `auth.begin` for any authenticated route, `404` for a path id that is unknown or malformed (`path_id`/`parse_uuid`), `422` for an unreadable body or query (`read_json`, `api/mod.rs:90`). `students::Code::status` (`students.rs:102-116`) gives the 409s of 002. Not added: `401` on `POST /auth/sign-out` (always `204`, `auth.rs:223-233`) and on 010 `role`/`start-over` (the visit token authorises them). |

### 001 Workspace

| # | Correction | Server |
|---|---|---|
| 1.1 | **Added** `DELETE /m/{membershipId}/admin/settings/logo` (`deleteSchoolLogo`, answers `SchoolIdentity`). The Android app calls it. | `admin/settings.rs:50` and `:242` |
| 1.2 | `GET /admin/grants` had no response schema: added `GrantList {items: [Grant]}`. | `admin/grants.rs:112` |
| 1.3 | `Grant` gained `reason`, `revoked_reason`, `scope {group_id}` and `state (active, expired, revoked)`. | `admin/grants.rs:42-56` |
| 1.4 | `SupportGrant` gained `accesses` and `last_access_at`. | `admin/support.rs:40-52` |
| 1.5 | `GET /admin/people` gained the `show` query parameter (`all`, `staff`, `guardians`, `students`). | `admin/people.rs:121`, `db/persons.rs:265-290` |
| 1.6 | `POST /admin/support-grants/{id}/revoke` now declares its JSON body (`Reason`). The handler reads one (`read_json`) and answers `422` to an empty body. | `admin/support.rs:156` |
| 1.7 | `SchoolIdentity.typeface` is optional, nullable and a plain string, no longer a required `readex_pro`/`rubik` enum. It is the retired 009 choice, an opaque stored string that is `NULL`-able in the sign-in summaries. | `db/context.rs:209-211` |
| 1.8 | `SchoolSettings` gained `default_language`; `GET /branding/catalog` is declared without a session (`security: []`) and says `typefaces` is empty. | `admin/settings.rs:83`, `:48` and `:102` |
| 1.9 | `422` added to the three sign-in operations (bad email, bad code format, unreadable body). | `auth.rs:91`, `:149` |

### 002 Students and families

| # | Correction | Server |
|---|---|---|
| 2.1 | `StudentSummary` gained `via_guardian` (the guardian a search matched through). | `students/students.rs:412` |
| 2.2 | `GuardianAttach` gained `verification_document` and `confirmations`. | `students/students.rs:68-78`, `links.rs:78-80` |
| 2.3 | `LinkFlags.receives_attendance` is optional (the finance officer's view has two flags); a scheduled change carries a partial `LinkFlagsChange` with no required property. | `students/students.rs:235`, `:269-295` |
| 2.4 | `DuplicatePair.student_a/b` is a new `DuplicateSide` (no `person_id`, which `StudentSummary` required; plus the names of the guardians). | `students/duplicates.rs:39-52` |
| 2.5 | `DuplicateResolve` gained `archive_student_id`. | `students/duplicates.rs:90` |
| 2.6 | `HistoryPage` gained `enrolment_periods`. | `students/students.rs:639-645` |
| 2.7 | `GuardianCandidate` gained `guardian_id`. | `students/links.rs:117` |
| 2.8 | `409` added to the import operations (`import_open_exists`, `import_unresolved`, `import_invalid_state`), duplicate resolution (`duplicate_already_reviewed`), link change and reorder (`link_overlap`, `link_ended`). | `students.rs:59-62`, `:102-116` |

### 003 Staff, groups and timetable

| # | Correction | Server |
|---|---|---|
| 3.1 | `GET /staff/free` answers the new `FreeStaff {id, person_id, name, kind, title}`, not `StaffSummary` (whose `starts_on` and `has_account` are required and absent here). | `timetable.rs:525` |
| 3.2 | `POST /changes/publish-preview` answers the new `ChangesPreview` (drafts, teachers, groups, counts, affected range, `publication`), not `PublishPreview` (whose `effective_from`, `slot_changes`, `blocking` and `warnings` the server never sends). | `changes.rs:67-85` |
| 3.3 | `SessionChange.session` is the new `SessionChangeSession {id, group, session_date}`, not a full `SessionView`. | `changes.rs:59` |
| 3.4 | `Clash` gained `code (slot_clash, teacher_not_assigned, teacher_inactive)`; blocking items of a check or a preview carry it. | `timetable.rs:128`, `domain/timetable.rs:159-173` |
| 3.5 | `SessionView.needs_teacher` gained `absent_uncovered`. | `schedule.rs:312`, `db/timetable/reads.rs:138` |
| 3.6 | `StaffCreate.person` gained `form_of_address (f, m)`. | `staff.rs:254` |
| 3.7 | The body of `POST /timetables/{id}/publish` and `/publish-preview` is optional. | `timetable.rs:475`, `:495` |

### 004 Attendance and cover

| # | Correction | Server |
|---|---|---|
| 4.1 | `RegisterView.teacher_of_record.staff_id` is nullable (no teacher of record). | `registers.rs:112`, `db/registers.rs:184` |
| 4.2 | `OutstandingItem.teacher` is `{id (nullable), name}`, not a `StaffRef`. | `registers.rs:202`, `db/registers.rs:1513` |
| 4.3 | `AttendanceSettings.mark_labels` and the update's `mark_labels` use the new `MarkLabelOverrides` (no required mark): the server sends only the marks the school reworded, or `null`. | `attendance.rs:61-70` |
| 4.4 | `POST …/register/remind` answers `202` with the new `ReminderAccepted {reminded_at}` (the contract said "no body"). | `registers.rs:493` |
| 4.5 | `Problem` gained `first_reminded_at` (the `429` of a second reminder). | `registers.rs:252` |
| 4.6 | `SyncRequest.base_revision` documented as accepted and not read. | `parse_sync_request` in `registers.rs` |
| 4.7 | `404` added to the register, absence and cover writes (unknown session or absence); `422` to the date-window reads. | `registers.rs:224`, `absences.rs:132` |

### 005 Inbox and 010 Demo

| # | Correction | Server |
|---|---|---|
| 5.1 | `startInboxGuardianCall` marked `deprecated` and described as not served: there is no route, a call answers `404`, and `RecipientStatus.canCall` is hard-coded `false`. | `api/inbox.rs:830` (no `…/calls` route among the routes at `:27-122`) |
| 10.1 | `Problem` response component added; `401`, `404`, `409`, `422`, `429` added where `demo/api.rs` answers them. | `demo/api.rs:51-64`, `:128-172` |
| 10.2 | `GET /demo/mailbox`: the server returns the whole mailbox and ignores `cursor`; the contract says so. | `demo/mailbox.rs:208-218` |

## Server behaviour that looks wrong (not changed)

1. **Every API sign-in is recorded as an Android session.** `ClientKind::Android` is hard-coded for the
   code sign-in, the invitation and the demo API (`auth.rs:155`, `:206`, `demo/api.rs:124`), so an
   iPhone session shows as `android` in the session list and audit. Needs an `ios` kind (or a client
   hint) before the iPhone ships.
2. **Mixed timestamp shapes.** Most instants use `DateTime::to_rfc3339()` (`+00:00`, fractional
   seconds when the value has them), a few use `%Y-%m-%dT%H:%M:%SZ` (`timetable.rs:76`,
   `changes.rs:63`, `demo/mailbox.rs:215`). The generator's default `.iso8601` transcoder refuses
   fractional seconds and `.iso8601WithFractionalSeconds` refuses their absence, so T013 needs a
   tolerant `DateTranscoder`.
3. **`PATCH` on years, terms, programmes, rooms and calendar exceptions replaces the record.** The
   handlers validate the whole form (`calendar.rs:183-185`, `:202-204`): a body without `name` is
   `422`, and a programme patched without `teaching_days` goes back to the default days. The verb
   suggests a partial update.
4. **`startInboxGuardianCall` is declared and never served**, and `canCall` is always `false`
   (`inbox.rs:830`). The Android client has a `call()` method that can only fail.
5. **`PATCH /admin/settings` refuses unknown fields** (`deny_unknown_fields`, `admin/settings.rs:123`)
   and accepts `typeface` only to ignore it; a generated client must not send fields the contract
   gained later than the server.
6. **`GET /students/{id}/sessions` answers `403`, not `404`,** for a student the caller cannot see
   (`schedule.rs:134`); `GET /children/{id}/attendance` does the same. Harmless, but the contract's
   `404` is only for a malformed id.
7. **Android only** (client code, not server): `SchedulingApi.parsePublication` reads `timetable_label`,
   `materialised_until` and `materialised_at`, which no handler sends, and `publishChanges` parses a
   `Publication` as a changes preview (its `publication` key is never there). The iPhone client is
   generated from the contract and does not inherit either.

## Validation

- `ruby -ryaml -e 'YAML.safe_load(…)'` on all six contracts: valid.
- `ios/ManbitnaAPI/sync-contracts.sh` then `swift build -j 4` in `ios/ManbitnaAPI`: **Build complete**,
  no `Schema "null" is not supported` warning left (90 before).
- `android: ./gradlew :api:test` (JDK 17, offline): passes (002 still has 31 operations; 001 and 005
  models regenerate).
- `tests/access/tests/no_pay_fields.rs` constraints on the 003 contract kept (no pay name, same
  sentence).
- Not done: a replay against a running server. Add it to T014 (one read per module) and extend it per story.
