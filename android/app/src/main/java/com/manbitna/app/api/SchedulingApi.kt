package com.manbitna.app.api

import com.manbitna.api.students.Relationship
import com.manbitna.api.students.StudentStatus
import com.manbitna.app.home.DataPage
import com.manbitna.app.home.dataPage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import com.manbitna.app.home.dataPage
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * Contract interface for all feature 003 endpoints (`/api/v1/m/{membershipId}/...`).
 * ViewModels depend only on this interface; server errors throw [ProblemException].
 */
interface SchedulingApi : com.manbitna.app.followup.QueueSource {
    /** 046: a data view, its print and its row actions. Fakes that show no list leave them. */
    override suspend fun page(path: String, query: List<Pair<String, String>>): JSONObject = error("no list")
    override suspend fun print(path: String, body: JSONObject): ByteArray = error("no list")
    override suspend fun act(path: String, body: JSONObject): Unit = error("no list")

    // 066: the week the office can change. Fakes that show no lessons leave them.
    suspend fun getTimetableWeek(week: String?, subject: String, subjectId: String?, regular: Boolean? = null): TimetableWeek = error("no week")
    suspend fun getLessonOptions(sessionId: String, week: String): LessonOptions = error("no week")
    suspend fun previewTimetableChange(change: LessonChange): ChangePreview = error("no week")
    suspend fun applyTimetableChange(change: ConfirmChange): TimetableChange = error("no week")
    suspend fun listTimetableChanges(): List<TimetableChange> = error("no week")
    suspend fun undoTimetableChange(changeId: String, clientId: String): TimetableChange = error("no week")

    suspend fun listFamilyChangeCards(): List<FamilyCard> = error("no cards")
    /** «فهمت», for the items the card showed. */
    suspend fun dismissFamilyChangeCard(card: FamilyCard): Unit = error("no cards")

    // US1: Calendar
    suspend fun listAcademicYears(): List<AcademicYear>
    suspend fun createAcademicYear(label: String, startsOn: String, endsOn: String): AcademicYear
    suspend fun createTerm(yearId: String, label: String, startsOn: String, endsOn: String): Term
    suspend fun listProgrammes(includeDisabled: Boolean = true): List<Programme>
    suspend fun createProgramme(name: String, teachingDays: List<Int>?): Programme
    suspend fun updateProgramme(id: String, name: String?, teachingDays: List<Int>?, enabled: Boolean?): Programme
    suspend fun listRooms(includeArchived: Boolean = false): List<Room>
    suspend fun createRoom(name: String, campusId: String? = null): Room
    suspend fun archiveRoom(id: String): Room
    suspend fun listCalendarExceptions(status: String? = null): List<CalendarException>
    suspend fun draftCalendarException(kind: String, label: String, startsOn: String, endsOn: String, programmeId: String?): CalendarException
    suspend fun withdrawCalendarException(id: String, reason: String): CalendarException

    // US2: Staff
    suspend fun listStaff(q: String? = null, kind: String? = null, directory: StaffDirectory? = null): List<StaffSummary>
    /** The staff list of the data view (046): `directory`, `view`, `q`, `kind`, `on`, `sort`, `cursor`. */
    suspend fun staffPage(query: Map<String, String>): com.manbitna.app.home.DataPage<StaffSummary> =
        com.manbitna.app.home.DataPage(emptyList())
    suspend fun getStaff(id: String): StaffDetail
    suspend fun getMyStaff(): StaffDetail
    suspend fun updateStaffPhoto(id: String, photo: String?) { error("Unavailable") }
    /** 048 FR-006: `starts_on` only while it is ahead (null leaves it). */
    suspend fun updateStaff(id: String, kind: String, title: String, startsOn: String?): StaffDetail = error("Unavailable")
    suspend fun findStaffPersonCandidates(query: String): List<StaffPersonCandidate> = emptyList()
    suspend fun createStaff(nameAr: String, kind: String, title: String?, startsOn: String, endsOn: String?, teaching: Boolean = false, photo: String? = null, options: StaffCreationOptions = StaffCreationOptions()): StaffDetail
    suspend fun endStaff(id: String, effectiveOn: String, reason: String): StaffEndResult
    suspend fun replaceAvailability(id: String, windows: List<AvailabilityWindow>): List<AvailabilityWindow>
    suspend fun setStaffContact(id: String, phone: String, reason: String): StaffContact

    // US3: Groups & Enrolments
    suspend fun listGroups(q: String? = null, includeArchived: Boolean = false): List<GroupSummary>

    /** The group list of the data view (046): `view`, `q`, `programme`, `year`, `sort`. */
    suspend fun groupsList(query: Map<String, String>, cursor: String?): DataPage<GroupSummary> =
        DataPage(listGroups(q = query["q"], includeArchived = false))
    suspend fun getGroup(id: String): GroupSummary
    suspend fun createGroup(programmeId: String, termId: String, label: String, capacity: Int?): GroupSummary
    suspend fun listGroupTeachers(groupId: String): List<TeachingAssignment>
    suspend fun assignTeacher(groupId: String, staffId: String, startsOn: String): TeachingAssignment
    suspend fun endAssignment(assignmentId: String, effectiveOn: String, reason: String): TeachingAssignment
    suspend fun listGroupEnrolments(groupId: String, includeEnded: Boolean = true): List<GroupEnrolment>
    suspend fun getGroupRoster(groupId: String, on: String? = null): GroupRoster

    /** The teacher's class roster as a list (046): a view, a search and results. */
    suspend fun classRoster(groupId: String, view: String, q: String): GroupRoster = throw UnsupportedOperationException()

    /** The PDF of a list (046): `path` is the list's print address. */
    suspend fun printList(path: String, body: JSONObject): ByteArray = throw UnsupportedOperationException()
    /** The office's roster as a list (046): `view`, `q` and the `on` date; the whole view at once. */
    suspend fun browseRoster(groupId: String, query: Map<String, String>): DataPage<RosterEntry> =
        DataPage(getGroupRoster(groupId, query["on"]).entries)
    /** 003 FR-010a: all or nothing; students already in the group are skipped and counted. */
    suspend fun addStudentsToGroup(groupId: String, studentIds: List<String>, startsOn: String, capacityOverrideReason: String? = null): GroupPlacement
    suspend fun endEnrolment(enrolmentId: String, effectiveOn: String, reason: String): GroupEnrolment
    suspend fun transferStudent(
        studentId: String,
        fromGroupId: String,
        toGroupId: String,
        effectiveOn: String,
        reason: String,
        capacityOverrideReason: String? = null,
    ): GroupEnrolment

    // US4: Timetables
    suspend fun listTimetables(): List<TimetableSummary>
    suspend fun getTimetable(id: String): TimetableDetail
    suspend fun createTimetable(kind: String, label: String, effectiveFrom: String, effectiveTo: String?, cloneFromId: String?): TimetableSummary
    suspend fun discardTimetable(id: String): TimetableSummary
    suspend fun withdrawTimetable(id: String, reason: String): TimetableSummary
    suspend fun addSlot(
        timetableId: String,
        groupId: String,
        weekday: Int,
        startTime: String,
        endTime: String,
        teacherId: String?,
        roomId: String?,
    ): SavedSlot
    suspend fun updateSlot(
        slotId: String,
        revision: Int,
        weekday: Int?,
        startTime: String?,
        endTime: String?,
        teacherId: String?,
        roomId: String?,
    ): SavedSlot
    suspend fun removeSlot(slotId: String, revision: Int)
    suspend fun checkTimetable(id: String): TimetableCheck
    suspend fun previewTimetablePublish(id: String, replacesId: String? = null): PublishPreview
    suspend fun publishTimetable(id: String, replacesId: String?, confirmWithdrawnOneOffs: Boolean = false): Publication
    suspend fun getPublication(id: String): Publication

    // US5: Changes
    suspend fun listSessions(from: String, to: String, groupId: String? = null): List<SessionView>
    suspend fun listSessionChanges(status: String? = null): List<SessionChange>
    suspend fun draftSessionChange(
        kind: String,
        sessionId: String?,
        reason: String,
        roomId: String? = null,
        startTime: String? = null,
        endTime: String? = null,
        teacherId: String? = null,
        groupId: String? = null,
        sessionDate: String? = null,
    ): SessionChange
    suspend fun discardSessionChange(id: String): SessionChange
    suspend fun previewChangesPublish(sessionChangeIds: List<String>, calendarExceptionIds: List<String>): ChangesPreview
    /** The teachers concerned are always told; the groups' guardians when [notifyFamilies] (003 FR-025). */
    suspend fun publishChanges(sessionChangeIds: List<String>, calendarExceptionIds: List<String>, notifyFamilies: Boolean = true): ChangesPreview

