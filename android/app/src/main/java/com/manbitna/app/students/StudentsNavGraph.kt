package com.manbitna.app.students

import com.manbitna.app.home.rememberKept
import com.manbitna.app.api.SubjectKind
import com.manbitna.app.home.subjectWeek
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.family.ChildProfileScreen
import com.manbitna.app.guardians.GuardianListScreen
import com.manbitna.app.guardians.GuardianRecordScreen
import com.manbitna.app.home.SchoolAccess
import com.manbitna.app.inbox.ChildItemsSource
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute
import com.manbitna.app.home.family.FamilyHomeScreen
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.home.studentRequest
import com.manbitna.app.imports.ImportHistoryScreen
import com.manbitna.app.imports.ImportWizardScreen
import com.manbitna.app.imports.ImportWizardViewModel

internal val studentPages = setOf(
    SchoolPage.Students, SchoolPage.Enrol, SchoolPage.StudentRecord, SchoolPage.EditStudent,
    SchoolPage.Guardians, SchoolPage.GuardianRecord, SchoolPage.Duplicates,
    SchoolPage.Import, SchoolPage.ImportHistory, SchoolPage.FamilyProfiles,
    SchoolPage.ChildProfile, SchoolPage.OwnStudentProfile,
)

/** The guardians still to verify after this one, in the order of the list that opened it (FR-032). */
private const val VERIFY_QUEUE = "queue"

private fun verifyQueue(next: List<String>) = mapOf(VERIFY_QUEUE to next.joinToString(","))

