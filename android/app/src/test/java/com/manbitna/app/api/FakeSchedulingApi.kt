package com.manbitna.app.api

/** Shared configurable fake for JVM ViewModel and Compose screen tests across all 003 packages. */
open class FakeSchedulingApi : SchedulingApi {
    var years = mutableListOf<AcademicYear>()
    var programmes = mutableListOf<Programme>()
    var rooms = mutableListOf<Room>()
    var exceptions = mutableListOf<CalendarException>()
    var staffList = mutableListOf<StaffSummary>()
    var staffDetails = mutableMapOf<String, StaffDetail>()
    var myStaff: StaffDetail? = null
    var lastAvailabilitySent: List<AvailabilityWindow>? = null
    var groups = mutableListOf<GroupSummary>()
    var assignmentsByGroup = mutableMapOf<String, MutableList<TeachingAssignment>>()
    var enrolmentsByGroup = mutableMapOf<String, MutableList<GroupEnrolment>>()
    var rosterByDate = mutableMapOf<Pair<String, String?>, GroupRoster>()
    var timetables = mutableListOf<TimetableSummary>()
    var timetableDetails = mutableMapOf<String, TimetableDetail>()
    var checkResult = TimetableCheck(emptyList(), emptyList())
    var publishPreview: PublishPreview? = null
    var publications = mutableMapOf<String, MutableList<Publication>>()
    var sessions = mutableListOf<SessionView>()
    var sessionChanges = mutableListOf<SessionChange>()
    var changesPreview: ChangesPreview? = null
    var mySessions = mutableListOf<SessionView>()
    var studentSessions = mutableMapOf<String, List<SessionView>>()
    var officeToday: OfficeToday? = null
    /** 019: sessions by subject; a subject not in the map is refused (403), as the server answers. */
    var subjectSessions = mutableMapOf<WeekSubject, List<SessionView>>()
    var calendarWeek = mutableListOf<CalendarDay>()
    var projections = mutableMapOf<String, List<ProjectedSlot>>()

    /** Optional error hook; when set for an operation name, throws that [ApiProblem]. */
    val problems = mutableMapOf<String, ApiProblem>()
    var nextProblemOnce: ApiProblem? = null

    private var seq = 1
    private fun nextId(prefix: String) = "$prefix-${seq++}"

    private fun failIfSet(op: String) {
        nextProblemOnce?.let {
            nextProblemOnce = null
            throw ProblemException(it)
        }
        problems[op]?.let { throw ProblemException(it) }
    }