    // US6: Schedules & Today
    suspend fun getMySessions(from: String, to: String): List<SessionView>
    suspend fun getStudentSessions(studentId: String, from: String, to: String): List<SessionView>
    suspend fun getOfficeToday(date: String? = null): OfficeToday

    // 019: one subject's week (group, teacher, room or student), its days, and an open draft read as that week.
    suspend fun listSubjectSessions(subject: WeekSubject, from: String, to: String): List<SessionView>
    suspend fun getCalendarWeek(subject: WeekSubject, from: String, to: String): List<CalendarDay>
    suspend fun getTimetableProjection(timetableId: String, subject: WeekSubject, from: String, to: String): List<ProjectedSlot>

    // 039: exceptional extra sessions. Defaults keep the test stubs compiling; only the HTTP client answers.
    suspend fun checkExtraSession(input: ExtraSessionInput): CheckResult = error("Unavailable")
    /** [period] week, month or all; [filter] unseen, teachers, office, cancelled or null for every session. */
    suspend fun listExtraSessions(period: String = "week", from: String? = null, filter: String? = null): ExtraSessionList = error("Unavailable")
    suspend fun addExtraSession(input: ExtraSessionInput): ExtraSessionAdded = error("Unavailable")
    suspend fun getExtraSession(id: String): ExtraSessionDetail = error("Unavailable")
    /** Sends every field of [input] but the group (the session keeps its group); `teacher_id` only when set. */
    suspend fun editExtraSession(id: String, input: ExtraSessionInput): ExtraSession = error("Unavailable")
    suspend fun markExtraSessionSeen(id: String) { error("Unavailable") }
    suspend fun markAllExtraSessionsSeen() { error("Unavailable") }
    suspend fun listExtraSessionTypes(all: Boolean = false): List<SessionType> = error("Unavailable")
    suspend fun addExtraSessionType(label: String): SessionType = error("Unavailable")
    suspend fun changeExtraSessionType(id: String, label: String? = null, active: Boolean? = null): SessionType = error("Unavailable")
}

/**
 * Stdlib [HttpURLConnection] + `org.json` client for `/api/v1/m/{membershipId}/...`.
 * Zero extra Gradle dependencies (ponytail: swap to Ktor if streaming/caching needs grow).
 */
