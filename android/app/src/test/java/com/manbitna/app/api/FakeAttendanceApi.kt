package com.manbitna.app.api

/** Shared in-memory fake of [AttendanceApi] for Android unit tests (US1–US7). */
open class FakeAttendanceApi : AttendanceApi {
    val absences = mutableListOf<AbsenceDto>()
    var nextProblem: ApiProblem? = null
    var settings = AttendanceSettingsDto("daily", "on_submission", 1, "10:00", 15, listOf("administrator"))
    var today = AttendanceTodayDto("2026-11-01", 0, 0, 0, 0, 0, 0)
    val deskItems = mutableListOf<DeskItemDto>()
    var coverOptions: CoverOptionsDto? = null
    val coverHistory = mutableListOf<CoverDecisionDto>()
    val myRegisters = mutableListOf<MyRegisterItemDto>()
    val registers = mutableMapOf<String, RegisterViewDto>()
    var syncHandler: ((String, SyncRequestDto) -> SyncResultDto)? = null
    var correctHandler: ((String, CorrectionRequestDto) -> CorrectionResultDto)? = null
    var outstandingPage = OutstandingPageDto(emptyList(), OutstandingTotalsDto(0, 0))
    val remindedSessions = mutableListOf<String>()
    val registerHistory = mutableListOf<CorrectionItemDto>()
    var studentAttendance: StudentAttendanceDto? = null
    val awaitingRelease = mutableListOf<AwaitingReleaseItemDto>()
    val releasedSessions = mutableListOf<String>()
    var familyAttendance: FamilyAttendanceDto? = null
    val absentPupils = mutableListOf<AbsentPupilItemDto>()
    var contactOptions = ContactOptionsDto(emptyList(), emptyList())
    val startedAttempts = mutableListOf<ContactAttemptDto>()

    protected fun maybeThrow() {
        nextProblem?.let { p ->
            nextProblem = null
            throw ProblemException(p)
        }
    }

    override suspend fun listAbsences(status: String?, staffId: String?): List<AbsenceDto> {
        maybeThrow()
        return absences.filter { (status == null || it.status == status) && (staffId == null || it.staff.id == staffId) }
    }

    override suspend fun getAbsence(absenceId: String): AbsenceDto {
        maybeThrow()
        return absences.first { it.id == absenceId }
    }

    override suspend fun reportAbsence(staffId: String?, startsAt: String, endsAt: String, reason: String?, lateReason: String?): AbsenceDto {
        maybeThrow()
        val created = AbsenceDto(
            id = "abs-${absences.size + 1}",
            staff = StaffRef(staffId ?: "st-self", "أمينة"),
            startsAt = startsAt,
            endsAt = endsAt,
            reason = reason,
            status = "reported",
            reportedBy = "أمينة",
            reportedAt = startsAt,
            onBehalf = staffId != null,
            enteredAfterStart = lateReason != null,
            lateReason = lateReason,
        )
        absences.add(created)
        return created
    }

    override suspend fun updateAbsence(absenceId: String, startsAt: String?, endsAt: String?, reason: String?): AbsenceDto {
        maybeThrow()
        val idx = absences.indexOfFirst { it.id == absenceId }
        val updated = absences[idx].copy(startsAt = startsAt ?: absences[idx].startsAt, endsAt = endsAt ?: absences[idx].endsAt, reason = reason ?: absences[idx].reason)
        absences[idx] = updated
        return updated
    }

    override suspend fun confirmAbsence(absenceId: String): AbsenceDto {
        maybeThrow()
        val idx = absences.indexOfFirst { it.id == absenceId }
        val updated = absences[idx].copy(status = "confirmed")
        absences[idx] = updated
        return updated
    }

    override suspend fun withdrawAbsence(absenceId: String, reason: String): AbsenceDto {
        maybeThrow()
        val idx = absences.indexOfFirst { it.id == absenceId }
        val updated = absences[idx].copy(status = "withdrawn", withdrawnReason = reason)
        absences[idx] = updated
        return updated
    }