    override suspend fun listAcademicYears(): List<AcademicYear> { failIfSet("listAcademicYears"); return years.toList() }
    override suspend fun createAcademicYear(label: String, startsOn: String, endsOn: String): AcademicYear {
        failIfSet("createAcademicYear")
        return AcademicYear(nextId("yr"), label, startsOn, endsOn).also { years.add(it) }
    }
    override suspend fun createTerm(yearId: String, label: String, startsOn: String, endsOn: String): Term {
        failIfSet("createTerm")
        val term = Term(nextId("tm"), yearId, label, startsOn, endsOn)
        val idx = years.indexOfFirst { it.id == yearId }
        if (idx >= 0) years[idx] = years[idx].copy(terms = years[idx].terms + term)
        return term
    }
    override suspend fun listProgrammes(includeDisabled: Boolean): List<Programme> { failIfSet("listProgrammes"); return programmes.toList() }
    override suspend fun createProgramme(name: String, teachingDays: List<Int>?): Programme {
        failIfSet("createProgramme")
        return Programme(nextId("pr"), name, teachingDays, teachingDays ?: listOf(7, 1, 2, 3, 4), true).also { programmes.add(it) }
    }
    override suspend fun updateProgramme(id: String, name: String?, teachingDays: List<Int>?, enabled: Boolean?): Programme {
        failIfSet("updateProgramme")
        val idx = programmes.indexOfFirst { it.id == id }
        val cur = programmes[idx]
        val upd = cur.copy(
            name = name ?: cur.name,
            teachingDays = teachingDays ?: cur.teachingDays,
            effectiveTeachingDays = teachingDays ?: cur.effectiveTeachingDays,
            enabled = enabled ?: cur.enabled,
        )
        programmes[idx] = upd
        return upd
    }
    override suspend fun listRooms(includeArchived: Boolean): List<Room> { failIfSet("listRooms"); return rooms.toList() }
    override suspend fun createRoom(name: String, campusId: String?): Room {
        failIfSet("createRoom")
        return Room(nextId("rm"), name, campusId, false).also { rooms.add(it) }
    }
    override suspend fun archiveRoom(id: String): Room {
        failIfSet("archiveRoom")
        val idx = rooms.indexOfFirst { it.id == id }
        val upd = rooms[idx].copy(archived = true)
        rooms[idx] = upd
        return upd
    }
    override suspend fun listCalendarExceptions(status: String?): List<CalendarException> {
        failIfSet("listCalendarExceptions")
        return if (status == null) exceptions.toList() else exceptions.filter { it.status == status }
    }
    override suspend fun draftCalendarException(kind: String, label: String, startsOn: String, endsOn: String, programmeId: String?): CalendarException {
        failIfSet("draftCalendarException")
        return CalendarException(nextId("ex"), kind, label, startsOn, endsOn, programmeId, "draft").also { exceptions.add(it) }
    }
    override suspend fun withdrawCalendarException(id: String, reason: String): CalendarException {
        failIfSet("withdrawCalendarException")
        val idx = exceptions.indexOfFirst { it.id == id }
        val upd = exceptions[idx].copy(status = "withdrawn")
        exceptions[idx] = upd
        return upd
    }

    override suspend fun listStaff(q: String?, kind: String?, directory: StaffDirectory?): List<StaffSummary> {
        failIfSet("listStaff")
        return staffList.filter { s ->
            (q.isNullOrBlank() || s.name.contains(q)) && (kind.isNullOrBlank() || s.kind == kind)
        }
    }
    override suspend fun getStaff(id: String): StaffDetail { failIfSet("getStaff"); return staffDetails.getValue(id) }
    override suspend fun getMyStaff(): StaffDetail { failIfSet("getMyStaff"); return myStaff ?: error("myStaff not set") }
    override suspend fun createStaff(nameAr: String, kind: String, title: String?, startsOn: String, endsOn: String?, teaching: Boolean, photo: String?, options: StaffCreationOptions): StaffDetail {
        failIfSet("createStaff")
        val id = nextId("st")
        val detail = StaffDetail(id, nextId("p"), nameAr, kind, title, startsOn, endsOn, null, false, emptyList(), emptyList(), emptyList(), null)
        staffDetails[id] = detail
        staffList.add(StaffSummary(id, detail.personId, nameAr, kind, title, startsOn, endsOn, false))
        return detail
    }
    override suspend fun endStaff(id: String, effectiveOn: String, reason: String): StaffEndResult {
        failIfSet("endStaff")
        val cur = staffDetails.getValue(id).copy(endsOn = effectiveOn, endedReason = reason)
        staffDetails[id] = cur
        return StaffEndResult(cur, 1, 2)
    }
    override suspend fun replaceAvailability(id: String, windows: List<AvailabilityWindow>): List<AvailabilityWindow> {
        failIfSet("replaceAvailability")
        lastAvailabilitySent = windows.toList()
        staffDetails[id] = staffDetails.getValue(id).copy(availability = windows)
        return windows
    }
    override suspend fun setStaffContact(id: String, phone: String, reason: String): StaffContact {
        failIfSet("setStaffContact")
        val c = StaffContact(phone, phone, false)
        staffDetails[id] = staffDetails.getValue(id).copy(contact = c)
        return c
    }