class HttpSchedulingApi(
    private val baseUrl: String,
    private val membershipId: String,
    private val bearerToken: String,
    private val language: () -> String? = { null },
) : SchedulingApi {

    private fun prefix(): String = "${baseUrl.trimEnd('/')}/api/v1/m/$membershipId"

    /**
     * One HTTP exchange; returns the 2xx body (JSON text) or throws the server's problem. Offline,
     * timeouts and non-JSON answers fail as a [TransportFailure] problem (015 FR-030, FR-039).
     */
    private suspend fun request(method: String, path: String, body: JSONObject? = null, pdf: Boolean = false): String =
        withContext(Dispatchers.IO) {
            translatingTransport {
                val conn = (URL("${prefix()}$path").openConnection() as HttpURLConnection).apply {
                    requestMethod = method
                    connectTimeout = CONNECT_TIMEOUT_MS
                    readTimeout = READ_TIMEOUT_MS
                    setRequestProperty("Accept", if (pdf) "application/pdf" else "application/json")
                    setRequestProperty("Authorization", "Bearer $bearerToken")
                    language()?.takeIf { it.isNotBlank() }?.let { setRequestProperty("Accept-Language", it) }
                    if (body != null) {
                        doOutput = true
                        setRequestProperty("Content-Type", "application/json")
                    }
                }
                try {
                    if (body != null) {
                        conn.outputStream.use { it.write(body.toString().toByteArray(Charsets.UTF_8)) }
                    }
                    val code = conn.responseCode
                    com.manbitna.api.DataRevision.record(method, code)
                    val stream = if (code in 200..299) conn.inputStream else conn.errorStream
                    // A PDF is bytes: Latin-1 keeps every one of them through a String.
                    val charset = if (pdf && code in 200..299) Charsets.ISO_8859_1 else Charsets.UTF_8
                    val text = stream?.bufferedReader(charset)?.use { it.readText() }.orEmpty()
                    if (code !in 200..299) {
                        throw ProblemException(parseProblem(code, text))
                    }
                    if (pdf) text else requireJsonBody(text)
                } finally {
                    conn.disconnect()
                }
            }
        }

    // ── 066 ──
    override suspend fun getTimetableWeek(week: String?, subject: String, subjectId: String?, regular: Boolean?): TimetableWeek {
        val query = listOfNotNull(
            week?.takeIf { regular != true }?.let { "week=${enc(it)}" },
            "subject=$subject",
            subjectId?.let { "subjectId=${enc(it)}" },
            if (regular == true) "regular=true" else null,
        )
        return parseTimetableWeek(JSONObject(request("GET", "/timetable/week?${query.joinToString("&")}")))
    }

    override suspend fun getLessonOptions(sessionId: String, week: String): LessonOptions =
        parseLessonOptions(JSONObject(request("GET", "/timetable/lessons/$sessionId/options?week=${enc(week)}")))

    override suspend fun previewTimetableChange(change: LessonChange): ChangePreview =
        parseChangePreview(JSONObject(request("POST", "/timetable/changes/preview", lessonChangeJson(change))))

    override suspend fun applyTimetableChange(change: ConfirmChange): TimetableChange =
        parseTimetableChange(JSONObject(request("POST", "/timetable/changes", confirmChangeJson(change))))

    // Only the first page: the lessons that have not started are few.
    override suspend fun listTimetableChanges(): List<TimetableChange> =
        JSONObject(request("GET", "/timetable/changes")).getJSONArray("items").mapObjects(::parseTimetableChange)

    override suspend fun undoTimetableChange(changeId: String, clientId: String): TimetableChange =
        parseTimetableChange(JSONObject(request("POST", "/timetable/changes/$changeId/undo", JSONObject().put("clientId", clientId))))

    override suspend fun listFamilyChangeCards(): List<FamilyCard> =
        JSONObject(request("GET", "/family/timetable-changes")).getJSONArray("cards").mapObjects(::parseFamilyCard)

    // 204: there is no body to read.
    override suspend fun dismissFamilyChangeCard(card: FamilyCard) {
        request("POST", "/family/timetable-changes/dismiss", familyDismissJson(card))
    }

    // ── US1 ──
    override suspend fun listAcademicYears(): List<AcademicYear> =
        JSONArray(request("GET", "/academic-years")).mapObjects(::parseAcademicYear)

    override suspend fun createAcademicYear(label: String, startsOn: String, endsOn: String): AcademicYear =
        parseAcademicYear(
            JSONObject(
                request(
                    "POST",
                    "/academic-years",
                    JSONObject().put("label", label).put("starts_on", startsOn).put("ends_on", endsOn),
                ),
            ),
        )

    override suspend fun createTerm(yearId: String, label: String, startsOn: String, endsOn: String): Term =
        parseTerm(
            JSONObject(
                request(
                    "POST",
                    "/academic-years/$yearId/terms",
                    JSONObject().put("label", label).put("starts_on", startsOn).put("ends_on", endsOn),
                ),
            ),
        )

    override suspend fun listProgrammes(includeDisabled: Boolean): List<Programme> =
        JSONArray(request("GET", "/programmes?include_disabled=$includeDisabled")).mapObjects(::parseProgramme)

    override suspend fun createProgramme(name: String, teachingDays: List<Int>?): Programme =
        parseProgramme(
            JSONObject(
                request(
                    "POST",
                    "/programmes",
                    JSONObject().put("name", name).apply {
                        if (teachingDays != null) put("teaching_days", JSONArray(teachingDays))
                    },
                ),
            ),
        )

    override suspend fun updateProgramme(id: String, name: String?, teachingDays: List<Int>?, enabled: Boolean?): Programme =
        parseProgramme(
            JSONObject(
                request(
                    "PATCH",
                    "/programmes/$id",
                    JSONObject().apply {
                        if (name != null) put("name", name)
                        if (teachingDays != null) put("teaching_days", JSONArray(teachingDays))
                        if (enabled != null) put("enabled", enabled)
                    },
                ),
            ),
        )

    override suspend fun listRooms(includeArchived: Boolean): List<Room> =
        JSONArray(request("GET", "/rooms?include_archived=$includeArchived")).mapObjects(::parseRoom)

    override suspend fun createRoom(name: String, campusId: String?): Room =
        parseRoom(
            JSONObject(
                request(
                    "POST",
                    "/rooms",
                    JSONObject().put("name", name).apply { if (campusId != null) put("campus_id", campusId) },
                ),
            ),
        )

    override suspend fun archiveRoom(id: String): Room =
        parseRoom(JSONObject(request("POST", "/rooms/$id/archive", JSONObject())))

    override suspend fun listCalendarExceptions(status: String?): List<CalendarException> {
        val qs = if (status.isNullOrEmpty()) "" else "?status=${enc(status)}"
        return JSONArray(request("GET", "/calendar-exceptions$qs")).mapObjects(::parseException)
    }

    override suspend fun draftCalendarException(
        kind: String,
        label: String,
        startsOn: String,
        endsOn: String,
        programmeId: String?,
    ): CalendarException = parseException(
        JSONObject(
            request(
                "POST",
                "/calendar-exceptions",
                JSONObject()
                    .put("kind", kind)
                    .put("label", label)
                    .put("starts_on", startsOn)
                    .put("ends_on", endsOn)
                    .apply { if (!programmeId.isNullOrEmpty()) put("programme_id", programmeId) },
            ),
        ),
    )

    override suspend fun withdrawCalendarException(id: String, reason: String): CalendarException =
        parseException(JSONObject(request("POST", "/calendar-exceptions/$id/withdraw", JSONObject().put("reason", reason))))

    // ── US2 ──
    override suspend fun listStaff(q: String?, kind: String?, directory: StaffDirectory?): List<StaffSummary> {
        val params = buildList {
            if (!q.isNullOrBlank()) add("q=${enc(q)}")
            if (!kind.isNullOrBlank()) add("kind=${enc(kind)}")
            if (directory != null) add("directory=${directory.value}")
        }.joinToString("&")
        val qs = if (params.isEmpty()) "" else "?$params"
        return JSONObject(request("GET", "/staff$qs")).getJSONArray("items").mapObjects(::parseStaffSummary)
    }

    override suspend fun staffPage(query: Map<String, String>): com.manbitna.app.home.DataPage<StaffSummary> {
        // The API calls the `on` day `active_on`.
        val qs = query.entries.joinToString("&") { (k, v) -> "${if (k == "on") "active_on" else k}=${enc(v)}" }
        return dataPage(JSONObject(request("GET", "/staff?$qs")), ::parseStaffSummary)
    }

    override suspend fun getStaff(id: String): StaffDetail =
        parseStaffDetail(JSONObject(request("GET", "/staff/$id")))

    override suspend fun getMyStaff(): StaffDetail =
        parseStaffDetail(JSONObject(request("GET", "/my/staff")))

    override suspend fun updateStaff(id: String, kind: String, title: String, startsOn: String?): StaffDetail {
        val body = JSONObject().put("kind", kind).put("title", title)
        startsOn?.let { body.put("starts_on", it) }
        return parseStaffDetail(JSONObject(request("PATCH", "/staff/$id", body)))
    }

    override suspend fun updateStaffPhoto(id: String, photo: String?) {
        val path = "/profile-photos/staff/${URLEncoder.encode(id, "UTF-8")}"
        if (photo == null) request("DELETE", path) else request("PUT", path, JSONObject().put("photo", photo))
    }

    override suspend fun findStaffPersonCandidates(query: String): List<StaffPersonCandidate> {
        val path = "/staff/person-candidates?q=${android.net.Uri.encode(query)}"
        return JSONObject(request("GET", path)).getJSONArray("items").mapObjects {
            StaffPersonCandidate(it.getString("person_id"), it.getString("name"))
        }
    }

    override suspend fun createStaff(nameAr: String, kind: String, title: String?, startsOn: String, endsOn: String?, teaching: Boolean, photo: String?, options: StaffCreationOptions): StaffDetail =
        parseStaffDetail(
            JSONObject(
                request(
                    "POST",
                    "/staff",
                    JSONObject()
                        .put("teaching", teaching)
                        .put("kind", kind)
                        .put("starts_on", startsOn)
                        .apply {
                            if (options.personId != null) {
                                put("person_id", options.personId)
                            } else {
                                put("person", JSONObject().put("name_ar", nameAr).put("email", options.email))
                            }
                            options.submissionId?.let { put("submission_id", it) }
                            if (options.sendInvitation) {
                                put("send_invitation", true)
                                options.accessRole?.let { put("access_role", it) }
                            }
                            if (!title.isNullOrBlank()) put("title", title)
                            if (!endsOn.isNullOrBlank()) put("ends_on", endsOn)
                            if (photo != null) put("photo", photo)
                        },
                ),
            ),
        )

    override suspend fun endStaff(id: String, effectiveOn: String, reason: String): StaffEndResult {
        val obj = JSONObject(request("POST", "/staff/$id/end", JSONObject().put("effective_on", effectiveOn).put("reason", reason)))
        return StaffEndResult(
            staff = parseStaffDetail(obj.getJSONObject("staff")),
            assignmentsEnded = obj.optInt("assignments_ended"),
            futureSessionsNeedingTeacher = obj.optInt("future_sessions_needing_teacher"),
        )
    }

    override suspend fun replaceAvailability(id: String, windows: List<AvailabilityWindow>): List<AvailabilityWindow> {
        val arr = JSONArray().apply {
            windows.forEach { w ->
                put(JSONObject().put("weekday", w.weekday).put("start_time", w.startTime).put("end_time", w.endTime))
            }
        }
        return JSONArray(request("PUT", "/staff/$id/availability", JSONObject().put("windows", arr))).mapObjects(::parseWindow)
    }

    override suspend fun setStaffContact(id: String, phone: String, reason: String): StaffContact =
        parseContact(JSONObject(request("PUT", "/staff/$id/contact", JSONObject().put("phone", phone).put("reason", reason))))

    // ── US3 ──
    override suspend fun listGroups(q: String?, includeArchived: Boolean): List<GroupSummary> {
        val params = buildList {
            if (!q.isNullOrBlank()) add("q=${enc(q)}")
            if (includeArchived) add("include_archived=true")
        }.joinToString("&")
        val qs = if (params.isEmpty()) "" else "?$params"
        return JSONObject(request("GET", "/groups$qs")).getJSONArray("items").mapObjects(::parseGroupSummary)
    }

    override suspend fun groupsList(query: Map<String, String>, cursor: String?): DataPage<GroupSummary> {
        val names = mapOf("programme" to "programme_id", "year" to "academic_year_id")
        val params = (query.map { (key, value) -> "${names[key] ?: key}=${enc(value)}" } + listOfNotNull(cursor?.let { "cursor=${enc(it)}" }))
            .joinToString("&")
        val qs = if (params.isEmpty()) "" else "?$params"
        return dataPage(JSONObject(request("GET", "/groups$qs")), ::parseGroupSummary)
    }

    override suspend fun getGroup(id: String): GroupSummary =
        parseGroupSummary(JSONObject(request("GET", "/groups/$id")))

    override suspend fun createGroup(programmeId: String, termId: String, label: String, capacity: Int?): GroupSummary =
        parseGroupSummary(
            JSONObject(
                request(
                    "POST",
                    "/groups",
                    JSONObject()
                        .put("programme_id", programmeId)
                        .put("term_id", termId)
                        .put("label", label)
                        .apply { if (capacity != null) put("capacity", capacity) },
                ),
            ),
        )

    override suspend fun listGroupTeachers(groupId: String): List<TeachingAssignment> =
        JSONArray(request("GET", "/groups/$groupId/teachers")).mapObjects(::parseAssignment)

    override suspend fun assignTeacher(groupId: String, staffId: String, startsOn: String): TeachingAssignment =
        parseAssignment(JSONObject(request("POST", "/groups/$groupId/teachers", JSONObject().put("staff_id", staffId).put("starts_on", startsOn))))

    override suspend fun endAssignment(assignmentId: String, effectiveOn: String, reason: String): TeachingAssignment =
        parseAssignment(JSONObject(request("POST", "/teaching-assignments/$assignmentId/end", JSONObject().put("effective_on", effectiveOn).put("reason", reason))))

    override suspend fun listGroupEnrolments(groupId: String, includeEnded: Boolean): List<GroupEnrolment> =
        JSONArray(request("GET", "/groups/$groupId/enrolments?include_ended=$includeEnded")).mapObjects(::parseEnrolment)

    override suspend fun getGroupRoster(groupId: String, on: String?): GroupRoster {
        val qs = if (on.isNullOrBlank()) "" else "?on=${enc(on)}"
        val obj = JSONObject(request("GET", "/groups/$groupId/roster$qs"))
        return GroupRoster(
            groupId = obj.getString("group_id"),
            on = obj.getString("on"),
            entries = obj.getJSONArray("entries").mapObjects { RosterEntry(it.getString("student_id"), it.getString("name")) },
        )
    }

    override suspend fun classRoster(groupId: String, view: String, q: String): GroupRoster {
        val search = if (q.isBlank()) "" else "&q=${enc(q)}"
        val obj = JSONObject(request("GET", "/groups/$groupId/roster?view=${enc(view)}$search"))
        val views = obj.getJSONArray("views")
        return GroupRoster(
            groupId = obj.getString("group_id"),
            on = obj.getString("on"),
            entries = obj.getJSONArray("entries").mapObjects {
                RosterEntry(it.getString("student_id"), it.getString("name"), it.optString("absence"), it.optString("memorization"))
            },
            views = (0 until views.length()).associate { views.getJSONObject(it).run { getString("key") to getInt("count") } },
        )
    }

    override suspend fun printList(path: String, body: JSONObject): ByteArray =
        request("POST", path, body, pdf = true).toByteArray(Charsets.ISO_8859_1)

    override suspend fun page(path: String, query: List<Pair<String, String>>): JSONObject =
        JSONObject(request("GET", "$path?" + query.joinToString("&") { (k, v) -> "$k=${enc(v)}" }))

    override suspend fun print(path: String, body: JSONObject): ByteArray = printList(path, body)

    override suspend fun act(path: String, body: JSONObject) {
        request("POST", path, body)
    }

    override suspend fun browseRoster(groupId: String, query: Map<String, String>): DataPage<RosterEntry> {
        val asked = buildMap {
            put("view", "current")
            putAll(query)
        }.entries.joinToString("&") { "${it.key}=${enc(it.value)}" }
        val body = JSONObject(request("GET", "/groups/$groupId/roster?$asked"))
        fun JSONObject.text(key: String) = optString(key).takeIf { !isNull(key) && it.isNotEmpty() }
        val entries = body.getJSONArray("entries").mapObjects {
            val guardian = it.optJSONObject("primary_guardian")
            RosterEntry(
                it.getString("student_id"), it.getString("name"), enrolmentId = it.text("enrolment_id"),
                endsOn = it.text("ends_on"), dateOfBirth = it.text("date_of_birth"), status = StudentStatus.fromWire(it.text("status")),
                guardianName = guardian?.text("name"), relationship = guardian?.text("relationship")?.let(Relationship::fromWire),
                guardianId = guardian?.text("guardian_id"),
            )
        }
        val views = body.getJSONArray("views").mapObjects { it.getString("key") to it.getInt("count") }
        return DataPage(entries, views = views, total = body.getInt("total"))
    }

    override suspend fun addStudentsToGroup(
        groupId: String,
        studentIds: List<String>,
        startsOn: String,
        capacityOverrideReason: String?,
    ): GroupPlacement {
        val body = JSONObject().put("group_id", groupId).put("student_ids", JSONArray(studentIds)).put("starts_on", startsOn)
        capacityOverrideReason?.takeIf { it.isNotBlank() }?.let { body.put("capacity_override_reason", it) }
        val o = JSONObject(request("POST", "/students/groups", body))
        return GroupPlacement(o.getInt("added"), o.getInt("already"))
    }

    override suspend fun endEnrolment(enrolmentId: String, effectiveOn: String, reason: String): GroupEnrolment =
        parseEnrolment(JSONObject(request("POST", "/group-enrolments/$enrolmentId/end", JSONObject().put("effective_on", effectiveOn).put("reason", reason))))

    override suspend fun transferStudent(
        studentId: String,
        fromGroupId: String,
        toGroupId: String,
        effectiveOn: String,
        reason: String,
        capacityOverrideReason: String?,
    ): GroupEnrolment = parseEnrolment(
        JSONObject(
            request(
                "POST",
                "/group-enrolments/transfer",
                JSONObject()
                    .put("student_id", studentId)
                    .put("from_group_id", fromGroupId)
                    .put("to_group_id", toGroupId)
                    .put("effective_on", effectiveOn)
                    .put("reason", reason)
                    .apply { if (!capacityOverrideReason.isNullOrBlank()) put("capacity_override_reason", capacityOverrideReason) },
            ),
        ),
    )

    // ── US4 ──
    override suspend fun listTimetables(): List<TimetableSummary> =
        JSONArray(request("GET", "/timetables")).mapObjects(::parseTimetableSummary)

    override suspend fun getTimetable(id: String): TimetableDetail {
        val obj = JSONObject(request("GET", "/timetables/$id"))
        return TimetableDetail(
            summary = parseTimetableSummary(obj),
            slots = obj.getJSONArray("slots").mapObjects(::parseSlot),
            weekOrder = obj.getJSONArray("week_order").toIntList(),
        )
    }

    override suspend fun createTimetable(
        kind: String,
        label: String,
        effectiveFrom: String,
        effectiveTo: String?,
        cloneFromId: String?,
    ): TimetableSummary = parseTimetableSummary(
        JSONObject(
            request(
                "POST",
                "/timetables",
                JSONObject()
                    .put("kind", kind)
                    .put("label", label)
                    .put("effective_from", effectiveFrom)
                    .apply {
                        if (!effectiveTo.isNullOrBlank()) put("effective_to", effectiveTo)
                        if (!cloneFromId.isNullOrBlank()) put("clone_from_id", cloneFromId)
                    },
            ),
        ),
    )

    override suspend fun discardTimetable(id: String): TimetableSummary =
        parseTimetableSummary(JSONObject(request("POST", "/timetables/$id/discard", JSONObject())))

    override suspend fun withdrawTimetable(id: String, reason: String): TimetableSummary =
        parseTimetableSummary(JSONObject(request("POST", "/timetables/$id/withdraw", JSONObject().put("reason", reason))))

    override suspend fun addSlot(
        timetableId: String,
        groupId: String,
        weekday: Int,
        startTime: String,
        endTime: String,
        teacherId: String?,
        roomId: String?,
    ): SavedSlot {
        val obj = JSONObject(
            request(
                "POST",
                "/timetables/$timetableId/slots",
                JSONObject()
                    .put("group_id", groupId)
                    .put("weekday", weekday)
                    .put("start_time", startTime)
                    .put("end_time", endTime)
                    .apply {
                        if (!teacherId.isNullOrBlank()) put("teacher_id", teacherId)
                        if (!roomId.isNullOrBlank()) put("room_id", roomId)
                    },
            ),
        )
        return SavedSlot(parseSlot(obj.getJSONObject("slot")), obj.getJSONArray("warnings").mapObjects(::parseWarning))
    }

    override suspend fun updateSlot(
        slotId: String,
        revision: Int,
        weekday: Int?,
        startTime: String?,
        endTime: String?,
        teacherId: String?,
        roomId: String?,
    ): SavedSlot {
        val obj = JSONObject(
            request(
                "PATCH",
                "/timetable-slots/$slotId",
                JSONObject().put("revision", revision).apply {
                    if (weekday != null) put("weekday", weekday)
                    if (startTime != null) put("start_time", startTime)
                    if (endTime != null) put("end_time", endTime)
                    if (teacherId != null) put("teacher_id", teacherId.ifBlank { JSONObject.NULL })
                    if (roomId != null) put("room_id", roomId.ifBlank { JSONObject.NULL })
                },
            ),
        )
        return SavedSlot(parseSlot(obj.getJSONObject("slot")), obj.getJSONArray("warnings").mapObjects(::parseWarning))
    }

    override suspend fun removeSlot(slotId: String, revision: Int) {
        request("POST", "/timetable-slots/$slotId/remove", JSONObject().put("revision", revision))
    }

    override suspend fun checkTimetable(id: String): TimetableCheck {
        val obj = JSONObject(request("GET", "/timetables/$id/check"))
        return TimetableCheck(
            blocking = obj.getJSONArray("blocking").mapObjects(::parseClash),
            warnings = obj.getJSONArray("warnings").mapObjects(::parseWarning),
        )
    }

    override suspend fun previewTimetablePublish(id: String, replacesId: String?): PublishPreview {
        val body = JSONObject().apply { if (replacesId != null) put("replaces_id", replacesId) }
        return parsePublishPreview(JSONObject(request("POST", "/timetables/$id/publish-preview", body)))
    }

    override suspend fun publishTimetable(id: String, replacesId: String?, confirmWithdrawnOneOffs: Boolean): Publication {
        val body = JSONObject()
            .put("replaces_id", replacesId ?: JSONObject.NULL)
            .put("confirm_withdrawn_one_offs", confirmWithdrawnOneOffs)
        return parsePublication(JSONObject(request("POST", "/timetables/$id/publish", body)))
    }

    override suspend fun getPublication(id: String): Publication =
        parsePublication(JSONObject(request("GET", "/publications/$id")))

    // ── US5 ──
    override suspend fun listSessions(from: String, to: String, groupId: String?): List<SessionView> {
        val extra = if (groupId.isNullOrBlank()) "" else "&group_id=${enc(groupId)}"
        return JSONArray(request("GET", "/sessions?from=${enc(from)}&to=${enc(to)}$extra")).mapObjects(::parseSessionView)
    }

    override suspend fun listSessionChanges(status: String?): List<SessionChange> {
        val qs = if (status.isNullOrBlank()) "" else "?status=${enc(status)}"
        return JSONObject(request("GET", "/session-changes$qs")).getJSONArray("items").mapObjects(::parseSessionChange)
    }

    override suspend fun draftSessionChange(
        kind: String,
        sessionId: String?,
        reason: String,
        roomId: String?,
        startTime: String?,
        endTime: String?,
        teacherId: String?,
        groupId: String?,
        sessionDate: String?,
    ): SessionChange = parseSessionChange(
        JSONObject(
            request(
                "POST",
                "/session-changes",
                JSONObject().put("kind", kind).put("reason", reason).apply {
                    if (!sessionId.isNullOrBlank()) put("session_id", sessionId)
                    if (roomId != null) put("room_id", roomId.ifBlank { JSONObject.NULL })
                    if (!startTime.isNullOrBlank()) put("start_time", startTime)
                    if (!endTime.isNullOrBlank()) put("end_time", endTime)
                    if (teacherId != null) put("teacher_id", teacherId.ifBlank { JSONObject.NULL })
                    if (!groupId.isNullOrBlank()) put("group_id", groupId)
                    if (!sessionDate.isNullOrBlank()) put("session_date", sessionDate)
                },
            ),
        ),
    )

    override suspend fun discardSessionChange(id: String): SessionChange =
        parseSessionChange(JSONObject(request("POST", "/session-changes/$id/discard", JSONObject())))

    override suspend fun previewChangesPublish(sessionChangeIds: List<String>, calendarExceptionIds: List<String>): ChangesPreview =
        parseChangesPreview(
            JSONObject(
                request(
                    "POST",
                    "/changes/publish-preview",
                    JSONObject()
                        .put("session_change_ids", JSONArray(sessionChangeIds))
                        .put("calendar_exception_ids", JSONArray(calendarExceptionIds)),
                ),
            ),
        )

    override suspend fun publishChanges(sessionChangeIds: List<String>, calendarExceptionIds: List<String>, notifyFamilies: Boolean): ChangesPreview =
        parseChangesPreview(
            JSONObject(
                request(
                    "POST",
                    "/changes/publish",
                    JSONObject()
                        .put("session_change_ids", JSONArray(sessionChangeIds))
                        .put("calendar_exception_ids", JSONArray(calendarExceptionIds))
                        .put("notify_families", notifyFamilies),
                ),
            ),
        )

    // ── US6 ──
    override suspend fun getMySessions(from: String, to: String): List<SessionView> =
        JSONArray(request("GET", "/my/sessions?from=${enc(from)}&to=${enc(to)}")).mapObjects(::parseSessionView)

    override suspend fun getStudentSessions(studentId: String, from: String, to: String): List<SessionView> =
        JSONArray(request("GET", "/students/$studentId/sessions?from=${enc(from)}&to=${enc(to)}")).mapObjects(::parseSessionView)

    override suspend fun listSubjectSessions(subject: WeekSubject, from: String, to: String): List<SessionView> {
        val window = "from=${enc(from)}&to=${enc(to)}"
        val path = when (subject.kind) {
            SubjectKind.Group -> "/groups/${subject.id}/sessions?$window"
            SubjectKind.Student -> "/students/${subject.id}/sessions?$window"
            SubjectKind.Teacher, SubjectKind.Room -> "/sessions?$window&${subject.query()}"
        }
        return JSONArray(request("GET", path)).mapObjects(::parseSessionView)
    }

    override suspend fun getCalendarWeek(subject: WeekSubject, from: String, to: String): List<CalendarDay> =
        JSONArray(request("GET", "/calendar/week?from=${enc(from)}&to=${enc(to)}&${subject.query()}")).mapObjects { o ->
            CalendarDay(
                date = o.getString("date"),
                rest = o.optBoolean("rest", false),
                teaching = o.optBoolean("teaching", true),
                exceptions = o.optJSONArray("exceptions")?.mapObjects { e ->
                    CalendarDayException(e.getString("kind"), e.getString("name"), e.optNullableString("programme_id"))
                }.orEmpty(),
            )
        }

    override suspend fun getTimetableProjection(timetableId: String, subject: WeekSubject, from: String, to: String): List<ProjectedSlot> =
        JSONArray(request("GET", "/timetables/$timetableId/projection?from=${enc(from)}&to=${enc(to)}&${subject.query()}")).mapObjects { o ->
            ProjectedSlot(
                date = o.getString("date"),
                start = o.getString("start"),
                end = o.getString("end"),
                group = GroupRef(o.getString("group_id"), o.getString("group_label")),
                teacher = o.optNullableString("teacher_id")?.let { NamedRef(it, o.optNullableString("teacher_name").orEmpty()) },
                room = o.optNullableString("room_id")?.let { NamedRef(it, o.optNullableString("room_name").orEmpty()) },
            )
        }

    private fun WeekSubject.query() = "${kind.query}=${enc(id)}"

    override suspend fun getOfficeToday(date: String?): OfficeToday {
        val qs = if (date.isNullOrBlank()) "" else "?date=${enc(date)}"
        val obj = JSONObject(request("GET", "/today$qs"))
        val countsObj = obj.optJSONObject("counts")
        return OfficeToday(
            date = obj.getString("date"),
            isTeachingDay = obj.optBoolean("is_teaching_day", true),
            closure = obj.optJSONObject("closure")?.let(::parseException),
            groups = obj.getJSONArray("groups").mapObjects { g ->
                TodayGroup(
                    group = parseGroupRef(g.getJSONObject("group")),
                    sessions = g.getJSONArray("sessions").mapObjects(::parseSessionView),
                )
            },
            needsTeacher = obj.getJSONArray("needs_teacher").mapObjects(::parseSessionView),
            counts = TodayCounts(
                scheduled = countsObj?.optInt("scheduled") ?: 0,
                changed = countsObj?.optInt("changed") ?: 0,
                cancelled = countsObj?.optInt("cancelled") ?: 0,
            ),
        )
    }

    // ── 039 ──
    override suspend fun checkExtraSession(input: ExtraSessionInput): CheckResult =
        parseCheckResult(JSONObject(request("POST", "/extra-sessions/check", extraSessionBody(input))))

    override suspend fun listExtraSessions(period: String, from: String?, filter: String?): ExtraSessionList {
        val qs = buildString {
            append("?period=").append(enc(period))
            if (!from.isNullOrBlank()) append("&from=").append(enc(from))
            if (!filter.isNullOrBlank()) append("&filter=").append(enc(filter))
        }
        return parseExtraSessionList(JSONObject(request("GET", "/extra-sessions$qs")))
    }

    override suspend fun addExtraSession(input: ExtraSessionInput): ExtraSessionAdded =
        parseExtraSessionAdded(JSONObject(request("POST", "/extra-sessions", extraSessionBody(input))))

    override suspend fun getExtraSession(id: String): ExtraSessionDetail =
        parseExtraSessionDetail(JSONObject(request("GET", "/extra-sessions/$id")))

    override suspend fun editExtraSession(id: String, input: ExtraSessionInput): ExtraSession =
        parseExtraSession(JSONObject(request("PATCH", "/extra-sessions/$id", extraSessionEditBody(input))))

    override suspend fun markExtraSessionSeen(id: String) {
        request("POST", "/extra-sessions/$id/seen", JSONObject())
    }

    override suspend fun markAllExtraSessionsSeen() {
        request("POST", "/extra-sessions/seen-all", JSONObject())
    }

    override suspend fun listExtraSessionTypes(all: Boolean): List<SessionType> =
        JSONArray(request("GET", "/extra-session-types" + if (all) "?all=true" else "")).mapObjects(::parseSessionType)

    override suspend fun addExtraSessionType(label: String): SessionType =
        parseSessionType(JSONObject(request("POST", "/extra-session-types", JSONObject().put("label", label))))

    override suspend fun changeExtraSessionType(id: String, label: String?, active: Boolean?): SessionType =
        parseSessionType(
            JSONObject(
                request(
                    "PATCH",
                    "/extra-session-types/$id",
                    JSONObject().apply {
                        if (label != null) put("label", label)
                        if (active != null) put("active", active)
                    },
                ),
            ),
        )

    private fun enc(value: String): String = URLEncoder.encode(value, "UTF-8")
}

