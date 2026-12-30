package com.manbitna.app.api

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/** Contract interface for all feature 004 API endpoints (`/api/v1/m/{membershipId}/...`). */
interface AttendanceApi : com.manbitna.app.followup.QueueSource {
    // US1: Absences & settings
    suspend fun listAbsences(status: String? = null, staffId: String? = null): List<AbsenceDto>
    suspend fun getAbsence(absenceId: String): AbsenceDto
    suspend fun reportAbsence(
        staffId: String? = null,
        startsAt: String,
        endsAt: String,
        reason: String? = null,
        lateReason: String? = null,
    ): AbsenceDto
    suspend fun updateAbsence(absenceId: String, startsAt: String?, endsAt: String?, reason: String?): AbsenceDto
    suspend fun confirmAbsence(absenceId: String): AbsenceDto
    suspend fun withdrawAbsence(absenceId: String, reason: String): AbsenceDto
    suspend fun amendAbsence(absenceId: String, startsAt: String, endsAt: String, reason: String?, changeReason: String): AbsenceDto
    suspend fun getAttendanceSettings(): AttendanceSettingsDto
    suspend fun updateAttendanceSettings(update: AttendanceSettingsUpdate): AttendanceSettingsDto
    suspend fun getAttendanceToday(): AttendanceTodayDto

    // US2: Cover
    suspend fun getCoverDesk(date: String? = null): List<DeskItemDto>
    suspend fun getCoverOptions(sessionId: String): CoverOptionsDto
    suspend fun decideCover(sessionId: String, request: CoverDecisionRequestDto): CoverDecisionDto
    suspend fun getCoverHistory(sessionId: String): List<CoverDecisionDto>

    // US3: Registers & offline sync
    /** Without a range the school picks it: from the oldest register still writable to the coming days (004 FR-028). */
    suspend fun listMyRegisters(from: String? = null, to: String? = null): List<MyRegisterItemDto>
    suspend fun getRegister(sessionId: String): RegisterViewDto
    suspend fun checkIn(scanId: String, sessionId: String, code: String): CheckInResultDto
    suspend fun entranceCheckIn(scanId: String, code: String, sessionId: String? = null): CheckInResultDto
    suspend fun scanCapabilities(): ScanCapabilitiesDto
    suspend fun recentScans(entrance: Boolean, sessionId: String? = null): RecentScansDto
    suspend fun getMyAttendanceCard(): AttendanceCardDto
    suspend fun syncRegister(sessionId: String, request: SyncRequestDto): SyncResultDto
    suspend fun correctRegister(sessionId: String, request: CorrectionRequestDto): CorrectionResultDto

    // US4: Office follow-up
    suspend fun listOutstandingRegisters(from: String? = null, to: String? = null): OutstandingPageDto
    suspend fun remindRegisterTeacher(sessionId: String)

    /** 046: a queue list, its print and its bulk actions. Fakes that show no list leave them. */
    override suspend fun page(path: String, query: List<Pair<String, String>>): JSONObject = error("no queue list")
    override suspend fun print(path: String, body: JSONObject): ByteArray = error("no queue list")
    override suspend fun act(path: String, body: JSONObject): Unit = error("no queue list")
    suspend fun getRegisterHistory(sessionId: String): List<CorrectionItemDto>
    suspend fun getStudentAttendance(studentId: String, from: String? = null, to: String? = null): StudentAttendanceDto

    // US5: Release & family
    suspend fun listAwaitingRelease(): List<AwaitingReleaseItemDto>
    suspend fun releaseRegister(sessionId: String): RegisterSummaryDto
    suspend fun getChildAttendance(studentId: String, from: String? = null, to: String? = null): FamilyAttendanceDto
    suspend fun getMyAttendance(from: String? = null, to: String? = null): FamilyAttendanceDto

    // US6: Absent pupils & calls
    suspend fun listAbsentPupils(date: String? = null, groupId: String? = null): List<AbsentPupilItemDto>
    suspend fun listContactAttempts(studentId: String): ContactOptionsDto
    suspend fun startContactAttempt(
        studentId: String,
        clientId: String,
        guardianId: String,
        purpose: String,
        attendanceMarkId: String? = null,
        outcome: String? = null,
        note: String? = null,
        presenceRequestId: String? = null,
    ): ContactAttemptStartedDto
    suspend fun recordContactOutcome(attemptId: String, outcome: String, note: String? = null): ContactAttemptDto
}

/**
 * Stdlib [HttpURLConnection] + `org.json` client for 004 endpoints.
 * Zero extra Gradle dependencies (matches [HttpSchedulingApi]). A request that gets no usable
 * answer (offline, timeout, a page that is not JSON) fails as a [ProblemException] with a
 * [TransportFailure] code (015 FR-030, FR-039), never as a raw I/O exception.
 */