    override suspend fun listGroups(q: String?, includeArchived: Boolean): List<GroupSummary> {
        failIfSet("listGroups")
        return groups.filter { g -> (q.isNullOrBlank() || g.label.contains(q)) && (includeArchived || !g.archived) }
    }
    override suspend fun getGroup(id: String): GroupSummary { failIfSet("getGroup"); return groups.first { it.id == id } }
    override suspend fun createGroup(programmeId: String, termId: String, label: String, capacity: Int?): GroupSummary {
        failIfSet("createGroup")
        return GroupSummary(nextId("gr"), programmeId, "الأقسام الكاملة", termId, "الفصل الأول", label, capacity, 0, false).also { groups.add(it) }
    }
    override suspend fun listGroupTeachers(groupId: String): List<TeachingAssignment> { failIfSet("listGroupTeachers"); return assignmentsByGroup[groupId].orEmpty() }
    override suspend fun assignTeacher(groupId: String, staffId: String, startsOn: String): TeachingAssignment {
        failIfSet("assignTeacher")
        val a = TeachingAssignment(nextId("ta"), groupId, groups.firstOrNull { it.id == groupId }?.label ?: "", staffId, "أمينة", startsOn, null)
        assignmentsByGroup.getOrPut(groupId) { mutableListOf() }.add(a)
        return a
    }
    override suspend fun endAssignment(assignmentId: String, effectiveOn: String, reason: String): TeachingAssignment {
        failIfSet("endAssignment")
        for (list in assignmentsByGroup.values) {
            val idx = list.indexOfFirst { it.id == assignmentId }
            if (idx >= 0) {
                list[idx] = list[idx].copy(endsOn = effectiveOn, endedReason = reason)
                return list[idx]
            }
        }
        error("assignment $assignmentId not found")
    }
    override suspend fun listGroupEnrolments(groupId: String, includeEnded: Boolean): List<GroupEnrolment> {
        failIfSet("listGroupEnrolments")
        return enrolmentsByGroup[groupId].orEmpty().filter { includeEnded || it.endsOn == null }
    }
    override suspend fun getGroupRoster(groupId: String, on: String?): GroupRoster {
        failIfSet("getGroupRoster")
        return rosterByDate[groupId to on] ?: rosterByDate[groupId to null] ?: GroupRoster(groupId, on ?: "2026-12-01", emptyList())
    }
    override suspend fun addStudentsToGroup(groupId: String, studentIds: List<String>, startsOn: String, capacityOverrideReason: String?): GroupPlacement {
        failIfSet("addStudentsToGroup")
        val group = groups.first { it.id == groupId }
        val inside = enrolmentsByGroup[groupId].orEmpty().map { it.studentId }
        val fresh = studentIds.filterNot { it in inside }
        if (group.capacity != null && group.studentCount + fresh.size > group.capacity && capacityOverrideReason.isNullOrBlank()) {
            throw ProblemException(
                ApiProblem(
                    status = 409,
                    code = "capacity_exceeded",
                    title = "المجموعة ممتلئة",
                    canOverride = true,
                ),
            )
        }
        fresh.forEach { id ->
            val e = GroupEnrolment(nextId("en"), groupId, group.label, group.programmeName, id, "سلمى", startsOn, null, null, null, capacityOverrideReason)
            enrolmentsByGroup.getOrPut(groupId) { mutableListOf() }.add(e)
        }
        return GroupPlacement(fresh.size, studentIds.size - fresh.size)
    }
    override suspend fun endEnrolment(enrolmentId: String, effectiveOn: String, reason: String): GroupEnrolment {
        failIfSet("endEnrolment")
        for (list in enrolmentsByGroup.values) {
            val idx = list.indexOfFirst { it.id == enrolmentId }
            if (idx >= 0) {
                list[idx] = list[idx].copy(endsOn = effectiveOn, endedReason = reason)
                return list[idx]
            }
        }
        error("enrolment $enrolmentId not found")
    }
    override suspend fun transferStudent(
        studentId: String,
        fromGroupId: String,
        toGroupId: String,
        effectiveOn: String,
        reason: String,
        capacityOverrideReason: String?,
    ): GroupEnrolment {
        failIfSet("transferStudent")
        val target = groups.first { it.id == toGroupId }
        val e = GroupEnrolment(nextId("en"), toGroupId, target.label, target.programmeName, studentId, "سلمى", effectiveOn, null, null, fromGroupId, capacityOverrideReason)
        enrolmentsByGroup.getOrPut(toGroupId) { mutableListOf() }.add(e)
        return e
    }