/** The 039 input as the contract names it; an empty note or reason is sent as null ("no reason", R13). */
internal fun extraSessionBody(input: ExtraSessionInput): JSONObject = extraSessionEditBody(input)
    .put("group_id", input.groupId)
    .apply {
        if (input.draft) put("draft", true)
        if (input.sessionId != null) put("session_id", input.sessionId)
    }

/** The PATCH body: every field the form shows, a cleared room as null, the group never (it does not change). */
internal fun extraSessionEditBody(input: ExtraSessionInput): JSONObject = JSONObject()
    .put("date", input.date)
    .put("start", input.start)
    .put("end", input.end)
    .put("type_id", input.typeId)
    .put("room_id", input.roomId ?: JSONObject.NULL)
    .put("note", input.note?.trim()?.ifEmpty { null } ?: JSONObject.NULL)
    .put("reason", input.reason?.trim()?.ifEmpty { null } ?: JSONObject.NULL)
    .apply { if (input.teacherId != null) put("teacher_id", input.teacherId) }

internal fun lessonChangeJson(c: LessonChange): JSONObject = JSONObject()
    .put("action", c.action).putOpt("sessionId", c.sessionId).putOpt("groupId", c.groupId)
    .putOpt("withSessionId", c.withSessionId).putOpt("date", c.date).putOpt("start", c.start).putOpt("end", c.end)
    .putOpt("teacherId", c.teacherId).putOpt("roomId", c.roomId).putOpt("regular", c.regular)