    override suspend fun amendAbsence(absenceId: String, startsAt: String, endsAt: String, reason: String?, changeReason: String): AbsenceDto {
        maybeThrow()
        val idx = absences.indexOfFirst { it.id == absenceId }
        val orig = absences[idx]
        absences[idx] = orig.copy(status = "withdrawn", withdrawnReason = changeReason)
        val rep = orig.copy(id = "abs-${absences.size + 1}", startsAt = startsAt, endsAt = endsAt, reason = reason, status = "confirmed", replacesAbsenceId = absenceId)
        absences.add(rep)
        return rep
    }

    override suspend fun getAttendanceSettings(): AttendanceSettingsDto { maybeThrow(); return settings }
    override suspend fun updateAttendanceSettings(update: AttendanceSettingsUpdate): AttendanceSettingsDto {
        maybeThrow()
        settings = settings.copy(
            releasePolicy = update.releasePolicy ?: settings.releasePolicy,
            correctionWindowTeachingDays = update.correctionWindowTeachingDays ?: settings.correctionWindowTeachingDays,
            dailyCutoffTime = update.dailyCutoffTime ?: settings.dailyCutoffTime,
            sessionGraceMinutes = update.sessionGraceMinutes ?: settings.sessionGraceMinutes,
            selfCheckIn = update.selfCheckIn ?: settings.selfCheckIn,
            arrivalNotifications = update.arrivalNotifications ?: settings.arrivalNotifications,
            checkInLeadMinutes = update.checkInLeadMinutes ?: settings.checkInLeadMinutes,
        )
        return settings
    }

    override suspend fun getAttendanceToday(): AttendanceTodayDto { maybeThrow(); return today }
    override suspend fun getCoverDesk(date: String?): List<DeskItemDto> { maybeThrow(); return deskItems.toList() }
    override suspend fun getCoverOptions(sessionId: String): CoverOptionsDto { maybeThrow(); return coverOptions!! }
    override suspend fun decideCover(sessionId: String, request: CoverDecisionRequestDto): CoverDecisionDto {
        maybeThrow()
        val d = CoverDecisionDto(
            id = "dec-${coverHistory.size + 1}",
            sessionId = sessionId,
            absenceId = request.absenceId,
            kind = request.kind,
            note = request.note,
            changeReason = request.changeReason,
            decidedBy = "جميلة",
            decidedAt = "2026-11-01T07:00:00Z",
            substitute = request.substituteStaffId?.let { SubstituteDto(it, "خالد", emptyList(), request.overrideReason, request.inviteEmail != null) },
        )
        coverHistory.add(0, d)
        return d
    }
    override suspend fun getCoverHistory(sessionId: String): List<CoverDecisionDto> { maybeThrow(); return coverHistory.toList() }
    override suspend fun listMyRegisters(from: String?, to: String?): List<MyRegisterItemDto> { maybeThrow(); return myRegisters.toList() }
    var checkInResult = CheckInResultDto("accepted", "عمر")
    override suspend fun getMyAttendanceCard() = AttendanceCardDto("مدرسة السدر", "عمر", emptyList())
    val scans = mutableListOf<Triple<String, String, String>>()
    override suspend fun checkIn(scanId: String, sessionId: String, code: String): CheckInResultDto {
        maybeThrow()
        scans += Triple(scanId, sessionId, code)
        return checkInResult
    }

    val entranceScans = mutableListOf<Triple<String, String, String?>>()
    var entranceResult = CheckInResultDto("accepted", "عمر")
    var capabilities = ScanCapabilitiesDto(entrance = true, sessionScope = true, scanEnabled = true)
    var recent = RecentScansDto(0, emptyList())
    override suspend fun entranceCheckIn(scanId: String, code: String, sessionId: String?): CheckInResultDto {
        maybeThrow()
        entranceScans += Triple(scanId, code, sessionId)
        return entranceResult
    }
    override suspend fun scanCapabilities(): ScanCapabilitiesDto { maybeThrow(); return capabilities }
    override suspend fun recentScans(entrance: Boolean, sessionId: String?): RecentScansDto { maybeThrow(); return recent }

