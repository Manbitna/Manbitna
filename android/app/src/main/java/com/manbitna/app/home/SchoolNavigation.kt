package com.manbitna.app.home

import java.security.MessageDigest

internal enum class SchoolPage {
    Home, Account, DemoMailbox, Inbox, NotificationCenter, Enquiry, FamilyThread,
    PeopleAdmin, Settings, Campuses, Grants, Audit, Support, MembershipManage,
    Students, Enrol, StudentRecord, EditStudent, Guardians, GuardianRecord, Duplicates,
    Import, ImportHistory, FamilyProfiles, ChildProfile, OwnStudentProfile,
    Staff, Employees, StaffDetail, OwnStaff, Groups, GroupDetail, Timetables, Timetable, Calendar, Changes, Today,
    ReportMyAbsence, MyAbsences, MyAbsence, OfficeAbsences, OfficeAbsence,
    PickAbsentTeacher, ReportTeacherAbsence, CoverDesk, CoverOptions, CoverHistory,
    AttendanceSettings, Outstanding, PupilAttendance, ReleaseQueue, AbsentPupils, CallGuardian,
    // 061: teachers on paper.
    Paper,
    Registers, Register, Correction, FamilyAttendance, FamilyWeek, SubjectWeek,
    // 022: global search, tuition desk (006), guardian statement, inventory (021).
    Search, School, Tuition, TuitionCharge, TuitionPayer, RecordPayment, ReversePayment, Statement, Inventory,
    // 030: the suggestion box.
    Suggestions,
    // 028: the office week agenda.
    Week,
    // 028: the card scanner at the entrance.
    Scan,
    // 031: school conversations.
    Conversations, ConversationDetail,
    // 029: one pupil's progress, and the class recitation sheet of a group.
    StudentProgress, Recitation,
    // 005 FR-033: a child-specific notice, opened from Home, the child's page or a push, outside الرسائل.
    ChildItem,
    // 039: the extra-session form (id = session when editing, relatedId = group to prefill and lock, date), the direction's list (id opens its sheet), and the session types.
    ExtraSessionForm, ExtraSessions, ExtraSessionTypes,
    // 038: a presence request (guardian detail or office tracking), a group request, and the office compose.
    PresenceRequest, PresenceGroup, PresenceCompose,
    // 038: a dated session's cancel confirmation; after it, calling the guardians and restoring (id = session).
    SessionCancellation,
    // 047: school activities; Supervision is one activity as its supervisor reads it (id = activity).
    Activities, Supervision,
    // 040 behaviour notes: the director's feed «ملاحظات السلوك» and the teacher's «ملاحظاتي»; with an id, one note.
    BehaviourNotes, MyBehaviourNotes,
    // 051: «إدارة المدرسة».
    Admin,
    // 059: a pupil's announced absences, for a verified guardian and the office (id = pupil).
    PupilAbsences,
}

/** Route arguments are identifiers or ISO dates, never profiles, phone numbers, or drafts. */
internal data class SchoolRoute(
    val page: SchoolPage,
    val id: String? = null,
    val relatedId: String? = null,
    val date: String? = null,
    /**
     * 044: what a Spotlight row asks its page to start with (a pupil to highlight, an amount, a composer audience).
     * Never saved with the stack, so a restored page opens plain (FR-020).
     */
    val prefill: Map<String, String> = emptyMap(),
) {
    val requiredId: String get() = requireNotNull(id)

    fun hasRequiredArguments(): Boolean = when (page) {
        SchoolPage.MembershipManage, SchoolPage.Correction -> id != null && relatedId != null
        SchoolPage.CoverOptions -> id != null && relatedId != null && date != null
        // 019: id is the subject, relatedId its kind (group, teacher, room or student), date the week shown.
        SchoolPage.SubjectWeek -> id != null && SubjectKindRoute.of(relatedId) != null
        SchoolPage.FamilyThread, SchoolPage.StudentRecord, SchoolPage.EditStudent, SchoolPage.GuardianRecord,
        SchoolPage.ChildProfile, SchoolPage.StaffDetail, SchoolPage.GroupDetail, SchoolPage.Timetable,
        SchoolPage.MyAbsence, SchoolPage.OfficeAbsence, SchoolPage.ReportTeacherAbsence,
        SchoolPage.CoverHistory, SchoolPage.PupilAttendance, SchoolPage.CallGuardian, SchoolPage.Register,
        SchoolPage.TuitionPayer, SchoolPage.RecordPayment, SchoolPage.TuitionCharge,
        SchoolPage.ConversationDetail, SchoolPage.StudentProgress, SchoolPage.Recitation, SchoolPage.ChildItem,
        SchoolPage.PresenceRequest, SchoolPage.PresenceGroup, SchoolPage.PresenceCompose, SchoolPage.SessionCancellation, SchoolPage.Supervision,
        SchoolPage.PupilAbsences -> id != null
        SchoolPage.ReversePayment -> id != null && relatedId != null
        else -> true
    }
}