internal fun confirmChangeJson(c: ConfirmChange): JSONObject = lessonChangeJson(c.change)
    .put("clientId", c.clientId).put("scope", c.scope).put("notifyFamilies", c.notifyFamilies)
    .put("singleChanges", c.singleChanges).put("fingerprints", JSONObject(c.fingerprints))
    .putOpt("regular", c.regular ?: c.change.regular)

private fun <T> JSONObject.list(key: String, parse: (JSONObject) -> T): List<T> = optJSONArray(key)?.mapObjects(parse).orEmpty()

private fun parseNamed(o: JSONObject) = NamedRef(o.getString("id"), o.getString("name"))

private fun parseTimetableLesson(o: JSONObject) = TimetableLesson(
    o.getString("sessionId"), o.getString("date"), o.getString("start"), o.getString("end"), parseNamed(o.getJSONObject("group")),
    o.obj("teacher")?.let(::parseNamed), o.obj("room")?.let(::parseNamed),
    o.getString("status"), o.getBoolean("canChange"), o.getString("fingerprint"), o.str("mark"), o.str("movedFrom"),
)

internal fun parseTimetableWeek(o: JSONObject) = TimetableWeek(
    o.getString("from"),
    o.str("openDay"),
    o.list("days") {
        WeekDay(
            it.getString("date"),
            it.getString("name"),
            it.str("off"),
            if (it.has("lessonCount") && !it.isNull("lessonCount")) it.optInt("lessonCount") else null,
        )
    },
    o.list("lessons", ::parseTimetableLesson),
    o.list("movedAway", ::parseTimetableLesson),
    o.optBoolean("preparing"),
    o.str("scopeLocked"),
)