    override suspend fun listTimetables(): List<TimetableSummary> { failIfSet("listTimetables"); return timetables.toList() }
    override suspend fun getTimetable(id: String): TimetableDetail { failIfSet("getTimetable"); return timetableDetails.getValue(id) }
    override suspend fun createTimetable(kind: String, label: String, effectiveFrom: String, effectiveTo: String?, cloneFromId: String?): TimetableSummary {
        failIfSet("createTimetable")
        val id = nextId("tt")
        val clonedSlots = cloneFromId?.let { timetableDetails[it]?.slots }.orEmpty().map { it.copy(timetableId = id) }
        val summary = TimetableSummary(id, kind, label, "draft", effectiveFrom, effectiveTo, cloneFromId, clonedSlots.size, null, null)
        timetables.add(0, summary)
        timetableDetails[id] = TimetableDetail(summary, clonedSlots, cloneFromId?.let { timetableDetails[it]?.weekOrder } ?: listOf(7, 1, 2, 3, 4))
        return summary
    }
    override suspend fun discardTimetable(id: String): TimetableSummary {
        failIfSet("discardTimetable")
        val idx = timetables.indexOfFirst { it.id == id }
        timetables[idx] = timetables[idx].copy(status = "discarded")
        return timetables[idx]
    }
    override suspend fun withdrawTimetable(id: String, reason: String): TimetableSummary {
        failIfSet("withdrawTimetable")
        val idx = timetables.indexOfFirst { it.id == id }
        timetables[idx] = timetables[idx].copy(status = "withdrawn")
        return timetables[idx]
    }
    override suspend fun addSlot(
        timetableId: String,
        groupId: String,
        weekday: Int,
        startTime: String,
        endTime: String,
        teacherId: String?,
        roomId: String?,
    ): SavedSlot {
        failIfSet("addSlot")
        val slot = TimetableSlot(nextId("sl"), nextId("sk"), timetableId, groupId, "الأولى أ", weekday, startTime, endTime, teacherId, "أمينة", roomId, "غرفة ١", 1)
        val cur = timetableDetails.getValue(timetableId)
        timetableDetails[timetableId] = cur.copy(slots = cur.slots + slot, summary = cur.summary.copy(slotCount = cur.slots.size + 1))
        return SavedSlot(slot, emptyList())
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
        failIfSet("updateSlot")
        for ((ttId, detail) in timetableDetails) {
            val idx = detail.slots.indexOfFirst { it.id == slotId }
            if (idx >= 0) {
                val cur = detail.slots[idx]
                val upd = cur.copy(
                    weekday = weekday ?: cur.weekday,
                    startTime = startTime ?: cur.startTime,
                    endTime = endTime ?: cur.endTime,
                    teacherId = teacherId ?: cur.teacherId,
                    roomId = roomId ?: cur.roomId,
                    revision = cur.revision + 1,
                )
                val next = detail.slots.toMutableList().apply { set(idx, upd) }
                timetableDetails[ttId] = detail.copy(slots = next)
                return SavedSlot(upd, emptyList())
            }
        }
        error("slot $slotId not found")
    }
    override suspend fun removeSlot(slotId: String, revision: Int) {
        failIfSet("removeSlot")
        for ((ttId, detail) in timetableDetails) {
            if (detail.slots.any { it.id == slotId }) {
                timetableDetails[ttId] = detail.copy(slots = detail.slots.filterNot { it.id == slotId })
                return
            }
        }
    }
    override suspend fun checkTimetable(id: String): TimetableCheck { failIfSet("checkTimetable"); return checkResult }
    override suspend fun previewTimetablePublish(id: String, replacesId: String?): PublishPreview {
        failIfSet("previewTimetablePublish")
        return publishPreview ?: error("publishPreview not set")
    }
    override suspend fun publishTimetable(id: String, replacesId: String?, confirmWithdrawnOneOffs: Boolean): Publication {
        failIfSet("publishTimetable")
        val queue = publications.values.firstOrNull()
        return when {
            queue != null && queue.size > 1 -> queue.removeAt(0)
            queue != null && queue.isNotEmpty() -> queue.first()
            else -> Publication("pub-1", "timetable", id, "رمضان", "المدير", "2026-12-01T08:00:00Z", "2026-12-06", "2026-12-27", "2026-12-20", null)
        }
    }
    override suspend fun getPublication(id: String): Publication {
        failIfSet("getPublication")
        val queue = publications[id] ?: error("publication $id not found")
        return if (queue.size > 1) queue.removeAt(0) else queue.first()
    }