/** Mirrors the capabilities for the corresponding API reads. Record-level checks stay server-side. */
internal data class SchoolAccess(
    val role: String,
    val permissions: Collection<String>,
    val verifiedCoverCoordinator: Boolean = false,
    /** 030: the school offers this person the box; decides the navigation entry only, the server gates the page. */
    val suggestionBox: Boolean = false,
    /** 028: `/me/scan-capabilities` says this person may scan at the entrance; the server checks again on every scan. */
    val scanEntrance: Boolean = false,
    /** 028: and may scan inside a register. */
    val scanSession: Boolean = false,
    /** 061 FR-004: the school has a teacher on paper, as the menu counts say; decides the menu entry only. */
    val paperTeachers: Boolean = false,
) {
    val office: Boolean get() = role == "director" || role == "administrator"
    val canInvite: Boolean get() = office && "manage_roles" in permissions
    val contacts: Boolean get() = "contact_visibility" in permissions
    val coverDesk: Boolean get() = office || role == "teacher" && verifiedCoverCoordinator
    private val family: Boolean get() = role == "guardian" || role == "student"
    /** Tuition follows the policy: a finance-capable role holding the `tuition` grant (006 FR-001). */
    private val tuition: Boolean get() = (office || role == "finance_officer") && "tuition" in permissions
    private val directory: Boolean get() = office || role == "teacher" || role == "finance_officer" && "tuition" in permissions

    fun allows(page: SchoolPage): Boolean = when (page) {
        SchoolPage.Home, SchoolPage.Account, SchoolPage.DemoMailbox -> true
        SchoolPage.Inbox -> role != "operator"
        SchoolPage.NotificationCenter -> office
        SchoolPage.School, SchoolPage.Admin -> office
        SchoolPage.PeopleAdmin, SchoolPage.Settings, SchoolPage.Campuses, SchoolPage.Grants,
        SchoolPage.Audit, SchoolPage.Support, SchoolPage.MembershipManage -> office && "manage_roles" in permissions
        SchoolPage.Students, SchoolPage.StudentRecord -> directory
        SchoolPage.Enrol, SchoolPage.EditStudent, SchoolPage.Guardians, SchoolPage.GuardianRecord,
        SchoolPage.Duplicates, SchoolPage.Import, SchoolPage.ImportHistory,
        SchoolPage.Staff, SchoolPage.Employees, SchoolPage.StaffDetail, SchoolPage.Timetables, SchoolPage.Timetable, SchoolPage.Calendar,
        SchoolPage.Changes, SchoolPage.Today, SchoolPage.PickAbsentTeacher,
        SchoolPage.AttendanceSettings, SchoolPage.Outstanding, SchoolPage.ReleaseQueue, SchoolPage.AbsentPupils, SchoolPage.Paper -> office
        SchoolPage.Week -> office || role == "teacher"
        SchoolPage.Groups, SchoolPage.GroupDetail, SchoolPage.Register, SchoolPage.Correction,
        SchoolPage.PupilAttendance, SchoolPage.SubjectWeek -> office || role == "teacher"
        // Only a teacher assigned to the group; the server checks (029 FR-021).
        SchoolPage.Recitation -> role == "teacher"
        SchoolPage.OwnStaff -> role == "teacher" || role == "finance_officer"
        SchoolPage.Registers, SchoolPage.ReportMyAbsence,
        SchoolPage.MyAbsences, SchoolPage.MyAbsence -> role == "teacher"
        // 044: the coordinator reports a colleague's absence too, as the server offers it.
        SchoolPage.OfficeAbsences, SchoolPage.OfficeAbsence, SchoolPage.CoverDesk, SchoolPage.ReportTeacherAbsence,
        SchoolPage.CoverOptions, SchoolPage.CoverHistory -> coverDesk
        SchoolPage.CallGuardian -> office && contacts
        SchoolPage.FamilyProfiles, SchoolPage.ChildProfile, SchoolPage.ChildItem -> role == "guardian"
        SchoolPage.OwnStudentProfile -> role == "student"
        SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek, SchoolPage.Enquiry, SchoolPage.FamilyThread -> family
        SchoolPage.Search -> role != "operator"
        SchoolPage.Tuition, SchoolPage.TuitionCharge, SchoolPage.TuitionPayer, SchoolPage.RecordPayment, SchoolPage.ReversePayment -> tuition
        SchoolPage.Statement -> role == "guardian"
        SchoolPage.Inventory -> office
        SchoolPage.Activities -> office
        SchoolPage.Supervision -> role != "student" && role != "operator"
        SchoolPage.Suggestions -> role != "student" && role != "operator"
        SchoolPage.Scan -> scanEntrance && (office || role == "teacher")
        SchoolPage.Conversations, SchoolPage.ConversationDetail -> role != "student" && role != "operator"
        SchoolPage.StudentProgress -> office || role == "teacher" || role == "guardian" || role == "student"
        SchoolPage.ExtraSessionForm -> office || role == "teacher"
        SchoolPage.ExtraSessions, SchoolPage.ExtraSessionTypes -> office
        // 038 FR-005: only the director and administrators handle requests; a guardian reads their own.
        SchoolPage.PresenceRequest -> office || role == "guardian"
        // 059 FR-012: which guardian, the server says on the page.
        SchoolPage.PupilAbsences -> office || role == "guardian"
        SchoolPage.PresenceGroup, SchoolPage.PresenceCompose -> office
        // FR-048, FR-049: which sessions, the server says on the page.
        SchoolPage.SessionCancellation -> office || role == "teacher"
        // 040 behaviour notes: the direction is the Director role only, never administrators (FR-019). A teacher reaches
        // this page only with a note id (attention card or staff alert for her own note); the server checks the note.
        SchoolPage.BehaviourNotes -> role == "director" || role == "teacher"
        SchoolPage.MyBehaviourNotes -> role == "teacher"
    }

    fun awaitsCoordinator(page: SchoolPage): Boolean =
        role == "teacher" && !allows(page) && copy(verifiedCoverCoordinator = true).allows(page)
}