private fun parseLessonFinding(o: JSONObject) = LessonFinding(o.getString("code"), o.getString("severity"), o.getString("text"))

private fun parseLessonPlace(o: JSONObject) = LessonPlace(
    o.getString("date"), o.getString("start"), o.getString("end"), o.obj("room")?.let(::parseNamed), o.optBoolean("roomChanged"),
    o.list("warnings", ::parseLessonFinding), o.obj("swapWith")?.let(::parseTimetableLesson),
)

private fun parseLessonChoice(o: JSONObject) = LessonChoice(
    o.getString("id"), o.getString("name"), o.getString("section"), o.str("subject"), o.str("busyWith"), o.str("busyUntil"),
)

internal fun parseLessonOptions(o: JSONObject) = LessonOptions(
    parseTimetableLesson(o.getJSONObject("lesson")), o.list("times", ::parseLessonPlace), o.list("swaps", ::parseLessonPlace),
    o.list("teachers", ::parseLessonChoice), o.list("rooms", ::parseLessonChoice),
)

private fun parseScopePreview(o: JSONObject) = ScopePreview(
    o.getBoolean("allowed"), o.getString("from"), o.str("until"), o.list("findings", ::parseLessonFinding),
    o.list("singleChanges", ::parseTimetableLesson), o.optBoolean("teacherJoinsGroup"), o.str("prepared") ?: "none", o.str("clashWeek"),
)

internal fun parseChangePreview(o: JSONObject): ChangePreview {
    val audience = o.getJSONObject("audience")
    val prints = o.getJSONObject("fingerprints")
    return ChangePreview(
        o.list("before", ::parseTimetableLesson), o.list("after", ::parseLessonPlace),
        parseScopePreview(o.getJSONObject("once")), parseScopePreview(o.getJSONObject("weekly")),
        audience.list("teachers", ::parseNamed), audience.list("groups", ::parseNamed), audience.optInt("pupils"),
        prints.keys().asSequence().associateWith(prints::getString),
    )
}

internal fun parseTimetableChange(o: JSONObject) = TimetableChange(
    o.getString("id"), o.getString("action"), o.getString("scope"), o.getString("sentence"), o.getString("byName"), o.getString("at"),
    o.getBoolean("canUndo"), o.optBoolean("undone"),
)

internal fun parseFamilyCard(o: JSONObject) = FamilyCard(
    o.getString("studentId"), o.getString("childName"),
    o.list("items") {
        FamilyCardItem(
            it.getString("source"), it.getString("id"), it.getString("group"), it.getString("now"), it.getString("scope"),
            it.str("before"), it.str("room"), it.str("from"),
        )
    },
    o.optInt("more"),
)

internal fun familyDismissJson(card: FamilyCard): JSONObject = JSONObject()
    .put("studentId", card.studentId)
    .put("items", JSONArray(card.items.map { JSONObject().put("source", it.source).put("id", it.id) }))

// ── JSON parsers ─────────────────────────────────────────────────────────────

internal fun parseProblem(status: Int, body: String): ApiProblem = try {
    val o = JSONObject(body)
    val errors = buildMap {
        val errObj = o.optJSONObject("errors")
        if (errObj != null) {
            val keys = errObj.keys()
            while (keys.hasNext()) {
                val k = keys.next()
                put(k, errObj.optString(k))
            }
        }
    }
    val clashes = o.optJSONArray("clashes")?.mapObjects(::parseClash).orEmpty()
    ApiProblem(
        status = o.optInt("status", status),
        code = o.optString("code", "http_$status"),
        // Never the raw body: an HTML error page is not a message for the person (015 FR-039).
        title = o.optString("title", ""),
        detail = o.optNullableString("detail"),
        errors = errors,
        clashes = clashes,
        canOverride = o.optBoolean("can_override", false),
        check = o.optJSONObject("check")?.let(::parseCheckResult),
        absence = o.optJSONObject("notice")?.let { runCatching { parseAbsenceNotice(it) }.getOrNull() },
        existingAbsenceId = o.optNullableString("existing_absence_id"),
    )
} catch (_: Throwable) {
    ApiProblem(status = status, code = "http_$status", title = "")
}

private fun JSONObject.optNullableString(key: String): String? =
    if (isNull(key) || !has(key)) null else optString(key)

private fun <T> JSONArray.mapObjects(transform: (JSONObject) -> T): List<T> =
    List(length()) { i -> transform(getJSONObject(i)) }

private fun JSONArray.toIntList(): List<Int> = List(length()) { i -> getInt(i) }
private fun JSONArray.toStringList(): List<String> = List(length()) { i -> getString(i) }