class HttpAttendanceApi(
    private val baseUrl: String,
    private val membershipId: String,
    private val bearerToken: String,
    private val language: () -> String? = { null },
) : AttendanceApi {

    private suspend fun request(method: String, path: String, body: JSONObject? = null): JSONObject? =
        withContext(Dispatchers.IO) {
            val text = exchange(method, path, body)
            if (text.isBlank()) null else parseBody { JSONObject(text) }
        }

    private suspend fun requestArray(path: String): JSONArray = withContext(Dispatchers.IO) {
        val text = exchange("GET", path, null)
        if (text.isBlank()) JSONArray() else parseBody { JSONArray(text) }
    }

    /** One HTTP exchange; returns the 2xx body or throws the server's problem or a transport failure. */
    private fun exchange(method: String, path: String, body: JSONObject?): String =
        exchange(method, path, body) { requireJsonBody(it.bufferedReader(Charsets.UTF_8).readText()) }

    private fun <T> exchange(method: String, path: String, body: JSONObject?, read: (java.io.InputStream) -> T): T = translatingTransport {
        val url = URL("${baseUrl.trimEnd('/')}/api/v1/m/$membershipId$path")
        val conn = (url.openConnection() as HttpURLConnection).apply {
            requestMethod = method
            connectTimeout = CONNECT_TIMEOUT_MS
            readTimeout = READ_TIMEOUT_MS
            setRequestProperty("Authorization", "Bearer $bearerToken")
            setRequestProperty("Accept", "application/json")
            language()?.takeIf { it.isNotBlank() }?.let { setRequestProperty("Accept-Language", it) }
            if (body != null) {
                doOutput = true
                setRequestProperty("Content-Type", "application/json")
            }
        }
        try {
            if (body != null) conn.outputStream.use { it.write(body.toString().toByteArray(Charsets.UTF_8)) }
            val status = conn.responseCode
            com.manbitna.api.DataRevision.record(method, status)
            if (status !in 200..299) {
                throw ProblemException(parseProblem(status, conn.errorStream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()))
            }
            conn.inputStream.use(read)
        } finally {
            conn.disconnect()
        }
    }

    /** A 2xx body that does not parse is an unrecognised answer, not a crash. */
    private inline fun <T> parseBody(parse: () -> T): T = try {
        parse()
    } catch (_: JSONException) {
        throw ProblemException(TransportFailure.Unrecognized.problem())
    }

    private fun parseProblem(status: Int, text: String): ApiProblem {
        val obj = runCatching { JSONObject(text) }.getOrNull()
        val errs = buildMap {
            val eo = obj?.optJSONObject("errors")
            if (eo != null) {
                val keys = eo.keys()
                while (keys.hasNext()) {
                    val k = keys.next()
                    put(k, eo.optString(k))
                }
            }
        }
        return ApiProblem(
            status = status,
            code = obj?.optString("code", "http_$status") ?: "http_$status",
            title = obj?.optString("title", "") ?: "",
            errors = errs,
            missing = obj?.optJSONArray("missing")?.let { a ->
                runCatching { List(a.length()) { a.getString(it) } }.getOrNull()
            }.orEmpty(),
            roster = obj?.optJSONArray("roster")?.let { a ->
                runCatching { List(a.length()) { parseRosterEntry(a.getJSONObject(it)) } }.getOrNull()
            }.orEmpty(),
        )
    }

    private fun q(vararg pairs: Pair<String, String?>): String {
        val parts = pairs.mapNotNull { (k, v) -> v?.takeIf { it.isNotBlank() }?.let { "$k=${URLEncoder.encode(it, "UTF-8")}" } }
        return if (parts.isEmpty()) "" else "?${parts.joinToString("&")}"
    }

    private fun optStr(o: JSONObject, k: String): String? = if (o.isNull(k)) null else o.optString(k).takeIf { it.isNotEmpty() }

    private fun parseSessionRef(o: JSONObject): AttendanceSessionRef {
        val g = o.getJSONObject("group")
        val rm = o.optJSONObject("room")?.let { RoomRef(it.getString("id"), it.getString("name")) }
        return AttendanceSessionRef(
            id = o.getString("id"),
            group = GroupRef(g.getString("id"), g.getString("label")),
            sessionDate = o.getString("session_date"),
            startTime = o.getString("start_time"),
            endTime = o.getString("end_time"),
            room = rm,
            status = o.optString("status", "scheduled"),
            extraSession = o.optJSONObject("extra_session")?.let(::parseExtraSessionInfo),
        )
    }

    private fun parseDecision(o: JSONObject): CoverDecisionDto {
        val sub = o.optJSONObject("substitute")?.let {
            val flags = it.optJSONArray("override_flags")?.let { a -> List(a.length()) { i -> a.getString(i) } } ?: emptyList()
            SubstituteDto(it.getString("staff_id"), it.getString("name"), flags, optStr(it, "override_reason"), it.optBoolean("invited"))
        }
        return CoverDecisionDto(
            id = o.getString("id"),
            sessionId = o.getString("session_id"),
            absenceId = o.getString("absence_id"),
            kind = o.getString("kind"),
            note = optStr(o, "note"),
            changeReason = optStr(o, "change_reason"),
            late = o.optBoolean("late"),
            decidedBy = o.getString("decided_by"),
            decidedAt = o.getString("decided_at"),
            substitute = sub,
            supersededAt = optStr(o, "superseded_at"),
            endCause = optStr(o, "end_cause"),
        )
    }

    private fun parseDeskItem(o: JSONObject): DeskItemDto {
        val at = o.getJSONObject("absent_teacher")
        return DeskItemDto(
            session = parseSessionRef(o.getJSONObject("session")),
            absenceId = o.getString("absence_id"),
            absenceStatus = o.getString("absence_status"),
            absentTeacher = StaffRef(at.getString("id"), at.getString("name")),
            state = o.getString("state"),
            decision = o.optJSONObject("decision")?.let(::parseDecision),
        )
    }

    private fun parseAbsence(o: JSONObject): AbsenceDto {
        val st = o.getJSONObject("staff")
        val aff = o.optJSONArray("affected_sessions")?.let { a -> List(a.length()) { parseDeskItem(a.getJSONObject(it)) } } ?: emptyList()
        return AbsenceDto(
            id = o.getString("id"),
            staff = StaffRef(st.getString("id"), st.getString("name")),
            startsAt = o.getString("starts_at"),
            endsAt = o.getString("ends_at"),
            reason = optStr(o, "reason"),
            status = o.getString("status"),
            reportedBy = o.getString("reported_by"),
            reportedAt = o.getString("reported_at"),
            onBehalf = o.optBoolean("on_behalf"),
            enteredAfterStart = o.optBoolean("entered_after_start"),
            lateReason = optStr(o, "late_reason"),
            confirmedBy = optStr(o, "confirmed_by"),
            confirmedAt = optStr(o, "confirmed_at"),
            withdrawnReason = optStr(o, "withdrawn_reason"),
            replacesAbsenceId = optStr(o, "replaces_absence_id"),
            affectedSessions = aff,
        )
    }

    private fun parseLabels(o: JSONObject): MarkLabelsDto = MarkLabelsDto(
        present = o.optString("present", ""),
        absent = o.optString("absent", ""),
        late = o.optString("late", ""),
        excused = o.optString("excused", ""),
    )

    private fun parseRosterEntry(o: JSONObject): RosterEntryDto = RosterEntryDto(
        studentId = o.getString("student_id"),
        name = o.getString("name"),
        mark = optStr(o, "mark"),
        submittedMark = optStr(o, "submitted_mark"),
        corrected = o.optBoolean("corrected"),
        markedAt = optStr(o, "marked_at"),
        source = optStr(o, "source"),
        activity = o.optBoolean("activity"),
        announced = o.optBoolean("announced"),
    )

    private fun parseRegisterSummary(o: JSONObject): RegisterSummaryDto = RegisterSummaryDto(
        sessionId = o.getString("session_id"),
        status = o.getString("status"),
        revision = o.getInt("revision"),
        submittedAt = optStr(o, "submitted_at"),
        releasedAt = optStr(o, "released_at"),
    )

    override suspend fun listAbsences(status: String?, staffId: String?): List<AbsenceDto> {
        val o = request("GET", "/absences${q("status" to status, "staff_id" to staffId)}")!!
        val arr = o.getJSONArray("items")
        return List(arr.length()) { parseAbsence(arr.getJSONObject(it)) }
    }

    override suspend fun getAbsence(absenceId: String): AbsenceDto = parseAbsence(request("GET", "/absences/$absenceId")!!)

    override suspend fun reportAbsence(staffId: String?, startsAt: String, endsAt: String, reason: String?, lateReason: String?): AbsenceDto {
        val body = JSONObject().apply {
            if (!staffId.isNullOrBlank()) put("staff_id", staffId)
            put("starts_at", startsAt)
            put("ends_at", endsAt)
            if (!reason.isNullOrBlank()) put("reason", reason)
            if (!lateReason.isNullOrBlank()) put("late_reason", lateReason)
        }
        return parseAbsence(request("POST", "/absences", body)!!)
    }

    override suspend fun updateAbsence(absenceId: String, startsAt: String?, endsAt: String?, reason: String?): AbsenceDto {
        val body = JSONObject().apply {
            if (startsAt != null) put("starts_at", startsAt)
            if (endsAt != null) put("ends_at", endsAt)
            // Blank removes it.
            if (reason != null) put("reason", reason.ifBlank { JSONObject.NULL })
        }
        return parseAbsence(request("PATCH", "/absences/$absenceId", body)!!)
    }

    override suspend fun confirmAbsence(absenceId: String): AbsenceDto = parseAbsence(request("POST", "/absences/$absenceId/confirm", JSONObject())!!)

    override suspend fun withdrawAbsence(absenceId: String, reason: String): AbsenceDto =
        parseAbsence(request("POST", "/absences/$absenceId/withdraw", JSONObject().put("reason", reason))!!)

    override suspend fun amendAbsence(absenceId: String, startsAt: String, endsAt: String, reason: String?, changeReason: String): AbsenceDto {
        val body = JSONObject().put("starts_at", startsAt).put("ends_at", endsAt).put("change_reason", changeReason)
        if (!reason.isNullOrBlank()) body.put("reason", reason)
        return parseAbsence(request("POST", "/absences/$absenceId/amend", body)!!)
    }

    override suspend fun getAttendanceSettings(): AttendanceSettingsDto = parseSettings(request("GET", "/admin/attendance-settings")!!)

    override suspend fun updateAttendanceSettings(update: AttendanceSettingsUpdate): AttendanceSettingsDto {
        val body = JSONObject().apply {
            update.releasePolicy?.let { put("release_policy", it) }
            update.correctionWindowTeachingDays?.let { put("correction_window_teaching_days", it) }
            update.dailyCutoffTime?.let { put("daily_cutoff_time", it) }
            update.sessionGraceMinutes?.let { put("session_grace_minutes", it) }
            update.excuseConversionRoles?.let { put("excuse_conversion_roles", JSONArray(it)) }
            update.markLabels?.let { put("mark_labels", JSONObject(it)) }
            update.selfCheckIn?.let { put("self_check_in", it) }
            update.arrivalNotifications?.let { put("arrival_notifications", it) }
            update.checkInLeadMinutes?.let { put("check_in_lead_minutes", it) }
            if (update.updateCoordinator) {
                put("cover_coordinator_membership_id", update.coverCoordinatorMembershipId ?: JSONObject.NULL)
                update.coordinatorChangeReason?.let { put("coordinator_change_reason", it) }
            }
        }
        return parseSettings(request("PUT", "/admin/attendance-settings", body)!!)
    }

    private fun parseSettings(o: JSONObject): AttendanceSettingsDto {
        val roles = o.getJSONArray("excuse_conversion_roles").let { a -> List(a.length()) { a.getString(it) } }
        val coord = o.optJSONObject("cover_coordinator")?.let {
            CoordinatorRef(it.getString("membership_id"), it.getString("person_name"), it.getString("starts_on"))
        }
        return AttendanceSettingsDto(
            attendanceMode = o.getString("attendance_mode"),
            releasePolicy = o.getString("release_policy"),
            correctionWindowTeachingDays = o.getInt("correction_window_teaching_days"),
            dailyCutoffTime = o.getString("daily_cutoff_time"),
            sessionGraceMinutes = o.getInt("session_grace_minutes"),
            excuseConversionRoles = roles,
            markLabels = o.optJSONObject("mark_labels")?.let(::parseLabels),
            coverCoordinator = coord,
            selfCheckIn = o.getBoolean("self_check_in"),
            arrivalNotifications = o.getBoolean("arrival_notifications"),
            checkInLeadMinutes = o.getInt("check_in_lead_minutes"),
        )
    }

    override suspend fun getAttendanceToday(): AttendanceTodayDto {
        val o = request("GET", "/attendance/today")!!
        val dp = o.optJSONArray("desk_preview")?.let { a -> List(a.length()) { parseDeskItem(a.getJSONObject(it)) } } ?: emptyList()
        return AttendanceTodayDto(
            date = o.getString("date"),
            pendingConfirmation = o.getInt("pending_confirmation"),
            pending = o.getInt("pending"),
            uncoveredDecided = o.getInt("uncovered_decided"),
            registersExpected = o.getInt("registers_expected"),
            registersSubmitted = o.getInt("registers_submitted"),
            registersOutstanding = o.getInt("registers_outstanding"),
            deskPreview = dp,
        )
    }

    override suspend fun getCoverDesk(date: String?): List<DeskItemDto> {
        val o = request("GET", "/cover/desk${q("date" to date)}")!!
        val arr = o.getJSONArray("items")
        return List(arr.length()) { parseDeskItem(arr.getJSONObject(it)) }
    }

    private fun parseCandidate(o: JSONObject): CandidateDto = CandidateDto(
        staffId = o.getString("staff_id"),
        name = o.getString("name"),
        kind = o.getString("kind"),
        hasAccount = o.getBoolean("has_account"),
        teaching = o.optBoolean("teaching", true),
        overrideFlags = o.optJSONArray("override_flags")?.let { a -> List(a.length()) { a.getString(it) } } ?: emptyList(),
        blockedReasons = o.optJSONArray("blocked_reasons")?.let { a -> List(a.length()) { a.getString(it) } } ?: emptyList(),
    )

    override suspend fun getCoverOptions(sessionId: String): CoverOptionsDto {
        val o = request("GET", "/sessions/$sessionId/cover-options")!!
        val arr = { k: String -> o.getJSONArray(k).let { a -> List(a.length()) { parseCandidate(a.getJSONObject(it)) } } }
        return CoverOptionsDto(
            parseSessionRef(o.getJSONObject("session")), arr("free"), arr("override"), arr("blocked"),
            absenceStatus = o.optJSONObject("absence")?.getString("status"),
            changeReasonRequired = o.optBoolean("change_reason_required"),
            canCancel = o.optBoolean("can_cancel"),
        )
    }

    override suspend fun decideCover(sessionId: String, request: CoverDecisionRequestDto): CoverDecisionDto {
        val body = JSONObject().apply {
            put("absence_id", request.absenceId)
            put("expected_decision_id", request.expectedDecisionId ?: JSONObject.NULL)
            put("kind", request.kind)
            request.substituteStaffId?.let { put("substitute_staff_id", it) }
            request.overrideReason?.let { put("override_reason", it) }
            request.note?.let { put("note", it) }
            request.changeReason?.let { put("change_reason", it) }
            request.inviteEmail?.let { put("invite_email", it) }
            if (request.allowAnnouncements) put("allow_announcements", true)
        }
        return parseDecision(request("PUT", "/sessions/$sessionId/cover", body)!!)
    }

    override suspend fun getCoverHistory(sessionId: String): List<CoverDecisionDto> {
        val arr = requestArray("/sessions/$sessionId/cover")
        return List(arr.length()) { parseDecision(arr.getJSONObject(it)) }
    }

    override suspend fun listMyRegisters(from: String?, to: String?): List<MyRegisterItemDto> {
        val o = request("GET", "/registers/mine${q("from" to from, "to" to to)}")!!
        val arr = o.getJSONArray("items")
        return List(arr.length()) {
            val item = arr.getJSONObject(it)
            MyRegisterItemDto(
                session = parseSessionRef(item.getJSONObject("session")),
                scope = item.getString("scope"),
                status = item.getString("status"),
                dueAt = item.getString("due_at"),
                cover = item.getBoolean("cover"),
                rosterSize = item.getInt("roster_size"),
                canWrite = item.getBoolean("can_write"),
                view = optStr(item, "view"),
            )
        }
    }

    override suspend fun checkIn(scanId: String, sessionId: String, code: String): CheckInResultDto {
        val input = JSONObject().put("scan_id", scanId).put("session_id", sessionId).put("code", code)
        val result = request("POST", "/check-ins", input)!!
        return parseScan(result)
    }

    override suspend fun entranceCheckIn(scanId: String, code: String, sessionId: String?): CheckInResultDto {
        val input = JSONObject().put("scan_id", scanId).put("code", code).apply { sessionId?.let { put("session_id", it) } }
        return parseScan(request("POST", "/check-ins/entrance", input)!!)
    }

    override suspend fun scanCapabilities(): ScanCapabilitiesDto {
        val o = request("GET", "/me/scan-capabilities")!!
        return ScanCapabilitiesDto(o.optBoolean("entrance"), o.optBoolean("session_scope"), o.optBoolean("scan_enabled", true))
    }

    override suspend fun recentScans(entrance: Boolean, sessionId: String?): RecentScansDto {
        val scope = if (entrance) "scope=entrance" else "scope=register&session_id=$sessionId"
        val o = request("GET", "/check-ins/recent?$scope&limit=20")!!
        val items = o.optJSONArray("items")
        return RecentScansDto(
            o.optInt("count"),
            List(items?.length() ?: 0) {
                val r = items!!.getJSONObject(it)
                RecentScanDto(r.getString("student_name"), optStr(r, "group"), optStr(r, "operator"), r.getString("at"), optStr(r, "session_id"))
            },
        )
    }

    private fun parseScan(o: JSONObject): CheckInResultDto {
        val choices = o.optJSONArray("choices")
        return CheckInResultDto(
            o.getString("outcome"),
            optStr(o, "student_name"),
            o.optJSONObject("target")?.let { ScanTargetDto(it.getString("session_id"), it.getString("group"), optStr(it, "room"), it.getString("starts_at"), it.getString("ends_at")) },
            List(choices?.length() ?: 0) {
                val c = choices!!.getJSONObject(it)
                ScanChoiceDto(c.getString("session_id"), c.getString("group"), optStr(c, "teacher"), optStr(c, "room"), c.getString("starts_at"), c.getString("ends_at"))
            },
        )
    }

    override suspend fun getMyAttendanceCard(): AttendanceCardDto {
        val result = request("GET", "/me/attendance-card")!!
        return AttendanceCardDto(
            result.getString("school_name"),
            result.getString("student_name"),
            result.getJSONArray("qr_rows").strings(),
            optStr(result, "photo"),
        )
    }

    override suspend fun getRegister(sessionId: String): RegisterViewDto {
        val o = request("GET", "/sessions/$sessionId/register")!!
        val tor = o.getJSONObject("teacher_of_record")
        val can = o.getJSONObject("can")
        val roster = o.getJSONArray("roster").let { a -> List(a.length()) { parseRosterEntry(a.getJSONObject(it)) } }
        return RegisterViewDto(
            session = parseSessionRef(o.getJSONObject("session")),
            scope = o.getString("scope"),
            status = o.getString("status"),
            revision = o.getInt("revision"),
            dueAt = o.getString("due_at"),
            overdue = o.optBoolean("overdue"),
            teacherOfRecord = TeacherOfRecordDto(tor.getString("staff_id"), tor.getString("name"), tor.getString("source")),
            labels = parseLabels(o.getJSONObject("labels")),
            roster = roster,
            submittedAt = optStr(o, "submitted_at"),
            releasedAt = optStr(o, "released_at"),
            correctionWindowEndsAt = o.getString("correction_window_ends_at"),
            can = RegisterCanDto(can.getBoolean("write"), can.getBoolean("submit"), can.getBoolean("correct"), can.getBoolean("release"), can.getBoolean("submit_late"), can.optBoolean("excuse")),
            serverTime = o.getString("server_time"),
            canScanCards = o.optBoolean("can_scan_cards"),
            arrivalAlertUntil = optStr(o, "arrival_alert_until"),
        )
    }

    override suspend fun syncRegister(sessionId: String, request: SyncRequestDto): SyncResultDto {
        val ops = JSONArray().apply {
            request.ops.forEach { op ->
                put(JSONObject().put("op_id", op.opId).put("student_id", op.studentId).put("mark", op.mark ?: JSONObject.NULL).put("marked_at", op.markedAt).put("from_mark", op.fromMark ?: JSONObject.NULL))
            }
        }
        val body = JSONObject().put("batch_id", request.batchId).put("ops", ops).apply {
            request.baseRevision?.let { put("base_revision", it) }
            request.submit?.let { s ->
                put("submit", JSONObject().put("submitted_at", s.submittedAt).put("student_ids", JSONArray(s.studentIds)).apply {
                    s.lateReason?.let { put("late_reason", it) }
                })
            }
        }
        val o = request("POST", "/sessions/$sessionId/register/sync", body)!!
        return SyncResultDto(
            register = parseRegisterSummary(o.getJSONObject("register")),
            applied = o.getJSONArray("applied").let { a -> List(a.length()) { a.getString(it) } },
            rejected = o.optJSONArray("rejected")?.let { a -> List(a.length()) { val r = a.getJSONObject(it); SyncRejectedDto(r.getString("op_id"), r.getString("student_id"), r.getString("reason")) } } ?: emptyList(),
            conflicts = o.optJSONArray("conflicts")?.let { a -> List(a.length()) { val c = a.getJSONObject(it); SyncConflictDto(c.getString("student_id"), optStr(c, "server_mark"), optStr(c, "set_by_name"), c.getString("set_at")) } } ?: emptyList(),
            roster = o.optJSONArray("roster")?.let { a -> List(a.length()) { parseRosterEntry(a.getJSONObject(it)) } },
            receivedAt = o.getString("received_at"),
            replayed = o.optBoolean("replayed"),
        )
    }

    override suspend fun correctRegister(sessionId: String, request: CorrectionRequestDto): CorrectionResultDto {
        val arr = JSONArray().apply {
            request.corrections.forEach { c ->
                put(JSONObject().put("op_id", c.opId).put("student_id", c.studentId).put("from_mark", c.fromMark ?: JSONObject.NULL).put("to_mark", c.toMark).put("reason", c.reason).put("marked_at", c.markedAt))
            }
        }
        val o = request("POST", "/sessions/$sessionId/register/corrections", JSONObject().put("batch_id", request.batchId).put("corrections", arr))!!
        return CorrectionResultDto(
            register = parseRegisterSummary(o.getJSONObject("register")),
            applied = o.getJSONArray("applied").let { a -> List(a.length()) { val x = a.getJSONObject(it); CorrectionAppliedDto(x.getString("op_id"), x.getString("correction_id"), x.getString("effective_mark")) } },
            rejected = o.getJSONArray("rejected").let { a -> List(a.length()) { val x = a.getJSONObject(it); CorrectionRejectedDto(x.getString("op_id"), x.getString("reason"), optStr(x, "current_mark")) } },
            receivedAt = o.getString("received_at"),
            replayed = o.optBoolean("replayed"),
        )
    }

    override suspend fun listOutstandingRegisters(from: String?, to: String?): OutstandingPageDto {
        val o = request("GET", "/registers/outstanding${q("from" to from, "to" to to)}")!!
        val items = o.getJSONArray("items").let { a ->
            List(a.length()) {
                val x = a.getJSONObject(it)
                val t = x.getJSONObject("teacher")
                OutstandingItemDto(parseSessionRef(x.getJSONObject("session")), x.getString("scope"), x.getString("status"), x.getString("due_at"), x.getBoolean("overdue"), optStr(t, "id")?.let { StaffRef(it, t.optString("name")) }, x.getBoolean("cover"), optStr(x, "last_reminded_at"))
            }
        }
        val tot = o.getJSONObject("totals")
        return OutstandingPageDto(items, OutstandingTotalsDto(tot.getInt("expected"), tot.getInt("submitted_on_time")))
    }

    override suspend fun remindRegisterTeacher(sessionId: String) {
        request("POST", "/sessions/$sessionId/register/remind", JSONObject())
    }

    override suspend fun page(path: String, query: List<Pair<String, String>>): JSONObject =
        request("GET", "$path?" + query.joinToString("&") { (k, v) -> "$k=${java.net.URLEncoder.encode(v, "UTF-8")}" })!!

    override suspend fun print(path: String, body: JSONObject): ByteArray = withContext(Dispatchers.IO) {
        exchange("POST", path, body) { it.readBytes() }
    }

    override suspend fun act(path: String, body: JSONObject) {
        request("POST", path, body)
    }

    private fun parseCorrectionItem(o: JSONObject): CorrectionItemDto {
        val st = o.getJSONObject("student")
        return CorrectionItemDto(
            correctionId = o.getString("correction_id"),
            student = StudentRef(st.getString("id"), st.getString("name")),
            submittedMark = optStr(o, "submitted_mark"),
            fromMark = optStr(o, "from_mark"),
            toMark = o.getString("to_mark"),
            reason = o.getString("reason"),
            correctedBy = o.getString("corrected_by"),
            correctedAt = o.getString("corrected_at"),
        )
    }

    override suspend fun getRegisterHistory(sessionId: String): List<CorrectionItemDto> {
        val arr = requestArray("/sessions/$sessionId/register/history")
        return List(arr.length()) { parseCorrectionItem(arr.getJSONObject(it)) }
    }

    override suspend fun getStudentAttendance(studentId: String, from: String?, to: String?): StudentAttendanceDto {
        val o = request("GET", "/students/$studentId/attendance${q("from" to from, "to" to to)}")!!
        val st = o.getJSONObject("student")
        val entries = o.getJSONArray("entries").let { a ->
            List(a.length()) {
                val e = a.getJSONObject(it)
                val g = e.getJSONObject("group")
                val corrs = e.optJSONArray("corrections")?.let { ca -> List(ca.length()) { i -> parseCorrectionItem(ca.getJSONObject(i)) } } ?: emptyList()
                StudentAttendanceEntryDto(e.getString("register_date"), e.getString("scope"), GroupRef(g.getString("id"), g.getString("label")), e.getString("mark"), e.optString("submitted_mark", e.getString("mark")), e.getBoolean("corrected"), optStr(e, "released_at"), corrs)
            }
        }
        return StudentAttendanceDto(StudentRef(st.getString("id"), st.getString("name")), entries)
    }

    override suspend fun listAwaitingRelease(): List<AwaitingReleaseItemDto> {
        val arr = requestArray("/registers/awaiting-release")
        return List(arr.length()) {
            val x = arr.getJSONObject(it)
            val c = x.getJSONObject("counts")
            AwaitingReleaseItemDto(parseSessionRef(x.getJSONObject("session")), x.getString("scope"), x.getString("submitted_at"), c.getInt("present"), c.getInt("absent"), c.getInt("late"), c.getInt("excused"))
        }
    }

    override suspend fun releaseRegister(sessionId: String): RegisterSummaryDto =
        parseRegisterSummary(request("POST", "/sessions/$sessionId/register/release", JSONObject())!!)

    private fun parseFamilyAttendance(o: JSONObject): FamilyAttendanceDto {
        val st = o.getJSONObject("student")
        val entries = o.getJSONArray("entries").let { a ->
            List(a.length()) {
                val e = a.getJSONObject(it)
                FamilyEntryDto(e.getString("register_date"), e.getString("scope"), e.getString("group_label"), optStr(e, "start_time"), optStr(e, "end_time"), e.getString("mark"), e.getBoolean("corrected"))
            }
        }
        return FamilyAttendanceDto(StudentRef(st.getString("id"), st.getString("name")), parseLabels(o.getJSONObject("labels")), entries)
    }

    override suspend fun getChildAttendance(studentId: String, from: String?, to: String?): FamilyAttendanceDto =
        parseFamilyAttendance(request("GET", "/children/$studentId/attendance${q("from" to from, "to" to to)}")!!)

    override suspend fun getMyAttendance(from: String?, to: String?): FamilyAttendanceDto =
        parseFamilyAttendance(request("GET", "/me/attendance${q("from" to from, "to" to to)}")!!)

    override suspend fun listAbsentPupils(date: String?, groupId: String?): List<AbsentPupilItemDto> {
        val o = request("GET", "/attendance/absent-pupils${q("date" to date, "group_id" to groupId)}")!!
        return o.getJSONArray("items").let { a ->
            List(a.length()) {
                val x = a.getJSONObject(it)
                val st = x.getJSONObject("student")
                val g = x.getJSONObject("group")
                val c = x.getJSONObject("contact")
                AbsentPupilItemDto(StudentRef(st.getString("id"), st.getString("name")), GroupRef(g.getString("id"), g.getString("label")), parseSessionRef(x.getJSONObject("session")), x.getString("mark"), x.getString("mark_id"), c.getInt("attempts"), optStr(c, "last_attempt_at"), optStr(c, "last_outcome"))
            }
        }
    }

    private fun parseContactAttempt(o: JSONObject): ContactAttemptDto = ContactAttemptDto(
        id = o.getString("id"),
        studentId = o.getString("student_id"),
        guardianId = o.getString("guardian_id"),
        attendanceMarkId = optStr(o, "attendance_mark_id"),
        purpose = o.getString("purpose"),
        startedBy = o.getString("started_by"),
        startedAt = o.getString("started_at"),
        outcome = optStr(o, "outcome"),
        outcomeAt = optStr(o, "outcome_at"),
        note = optStr(o, "note"),
    )

    override suspend fun listContactAttempts(studentId: String): ContactOptionsDto {
        val o = request("GET", "/students/$studentId/contact-attempts")!!
        val gs = o.getJSONArray("guardians").let { a ->
            List(a.length()) { val g = a.getJSONObject(it); GuardianCallOptionDto(g.getString("guardian_id"), g.getString("guardian_name"), g.getString("relationship"), g.getInt("priority"), g.getBoolean("number_verified")) }
        }
        val atts = o.getJSONArray("attempts").let { a -> List(a.length()) { parseContactAttempt(a.getJSONObject(it)) } }
        return ContactOptionsDto(gs, atts)
    }

    override suspend fun startContactAttempt(studentId: String, clientId: String, guardianId: String, purpose: String, attendanceMarkId: String?, outcome: String?, note: String?, presenceRequestId: String?): ContactAttemptStartedDto {
        val body = JSONObject().put("client_id", clientId).put("guardian_id", guardianId).put("purpose", purpose).apply {
            attendanceMarkId?.let { put("attendance_mark_id", it) }
            outcome?.let { put("outcome", it) }
            note?.let { put("note", it) }
            presenceRequestId?.let { put("presence_request_id", it) }
        }
        val o = request("POST", "/students/$studentId/contact-attempts", body)!!
        return ContactAttemptStartedDto(parseContactAttempt(o.getJSONObject("attempt")), optStr(o, "tel"))
    }

    override suspend fun recordContactOutcome(attemptId: String, outcome: String, note: String?): ContactAttemptDto {
        val body = JSONObject().put("outcome", outcome).apply { note?.let { put("note", it) } }
        return parseContactAttempt(request("POST", "/contact-attempts/$attemptId/outcome", body)!!)
    }
}