/** A subject kind as a route argument: the lower-case name, read back strictly. */
internal object SubjectKindRoute {
    fun name(kind: com.manbitna.app.api.SubjectKind): String = kind.name.lowercase()
    fun of(value: String?): com.manbitna.app.api.SubjectKind? = com.manbitna.app.api.SubjectKind.entries.firstOrNull { name(it) == value }
}

/** [root]: a page of an entry, so it shows the entry's tabs (051 FR-014). */
internal data class SchoolEntry(val key: Int, val route: SchoolRoute, val root: Boolean = false)

/**
 * The scope uses the exact session, not just a role: returning to the same school with another
 * account or a new session cannot load the old navigation or its form state.
 */
internal fun navigationScope(session: String, schoolId: String, membershipId: String, role: String): String {
    val digest = MessageDigest.getInstance("SHA-256").digest(session.toByteArray())
    return "${digest.joinToString("") { "%02x".format(it.toInt() and 0xff) }}/$schoolId/$membershipId/$role"
}

internal class SchoolNavigation private constructor(
    private val scope: String,
    val entries: List<SchoolEntry>,
    private val nextKey: Int,
) {
    constructor(scope: String) : this(scope, listOf(SchoolEntry(0, SchoolRoute(SchoolPage.Home))), 1)

    val current: SchoolEntry get() = entries.last()
    val hasPrevious: Boolean get() = entries.size > 1

    /** Reached from the bottom bar or the side menu, so its header has no back (028 M01). */
    val atTop: Boolean get() = current.root && entries.size == 2

    fun push(route: SchoolRoute): SchoolNavigation =
        if (current.route == route || !route.hasRequiredArguments()) this
        else SchoolNavigation(scope, entries + SchoolEntry(nextKey, route), nextKey + 1)

    /**
     * A top-level destination (bottom bar, side menu): the stack becomes the home and that page, so Back
     * from it returns to the home and switching never builds a long stack (022 FR-003). A row of «المدرسة»,
     * or a tab of the entry it opened, is [withinSchool]: the hub stays below, so Back returns to it (051 US3).
     */
    fun jump(route: SchoolRoute, withinSchool: Boolean = false): SchoolNavigation {
        val home = entries.first()
        val below = if (withinSchool && entries.getOrNull(1)?.route?.page == SchoolPage.School) entries.take(2) else listOf(home)
        return when {
            route.page == SchoolPage.Home -> if (entries.size == 1) this else SchoolNavigation(scope, listOf(home), nextKey)
            !route.hasRequiredArguments() || entries.size == below.size + 1 && current.root && current.route == route -> this
            else -> SchoolNavigation(scope, below + SchoolEntry(nextKey, route, root = true), nextKey + 1)
        }
    }

    fun pop(): SchoolNavigation =
        if (hasPrevious) SchoolNavigation(scope, entries.dropLast(1), nextKey) else this

    fun save(): ArrayList<String> = arrayListOf(scope, nextKey.toString()).apply {
        entries.forEach { (key, route, root) ->
            add(key.toString())
            add(route.page.name)
            add(route.id.orEmpty())
            add(route.relatedId.orEmpty())
            add(route.date.orEmpty())
            add(if (root) "1" else "")
        }
    }

    companion object {
        /** [live] wins while it still matches [saved]: it alone holds the prefills (044). */
        fun restore(scope: String, saved: List<String>, live: SchoolNavigation? = null): SchoolNavigation {
            if (live != null && live.scope == scope && live.save() == saved) return live
            val args = saved.drop(2)
            if (saved.firstOrNull() != scope || args.isEmpty() || args.size % 6 != 0) return SchoolNavigation(scope)
            val nextKey = saved[1].toIntOrNull() ?: return SchoolNavigation(scope)
            val entries = args.chunked(6).map { fields ->
                val (key, page, id, relatedId, date) = fields
                val destination = SchoolPage.entries.firstOrNull { it.name == page } ?: return SchoolNavigation(scope)
                val sequence = key.toIntOrNull() ?: return SchoolNavigation(scope)
                SchoolEntry(sequence, SchoolRoute(destination, id.ifEmpty { null }, relatedId.ifEmpty { null }, date.ifEmpty { null }), root = fields[5] == "1")
            }
            if (entries.first().route.page != SchoolPage.Home || entries.first().key != 0 ||
                entries.last().key >= nextKey || entries.zipWithNext().any { (a, b) -> a.key >= b.key }
            ) return SchoolNavigation(scope)
            if (entries.any { !it.route.hasRequiredArguments() }) return SchoolNavigation(scope)
            return SchoolNavigation(scope, entries, nextKey)
        }
    }
}

/** Identifies one live form instance, separately from the serializable navigation stack. */
internal class ScopedEntryDrafts {
    private var scope: String? = null
    private val drafts = mutableMapOf<Pair<Int, String>, Any>()

    fun selectScope(next: String?) {
        if (next == scope) return
        drafts.clear()
        scope = next
    }

    fun drop(entry: Int) {
        drafts.keys.removeAll { it.first == entry }
    }

    @Suppress("UNCHECKED_CAST")
    fun <T : Any> remember(draftScope: String, entry: Int, name: String, create: () -> T): T {
        selectScope(draftScope)
        return drafts.getOrPut(entry to name, create) as T
    }
}