private fun parseNamedRef(o: JSONObject) = NamedRef(o.getString("id"), o.optString("name"))
private fun parseGroupRef(o: JSONObject) = GroupRef(o.getString("id"), o.optString("label"))

private fun parseTerm(o: JSONObject) = Term(
    id = o.getString("id"),
    academicYearId = o.getString("academic_year_id"),
    label = o.getString("label"),
    startsOn = o.getString("starts_on"),
    endsOn = o.getString("ends_on"),
)

private fun parseAcademicYear(o: JSONObject) = AcademicYear(
    id = o.getString("id"),
    label = o.getString("label"),
    startsOn = o.getString("starts_on"),
    endsOn = o.getString("ends_on"),
    terms = o.optJSONArray("terms")?.mapObjects(::parseTerm).orEmpty(),
)

private fun parseProgramme(o: JSONObject) = Programme(
    id = o.getString("id"),
    name = o.getString("name"),
    teachingDays = if (o.isNull("teaching_days")) null else o.optJSONArray("teaching_days")?.toIntList(),
    effectiveTeachingDays = o.optJSONArray("effective_teaching_days")?.toIntList().orEmpty(),
    enabled = o.optBoolean("enabled", true),
)

private fun parseRoom(o: JSONObject) = Room(
    id = o.getString("id"),
    name = o.getString("name"),
    campusId = o.optNullableString("campus_id"),
    archived = o.optBoolean("archived", false),
    futureSessions = o.optInt("future_sessions"),
)

private fun parseException(o: JSONObject) = CalendarException(
    id = o.getString("id"),
    kind = o.getString("kind"),
    label = o.getString("label"),
    startsOn = o.getString("starts_on"),
    endsOn = o.getString("ends_on"),
    programmeId = o.optNullableString("programme_id"),
    status = o.getString("status"),
    publicationId = o.optNullableString("publication_id"),
)

private fun parseWindow(o: JSONObject) = AvailabilityWindow(
    weekday = o.getInt("weekday"),
    startTime = o.getString("start_time"),
    endTime = o.getString("end_time"),
)

private fun parseContact(o: JSONObject) = StaffContact(
    phoneE164 = o.getString("phone_e164"),
    phoneDisplay = o.getString("phone_display"),
    phoneVerified = o.optBoolean("phone_verified", false),
)

private fun parseStaffSummary(o: JSONObject) = StaffSummary(
    id = o.getString("id"),
    personId = o.getString("person_id"),
    name = o.getString("name"),
    kind = o.getString("kind"),
    title = o.optNullableString("title"),
    startsOn = o.getString("starts_on"),
    endsOn = o.optNullableString("ends_on"),
    hasAccount = o.optBoolean("has_account", false),
    roles = o.optJSONArray("roles")?.toStringList().orEmpty(),
    currentGroups = o.optJSONArray("current_groups")?.mapObjects(::parseGroupRef).orEmpty(),
    insured = if (o.has("insured")) o.optBoolean("insured") else null,
    invite = o.optJSONObject("account")?.takeIf { it.has("state") }?.let {
        com.manbitna.api.InviteAccount(it.getString("state"), it.optString("invitation_id").ifEmpty { null }, it.optString("role").ifEmpty { null })
    },
)

private fun parseAssignment(o: JSONObject) = TeachingAssignment(
    id = o.getString("id"),
    groupId = o.getString("group_id"),
    groupLabel = o.getString("group_label"),
    staffId = o.getString("staff_id"),
    staffName = o.getString("staff_name"),
    startsOn = o.getString("starts_on"),
    endsOn = o.optNullableString("ends_on"),
    endedReason = o.optNullableString("ended_reason"),
)

private fun parseStaffDetail(o: JSONObject) = StaffDetail(
    id = o.getString("id"),
    personId = o.getString("person_id"),
    name = o.getString("name"),
    kind = o.getString("kind"),
    title = o.optNullableString("title"),
    startsOn = o.getString("starts_on"),
    endsOn = o.optNullableString("ends_on"),
    endedReason = o.optNullableString("ended_reason"),
    hasAccount = o.optBoolean("has_account", false),
    roles = o.optJSONArray("roles")?.toStringList().orEmpty(),
    assignments = o.optJSONArray("assignments")?.mapObjects(::parseAssignment).orEmpty(),
    availability = o.optJSONArray("availability")?.mapObjects(::parseWindow).orEmpty(),
    contact = if (o.has("contact") && !o.isNull("contact")) parseContact(o.getJSONObject("contact")) else null,
    invitationStatus = o.optNullableString("invitation_status"),
    photo = o.optNullableString("photo"),
    insured = if (o.has("insured")) o.optBoolean("insured") else null,
    invite = o.optJSONObject("account")?.takeIf { it.has("state") }?.let {
        com.manbitna.api.InviteAccount(it.getString("state"), it.optString("invitation_id").ifEmpty { null }, it.optString("role").ifEmpty { null })
    },
)

private fun parseGroupSummary(o: JSONObject) = GroupSummary(
    id = o.getString("id"),
    programmeId = o.getString("programme_id"),
    programmeName = o.getString("programme_name"),
    termId = o.optNullableString("term_id"),
    termLabel = o.optNullableString("term_label"),
    academicYearLabel = o.optNullableString("academic_year_label"),
    label = o.getString("label"),
    capacity = if (o.isNull("capacity") || !o.has("capacity")) null else o.getInt("capacity"),
    studentCount = o.optInt("student_count"),
    archived = o.optBoolean("archived", false),
    teachers = o.optJSONArray("teachers")?.mapObjects(::parseNamedRef).orEmpty(),
)

private fun parseEnrolment(o: JSONObject) = GroupEnrolment(
    id = o.getString("id"),
    groupId = o.getString("group_id"),
    groupLabel = o.getString("group_label"),
    programmeName = o.getString("programme_name"),
    studentId = o.getString("student_id"),
    studentName = o.getString("student_name"),
    startsOn = o.getString("starts_on"),
    endsOn = o.optNullableString("ends_on"),
    endedReason = o.optNullableString("ended_reason"),
    transferredFromId = o.optNullableString("transferred_from_id"),
    capacityOverrideReason = o.optNullableString("capacity_override_reason"),
)

private fun parseTimetableSummary(o: JSONObject) = TimetableSummary(
    id = o.getString("id"),
    kind = o.getString("kind"),
    label = o.getString("label"),
    status = o.getString("status"),
    effectiveFrom = o.getString("effective_from"),
    effectiveTo = o.optNullableString("effective_to"),
    basedOnId = o.optNullableString("based_on_id"),
    slotCount = o.optInt("slot_count"),
    publishedAt = o.optNullableString("published_at"),
    publicationId = o.optNullableString("publication_id"),
)

private fun parseSlot(o: JSONObject) = TimetableSlot(
    id = o.getString("id"),
    slotKey = o.getString("slot_key"),
    timetableId = o.getString("timetable_id"),
    groupId = o.getString("group_id"),
    groupLabel = o.getString("group_label"),
    weekday = o.getInt("weekday"),
    startTime = o.getString("start_time"),
    endTime = o.getString("end_time"),
    teacherId = o.optNullableString("teacher_id"),
    teacherName = o.optNullableString("teacher_name"),
    roomId = o.optNullableString("room_id"),
    roomName = o.optNullableString("room_name"),
    revision = o.optInt("revision", 1),
)

private fun parseWarning(o: JSONObject) = TimetableWarning(
    code = o.getString("code"),
    message = o.getString("message"),
    slotIds = o.optJSONArray("slot_ids")?.toStringList().orEmpty(),
    studentCount = if (o.has("student_count") && !o.isNull("student_count")) o.getInt("student_count") else null,
)

private fun parseClash(o: JSONObject) = TimetableClash(
    resource = o.optString("resource"),
    resourceId = o.optNullableString("resource_id"),
    resourceName = o.optNullableString("resource_name"),
    slotId = o.optNullableString("slot_id"),
    sessionId = o.optNullableString("session_id"),
    groupLabel = o.optString("group_label"),
    weekday = o.optInt("weekday"),
    date = o.optNullableString("date"),
    startTime = o.optString("start_time"),
    endTime = o.optString("end_time"),
    code = o.optNullableString("code"),
)

private fun parseSessionCounts(o: JSONObject?) = SessionCounts(
    toCreate = o?.optInt("to_create") ?: 0,
    toUpdate = o?.optInt("to_update") ?: 0,
    toWithdraw = o?.optInt("to_withdraw") ?: 0,
    toCancel = o?.optInt("to_cancel") ?: 0,
    keptOneOffs = o?.optInt("kept_one_offs") ?: 0,
    orphanedOneOffs = o?.optInt("orphaned_one_offs") ?: 0,
)