    override suspend fun listSessions(from: String, to: String, groupId: String?): List<SessionView> { failIfSet("listSessions"); return sessions.toList() }
    override suspend fun listSessionChanges(status: String?): List<SessionChange> {
        failIfSet("listSessionChanges")
        return if (status == null) sessionChanges.toList() else sessionChanges.filter { it.status == status }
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
    ): SessionChange {
        failIfSet("draftSessionChange")
        val c = SessionChange(nextId("ch"), kind, "draft", reason, sessionId?.let { SessionChangeSession(it, GroupRef("g1", "الأولى أ"), sessionDate) }, null, "المدير", "2026-12-01T08:00:00Z")
        sessionChanges.add(c)
        return c
    }
    override suspend fun discardSessionChange(id: String): SessionChange {
        failIfSet("discardSessionChange")
        val idx = sessionChanges.indexOfFirst { it.id == id }
        sessionChanges[idx] = sessionChanges[idx].copy(status = "discarded")
        return sessionChanges[idx]
    }
    override suspend fun previewChangesPublish(sessionChangeIds: List<String>, calendarExceptionIds: List<String>): ChangesPreview {
        failIfSet("previewChangesPublish")
        return changesPreview ?: error("changesPreview not set")
    }
    override suspend fun publishChanges(sessionChangeIds: List<String>, calendarExceptionIds: List<String>, notifyFamilies: Boolean): ChangesPreview {
        failIfSet("publishChanges")
        sessionChanges.replaceAll { if (it.id in sessionChangeIds) it.copy(status = "published") else it }
        exceptions.replaceAll { if (it.id in calendarExceptionIds) it.copy(status = "published") else it }
        return changesPreview ?: error("changesPreview not set")
    }

    override suspend fun getMySessions(from: String, to: String): List<SessionView> { failIfSet("getMySessions"); return mySessions.toList() }
    override suspend fun getStudentSessions(studentId: String, from: String, to: String): List<SessionView> {
        failIfSet("getStudentSessions")
        return studentSessions[studentId] ?: throw ProblemException(ApiProblem(403, "forbidden", "لا تملك صلاحية الاطلاع"))
    }
    override suspend fun getOfficeToday(date: String?): OfficeToday {
        failIfSet("getOfficeToday")
        return officeToday ?: error("officeToday not set")
    }
    override suspend fun listSubjectSessions(subject: WeekSubject, from: String, to: String): List<SessionView> {
        failIfSet("listSubjectSessions")
        return subjectSessions[subject] ?: throw ProblemException(ApiProblem(403, "forbidden", "لا تملك صلاحية الاطلاع"))
    }
    override suspend fun getCalendarWeek(subject: WeekSubject, from: String, to: String): List<CalendarDay> { failIfSet("getCalendarWeek"); return calendarWeek.toList() }
    override suspend fun getTimetableProjection(timetableId: String, subject: WeekSubject, from: String, to: String): List<ProjectedSlot> {
        failIfSet("getTimetableProjection")
        return projections[timetableId] ?: throw ProblemException(ApiProblem(404, "not_found", "غير موجود"))
    }
}