    override suspend fun getRegister(sessionId: String): RegisterViewDto { maybeThrow(); return registers.getValue(sessionId) }
    override suspend fun syncRegister(sessionId: String, request: SyncRequestDto): SyncResultDto {
        maybeThrow()
        return syncHandler?.invoke(sessionId, request) ?: SyncResultDto(
            register = RegisterSummaryDto(sessionId, if (request.submit != null) "submitted" else "in_progress", 2, request.submit?.submittedAt, null),
            applied = request.ops.map { it.opId },
            receivedAt = "2026-11-01T08:15:00Z",
        )
    }
    override suspend fun correctRegister(sessionId: String, request: CorrectionRequestDto): CorrectionResultDto {
        maybeThrow()
        return correctHandler?.invoke(sessionId, request) ?: CorrectionResultDto(
            register = RegisterSummaryDto(sessionId, "submitted", 3, "2026-11-01T08:15:00Z", null),
            applied = request.corrections.map { CorrectionAppliedDto(it.opId, "corr-${it.opId}", it.toMark) },
            rejected = emptyList(),
            receivedAt = "2026-11-01T09:00:00Z",
        )
    }
    override suspend fun listOutstandingRegisters(from: String?, to: String?): OutstandingPageDto { maybeThrow(); return outstandingPage }
    override suspend fun remindRegisterTeacher(sessionId: String) { maybeThrow(); remindedSessions.add(sessionId) }
    override suspend fun getRegisterHistory(sessionId: String): List<CorrectionItemDto> { maybeThrow(); return registerHistory.toList() }
    override suspend fun getStudentAttendance(studentId: String, from: String?, to: String?): StudentAttendanceDto { maybeThrow(); return studentAttendance!! }
    override suspend fun listAwaitingRelease(): List<AwaitingReleaseItemDto> { maybeThrow(); return awaitingRelease.toList() }
    override suspend fun releaseRegister(sessionId: String): RegisterSummaryDto {
        maybeThrow()
        releasedSessions.add(sessionId)
        awaitingRelease.removeAll { it.session.id == sessionId }
        return RegisterSummaryDto(sessionId, "submitted", 2, "2026-11-01T08:15:00Z", "2026-11-01T10:00:00Z")
    }
    override suspend fun getChildAttendance(studentId: String, from: String?, to: String?): FamilyAttendanceDto { maybeThrow(); return familyAttendance!! }
    override suspend fun getMyAttendance(from: String?, to: String?): FamilyAttendanceDto { maybeThrow(); return familyAttendance!! }
    override suspend fun listAbsentPupils(date: String?, groupId: String?): List<AbsentPupilItemDto> { maybeThrow(); return absentPupils.toList() }
    override suspend fun listContactAttempts(studentId: String): ContactOptionsDto { maybeThrow(); return contactOptions }
    override suspend fun startContactAttempt(studentId: String, clientId: String, guardianId: String, purpose: String, attendanceMarkId: String?, outcome: String?, note: String?, presenceRequestId: String?): ContactAttemptStartedDto {
        maybeThrow()
        val att = ContactAttemptDto(clientId, studentId, guardianId, attendanceMarkId, purpose, "الإدارة", "2026-11-01T09:30:00Z", outcome, outcome?.let { "2026-11-01T09:30:00Z" }, note)
        startedAttempts.add(att)
        return ContactAttemptStartedDto(att, if (outcome == null) "tel:+213555000111" else null)
    }
    override suspend fun recordContactOutcome(attemptId: String, outcome: String, note: String?): ContactAttemptDto {
        maybeThrow()
        val idx = startedAttempts.indexOfFirst { it.id == attemptId }
        val updated = startedAttempts[idx].copy(outcome = outcome, outcomeAt = "2026-11-01T09:35:00Z", note = note)
        startedAttempts[idx] = updated
        return updated
    }
}