private fun parsePublishPreview(o: JSONObject) = PublishPreview(
    timetableId = o.getString("timetable_id"),
    replacesId = o.optNullableString("replaces_id"),
    effectiveFrom = o.getString("effective_from"),
    effectiveTo = o.optNullableString("effective_to"),
    slotChanges = o.optJSONArray("slot_changes")?.mapObjects { c ->
        SlotDiffRow(
            kind = c.getString("kind"),
            slotKey = c.getString("slot_key"),
            groupId = c.getString("group_id"),
            groupLabel = c.getString("group_label"),
            before = c.optJSONObject("before")?.let(::parseSlot),
            after = c.optJSONObject("after")?.let(::parseSlot),
        )
    }.orEmpty(),
    teachers = o.optJSONArray("teachers")?.mapObjects(::parseNamedRef).orEmpty(),
    groups = o.optJSONArray("groups")?.mapObjects(::parseGroupRef).orEmpty(),
    studentCount = o.optInt("student_count"),
    guardianCount = o.optInt("guardian_count"),
    sessions = parseSessionCounts(o.optJSONObject("sessions")),
    blocking = o.optJSONArray("blocking")?.mapObjects(::parseClash).orEmpty(),
    warnings = o.optJSONArray("warnings")?.mapObjects(::parseWarning).orEmpty(),
)

private fun parsePublication(o: JSONObject) = Publication(
    id = o.getString("id"),
    kind = o.getString("kind"),
    timetableId = o.optNullableString("timetable_id"),
    timetableLabel = o.optNullableString("timetable_label"),
    publishedByName = o.optString("published_by_name"),
    publishedAt = o.optString("published_at"),
    affectedFrom = o.getString("affected_from"),
    affectedTo = o.getString("affected_to"),
    materialisedUntil = o.optNullableString("materialised_until"),
    materialisedAt = o.optNullableString("materialised_at"),
)

private fun parseSessionChange(o: JSONObject) = SessionChange(
    id = o.getString("id"),
    kind = o.getString("kind"),
    status = o.getString("status"),
    reason = o.getString("reason"),
    session = o.optJSONObject("session")?.let { s ->
        SessionChangeSession(
            id = s.getString("id"),
            group = parseGroupRef(s.getJSONObject("group")),
            sessionDate = s.optNullableString("session_date"),
        )
    },
    publicationId = o.optNullableString("publication_id"),
    createdByName = o.optString("created_by_name"),
    createdAt = o.optString("created_at"),
)

private fun parseChangesPreview(o: JSONObject) = ChangesPreview(
    publication = o.optJSONObject("publication")?.let(::parsePublication),
    sessionChanges = o.optJSONArray("session_changes")?.mapObjects(::parseSessionChange).orEmpty(),
    calendarExceptions = o.optJSONArray("calendar_exceptions")?.mapObjects(::parseException).orEmpty(),
    teachers = o.optJSONArray("teachers")?.mapObjects(::parseNamedRef).orEmpty(),
    groups = o.optJSONArray("groups")?.mapObjects(::parseGroupRef).orEmpty(),
    studentCount = o.optInt("student_count"),
    guardianCount = o.optInt("guardian_count"),
    sessions = parseSessionCounts(o.optJSONObject("sessions")),
    affectedFrom = o.optString("affected_from"),
    affectedTo = o.optString("affected_to"),
)

internal fun parseSessionView(o: JSONObject) = SessionView(
    id = o.getString("id"),
    group = parseGroupRef(o.getJSONObject("group")),
    sessionDate = o.getString("session_date"),
    startTime = o.getString("start_time"),
    endTime = o.getString("end_time"),
    status = o.getString("status"),
    cancelReason = o.optNullableString("cancel_reason"),
    cancelNote = o.optNullableString("cancel_note"),
    room = o.optJSONObject("room")?.let(::parseNamedRef),
    teacher = o.optJSONObject("teacher")?.let(::parseNamedRef),
    extra = o.optBoolean("extra", false),
    extraSession = o.optJSONObject("extra_session")?.let(::parseExtraSessionInfo),
    movedFrom = o.optNullableString("moved_from"),
    changes = o.optJSONArray("changes")?.mapObjects { c ->
        SessionChangeMark(
            field = c.getString("field"),
            usualRoom = c.optNullableString("usual_room"),
            usualStartTime = c.optNullableString("usual_start_time"),
            usualEndTime = c.optNullableString("usual_end_time"),
            usualTeacher = c.optNullableString("usual_teacher"),
        )
    }.orEmpty(),
    needsTeacher = o.optString("needs_teacher", "none"),
    cover = o.optJSONObject("cover")?.let { NamedRef(it.getString("staff_id"), it.optString("name")) },
    marked = if (o.has("marked") && !o.isNull("marked")) o.getInt("marked") else null,
    total = if (o.has("total") && !o.isNull("total")) o.getInt("total") else null,
)

// ── 039 parsers ──

internal fun parseExtraSessionInfo(o: JSONObject) = ExtraSessionInfo(o.optString("type"), o.optNullableString("note"))

internal fun parseCheckResult(o: JSONObject) = CheckResult(
    findings = o.optJSONArray("findings")?.mapObjects { f ->
        CheckFinding(
            kind = f.getString("kind"),
            severity = f.getString("severity"),
            text = f.optString("text"),
            field = f.optNullableString("field"),
            pupils = f.optJSONArray("pupils")?.toStringList().orEmpty(),
        )
    }.orEmpty(),
    freeRooms = o.optJSONArray("free_rooms")?.mapObjects(::parseNamedRef).orEmpty(),
    freeTeachers = o.optJSONArray("free_teachers")?.mapObjects { t ->
        FreeTeacher(
            t.getString("id"), t.optString("name"), t.optBoolean("free", false), t.optNullableString("why_not"),
            teaching = t.optBoolean("teaching", true), groupTeacher = t.optBoolean("group_teacher"),
        )
    }.orEmpty(),
)

internal fun parseSessionType(o: JSONObject) = SessionType(
    id = o.getString("id"),
    label = o.optString("label"),
    defaultKey = o.optNullableString("default_key"),
    active = o.optBoolean("active", true),
)

private fun JSONObject.optNullableBoolean(key: String): Boolean? = if (has(key) && !isNull(key)) getBoolean(key) else null

internal fun parseExtraSession(o: JSONObject) = ExtraSession(
    sessionId = o.getString("session_id"),
    group = parseGroupRef(o.getJSONObject("group")),
    date = o.getString("date"),
    start = o.getString("start"),
    end = o.getString("end"),
    room = o.optJSONObject("room")?.let(::parseNamedRef),
    teacher = parseNamedRef(o.getJSONObject("teacher")),
    type = parseSessionType(o.getJSONObject("type")),
    note = o.optNullableString("note"),
    status = o.getString("status"),
    addedByRole = o.getString("added_by_role"),
    addedByName = o.optString("added_by_name"),
    seen = o.optNullableBoolean("seen"),
    needsDecision = o.optNullableBoolean("needs_decision"),
    editable = o.optBoolean("editable", false),
)

internal fun parseExtraSessionDetail(o: JSONObject) = ExtraSessionDetail(
    session = parseExtraSession(o),
    reason = o.optNullableString("reason"),
    check = o.optJSONObject("check")?.let(::parseCheckResult),
    history = o.optJSONArray("history")?.mapObjects { h ->
        ExtraSessionEvent(h.optString("kind"), h.optNullableString("actor"), h.optString("channel"), h.optString("at"), h.optNullableString("reason"))
    }.orEmpty(),
)

internal fun parseExtraSessionList(o: JSONObject): ExtraSessionList {
    val summary = o.optJSONObject("summary")
    return ExtraSessionList(
        items = o.getJSONArray("items").mapObjects(::parseExtraSession),
        summary = ExtraSessionSummary(summary?.optInt("count") ?: 0, summary?.optInt("by_teachers") ?: 0, summary?.optInt("minutes") ?: 0),
    )
}

/** 201 is the session, 202 a direction draft that only names its change. */
internal fun parseExtraSessionAdded(o: JSONObject): ExtraSessionAdded =
    if (o.has("change_id") && !o.has("session_id")) ExtraSessionAdded.Draft(o.getString("change_id"))
    else ExtraSessionAdded.Live(parseExtraSession(o))