/** Feature 002 routes use the same scoped Back stack as the role shell. */
@Composable
internal fun StudentsNavGraph(
    api: StudentsApi,
    /** The groups a pupil can be put in (FR-024). */
    groups: com.manbitna.app.api.SchedulingApi,
    membershipId: String,
    access: SchoolAccess,
    route: SchoolRoute,
    open: (SchoolRoute) -> Unit,
    back: () -> Unit,
    replace: (SchoolRoute) -> Unit,
    modifier: Modifier = Modifier,
    childItems: ChildItemsSource? = null,
    presence: com.manbitna.app.presence.PresenceApi? = null,
    // 040 behaviour notes: the student page's «السلوك» tab for teachers and directors.
    behaviour: com.manbitna.app.api.BehaviourNotesApi? = null,
    timezone: String? = null,
    // 046: the selection print of the lists.
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray = { _, _ -> ByteArray(0) },
    source: com.manbitna.app.followup.QueueSource,
    /** 006 FR-019: what is owed for the pupil, for holders of the tuition permission only. */
    balance: (@Composable (studentId: String) -> Unit)? = null,
    absences: com.manbitna.app.api.AbsenceNoticesApi? = null,
    currency: String = "",
) {
    if (!access.allows(route.page)) return
    when (route.page) {
        SchoolPage.Students -> StudentDirectoryScreen(
            list = rememberScreenDraft("students") { StudentDirectoryList(api, membershipId, route.prefill) },
            api = api,
            groups = groups,
            membershipId = membershipId,
            isOffice = access.office,
            hasContactVisibility = access.contacts,
            print = print,
            onOpenStudent = { open(SchoolRoute(SchoolPage.StudentRecord, it)) },
            onEnrolStudent = { open(SchoolRoute(SchoolPage.Enrol)) },
            onOpenImport = { open(SchoolRoute(SchoolPage.Import)) },
            onOpenDuplicates = { open(SchoolRoute(SchoolPage.Duplicates)) },
            onRequestPresence = if (access.allows(SchoolPage.PresenceCompose)) ({ open(SchoolRoute(SchoolPage.PresenceCompose, it)) }) else null,
            onEditStudent = if (access.office) ({ open(SchoolRoute(SchoolPage.EditStudent, it)) }) else null,
            onBack = back,
            modifier = modifier,
        )
        SchoolPage.Enrol -> {
            val vm = rememberScreenDraft("enrol") {
                EnrolStudentViewModel(api, membershipId, canEnterPhone = access.contacts, canInvite = access.canInvite)
            }
            EnrolStudentScreen(
                viewModel = vm,
                groups = groups,
                onEnrolled = { replace(SchoolRoute(SchoolPage.StudentRecord, it.studentId)) },
                onOpenExistingStudent = { open(SchoolRoute(SchoolPage.StudentRecord, it)) },
                onBack = back,
                modifier = modifier,
            )
        }
        SchoolPage.StudentRecord -> StudentRecordScreen(
            api = api,
            groups = groups,
            membershipId = membershipId,
            studentId = route.requiredId,
            initialTab = route.relatedId ?: "overview",
            onEditStudent = { open(SchoolRoute(SchoolPage.EditStudent, it.studentId)) },
            onOpenGuardian = if (access.office) ({ open(SchoolRoute(SchoolPage.GuardianRecord, it)) }) else null,
            onOpenAttendance = if (access.allows(SchoolPage.PupilAttendance)) {
                { open(SchoolRoute(SchoolPage.PupilAttendance, route.requiredId)) }
            } else null,
            onOpenTimetable = if (access.allows(SchoolPage.SubjectWeek)) {
                { open(subjectWeek(SubjectKind.Student, route.requiredId)) }
            } else null,
            onOpenProgress = if (access.allows(SchoolPage.StudentProgress)) {
                { open(SchoolRoute(SchoolPage.StudentProgress, route.requiredId)) }
            } else null,
            onRequestPresence = if (access.allows(SchoolPage.PresenceCompose)) {
                { guardian -> open(SchoolRoute(SchoolPage.PresenceCompose, route.requiredId, guardian)) }
            } else null,
            presenceBanner = presence?.takeIf { access.allows(SchoolPage.PresenceCompose) }?.let { api ->
                {
                    com.manbitna.app.presence.PresenceRecordBanner(api, route.requiredId) { open(SchoolRoute(SchoolPage.PresenceRequest, it)) }
                }
            },
            // 040 behaviour notes: a note opens in the reader's own notes page (feed for a director, «ملاحظاتي» for a teacher).
            behaviourTab = behaviour?.let { notes ->
                val page = if (access.role == "director") SchoolPage.BehaviourNotes else SchoolPage.MyBehaviourNotes
                if (!access.allows(page)) null else { student ->
                    com.manbitna.app.behaviour.StudentBehaviourTab(
                        notes, student.studentId, student.displayName, access.role == "director", timezone,
                        onOpenNote = { open(SchoolRoute(page, it)) },
                    )
                }
            },
            balance = balance?.takeIf { access.allows(SchoolPage.Tuition) }?.let { block -> { block(route.requiredId) } },
            onBack = back,
            modifier = modifier,
        )
        SchoolPage.EditStudent -> {
            val studentId = route.requiredId
            var result by remember(studentId) { mutableStateOf<ApiResult<StudentDetail>?>(null) }
            LaunchedEffect(api, membershipId, studentId) { result = studentRequest { api.getStudent(membershipId, studentId) } }
            when (val loaded = result) {
                is ApiResult.Ok -> if (loaded.value.permissions.canEdit) {
                    EditStudentScreen(api, membershipId, loaded.value, { back() }, back, modifier)
                } else {
                    Text(stringResource(R.string.problem_forbidden), modifier)
                }
                is ApiResult.Err -> Text(loaded.problem.title, modifier)
                null -> CircularProgressIndicator(modifier)
            }
        }
        SchoolPage.Guardians -> GuardianListScreen(
            api, membershipId, access.contacts, route.prefill["view"],
            { id, next -> open(SchoolRoute(SchoolPage.GuardianRecord, id, prefill = next?.let(::verifyQueue).orEmpty())) },
            back, modifier, print = print,
        )
        SchoolPage.GuardianRecord -> GuardianRecordScreen(
            api = api,
            membershipId = membershipId,
            guardianId = route.requiredId,
            hasContactVisibility = access.contacts,
            onOpenStudent = { open(SchoolRoute(SchoolPage.StudentRecord, it)) },
            currency = currency,
            queue = route.prefill[VERIFY_QUEUE]?.split(',')?.filter { it.isNotEmpty() },
            onNext = { next -> next.firstOrNull()?.let { replace(SchoolRoute(SchoolPage.GuardianRecord, it, prefill = verifyQueue(next.drop(1)))) } ?: back() },
            onOpenGuardian = { replace(SchoolRoute(SchoolPage.GuardianRecord, it)) },
            onBack = back,
            modifier = modifier,
        )
        SchoolPage.Duplicates -> {
            val vm = rememberKept("duplicates", api, membershipId) { DuplicatesViewModel(api, membershipId) }
            DuplicatesScreen(vm, { open(SchoolRoute(SchoolPage.StudentRecord, it)) }, back, modifier)
        }
        SchoolPage.Import -> {
            val vm = rememberScreenDraft("import") { ImportWizardViewModel(api, membershipId, withPhone = access.contacts) }
            LaunchedEffect(vm, route.id) { route.id?.let { studentRequest { vm.resumeBatch(it) } } }
            ImportWizardScreen(
                vm, { open(SchoolRoute(SchoolPage.ImportHistory)) }, back, modifier,
                onOpenCreated = { open(SchoolRoute(SchoolPage.Students, prefill = mapOf("import" to it))) },
                onOpenStudent = { open(SchoolRoute(SchoolPage.StudentRecord, it)) },
                onVerifyGuardians = { open(SchoolRoute(SchoolPage.Guardians, prefill = mapOf("view" to "identity"))) },
            )
        }
        SchoolPage.ImportHistory -> ImportHistoryScreen(
            source, { open(SchoolRoute(SchoolPage.Import, it)) }, back, modifier,
        )
        SchoolPage.FamilyProfiles -> FamilyHomeScreen(
            api = api,
            membershipId = membershipId,
            onOpenChild = { open(SchoolRoute(SchoolPage.ChildProfile, it)) },
            onBack = back,
            modifier = modifier,
        )
        SchoolPage.ChildProfile, SchoolPage.OwnStudentProfile -> ChildProfileScreen(
            api, membershipId, route.id, back, modifier,
            onOpenProgress = if (access.allows(SchoolPage.StudentProgress)) {
                { open(SchoolRoute(SchoolPage.StudentProgress, it)) }
            } else null,
            childItems = childItems,
            onOpenChildItem = { open(SchoolRoute(SchoolPage.ChildItem, it)) },
            absences = absences,
            onOpenAbsences = { route.id?.let { open(SchoolRoute(SchoolPage.PupilAbsences, it)) } },
        )
        else -> error("Not a student destination: ${route.page}")
    }
}
