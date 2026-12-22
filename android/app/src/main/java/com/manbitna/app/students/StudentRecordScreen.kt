package com.manbitna.app.students

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.GuardianLinkView
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.guardians.AddGuardianSheet
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbLink
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbProfilePortrait
import com.manbitna.app.ui.components.MbProfilePhotoEditor
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbTabs
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/**
 * Student record screen (002 T046, T103, T116; US1, US2, US4, US5):
 * Overview, Guardians (with two-tap CallSheet, LinkSheets, reorder and AddGuardianSheet),
 * Groups (read-only memberships from feature 003 with transfer callback), and History tabs,
 * plus StatusSheet for activate/withdraw/graduate/re-enrol.
 */
@Composable
fun StudentRecordScreen(
    api: StudentsApi,
    membershipId: String,
    studentId: String,
    onEditStudent: (StudentDetail) -> Unit,
    onOpenGuardian: ((String) -> Unit)?,
    onTransferGroup: ((groupEnrolmentId: String) -> Unit)? = null,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    onOpenAttendance: (() -> Unit)? = null,
    onOpenTimetable: (() -> Unit)? = null,
    onOpenProgress: (() -> Unit)? = null,
    /**
     * 038 FR-022: the band action «طلب حضور وليّ الأمر» (null: the default recipients) and each guardian row's
     * «اطلب الحضور» (that guardian only), for request handlers only.
     */
    onRequestPresence: ((guardianId: String?) -> Unit)? = null,
    /** 038 FR-022: the running-request banner with «ردود الأولياء», for request handlers only. */
    presenceBanner: (@Composable () -> Unit)? = null,
    // 040 behaviour notes: the «السلوك» tab's content (FR-004); null hides the tab.
    behaviourTab: (@Composable (StudentDetail) -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var detail by rememberKept("student", studentId) { mutableStateOf<StudentDetail?>(null) }
    var error by rememberKept("student-error", studentId) { mutableStateOf<String?>(null) }
    var selectedTab by rememberSaveable(studentId) { mutableStateOf("overview") }
    val scope = rememberCoroutineScope()
    var callTarget by remember { mutableStateOf<GuardianLinkView?>(null) }
    var changeTarget by remember { mutableStateOf<GuardianLinkView?>(null) }
    var endTarget by remember { mutableStateOf<GuardianLinkView?>(null) }
    var showAddGuardian by remember { mutableStateOf(false) }
    var statusTarget by remember { mutableStateOf<StudentStatus?>(null) }
    val linkVm = remember(api, membershipId) { LinkSheetsViewModel(api, membershipId) }
    val statusVm = remember(api, membershipId) { StatusSheetViewModel(api, membershipId) }

    LoadEffect("student", studentId, failed = { error != null }) {
        when (val r = studentRequest { api.getStudent(membershipId, studentId) }) {
            is ApiResult.Ok -> { detail = r.value; error = null }
            is ApiResult.Err -> error = r.problem.title
        }
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        val current = detail
        MbTopBar(
            title = current?.displayName ?: stringResource(R.string.students_directory_title),
            subtitle = current?.let { "\u2066${it.schoolNumber}\u2069" },
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
            actions = if (current?.permissions?.canEdit == true) {
                {
                    MbIconButton(
                        icon = R.drawable.ic_pencil,
                        contentDescription = stringResource(R.string.students_edit_action),
                        onClick = { onEditStudent(current) },
                    )
                }
            } else {
                null
            },
        )

        if (error != null) {
            MbBanner(kind = MbBannerKind.Error, text = error!!, modifier = Modifier.padding(space.s4))
        }
        if (error == null && current == null) MbSkeleton(modifier = Modifier.padding(space.s4))

        if (current != null) {
            MbProfilePortrait(current.displayName, current.photo, Modifier.padding(horizontal = space.s4))
            if (current.permissions.canEdit && selectedTab == "overview") {
                Column(Modifier.padding(horizontal = space.s4)) {
                    MbProfilePhotoEditor(current.photo != null) { photo ->
                        error = null
                        when (val update = studentRequest { api.updateStudentPhoto(membershipId, studentId, photo) }) {
                            is ApiResult.Ok -> when (val refreshed = studentRequest { api.getStudent(membershipId, studentId) }) {
                                is ApiResult.Ok -> { detail = refreshed.value; true }
                                is ApiResult.Err -> { error = refreshed.problem.title; false }
                            }
                            is ApiResult.Err -> { error = update.problem.title; false }
                        }
                    }
                }
            }
            // Header chips & status transitions
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s2),
                horizontalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                MbStatusChip(
                    kind = MbStatusKind.Neutral,
                    label = stringResource(StudentLabels.status(current.status, current.sex)),
                )
                if (current.adultLearner) {
                    MbStatusChip(kind = MbStatusKind.Neutral, label = stringResource(R.string.students_adult_chip))
                }
            }

            // Attendance and timetable come first: what the office opens a pupil for (028 M08).
            if (onOpenAttendance != null || onOpenTimetable != null) {
                Row(Modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s1), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                    onOpenAttendance?.let { MbButton(stringResource(R.string.pupil_attendance_title), it, Modifier.weight(1f)) }
                    onOpenTimetable?.let { MbButton(stringResource(R.string.subject_timetable_action), it, Modifier.weight(1f), variant = MbButtonVariant.Secondary) }
                }
            }
            // 029: the pupil's results, absences and the two maps of the Qur'an, read only.
            onOpenProgress?.let {
                MbButton(
                    stringResource(R.string.progress_open), it, Modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s1),
                    variant = MbButtonVariant.Tinted, icon = R.drawable.ic_book_open,
                )
            }

            presenceBanner?.invoke()
            onRequestPresence?.let { request ->
                MbButton(
                    stringResource(R.string.presence_app_compose_title), { request(null) }, Modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s1),
                    variant = MbButtonVariant.Secondary,
                )
            }

            MbTabs(
                tabs = listOf(
                    MbTabItem("overview", stringResource(R.string.students_tab_overview)),
                    MbTabItem("guardians", stringResource(R.string.students_tab_guardians)),
                    MbTabItem("groups", stringResource(R.string.students_tab_groups)),
                    MbTabItem("history", stringResource(R.string.students_tab_history)),
                ) + (if (behaviourTab != null) listOf(MbTabItem("behaviour", stringResource(R.string.behaviour_tab))) else emptyList()) + // 040 behaviour notes
                    if (current.permissions.canEdit) listOf(MbTabItem("manage", stringResource(R.string.students_tab_manage))) else emptyList(),
                selectedId = selectedTab,
                onSelect = { selectedTab = it },
            )

            Column(
                modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()),
            ) {
                when (selectedTab) {
                    "overview" -> {
                        OverviewTab(current)
                    }
                    "guardians" -> GuardiansTab(
                        detail = current,
                        onCall = { callTarget = it },
                        onOpenGuardian = onOpenGuardian,
                        onRequestPresence = onRequestPresence,
                        onAddGuardian = { showAddGuardian = true },
                        onChangeLink = { changeTarget = it },
                        onEndLink = { endTarget = it },
                        onMove = { idx, delta ->
                            scope.launch {
                                studentRequest { linkVm.moveGuardian(current.studentId, current.guardians, idx, delta) }
                                linkVm.uiState.updatedStudent?.let { detail = it }
                            }
                        },
                    )
                    "groups" -> GroupsTab(detail = current, onTransfer = onTransferGroup)
                    "behaviour" -> behaviourTab?.invoke(current) // 040 behaviour notes
                    "history" -> HistoryTab(api = api, membershipId = membershipId, studentId = current.studentId)
                    // Graduation and withdrawal confirm by name in the status sheet (002).
                    "manage" -> Column(Modifier.padding(vertical = space.s2)) {
            run {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s1),
                            horizontalArrangement = Arrangement.spacedBy(space.s2),
                        ) {
                            statusVm.allowedTargets(current.status).forEach { target ->
                                val label = when {
                                    current.status == StudentStatus.Applicant && target == StudentStatus.Enrolled -> R.string.status_activate
                                    current.status == StudentStatus.Applicant && target == StudentStatus.Withdrawn -> R.string.status_decline
                                    target == StudentStatus.Withdrawn -> R.string.status_withdraw
                                    target == StudentStatus.Graduated -> R.string.status_graduate
                                    else -> R.string.status_reenrol
                                }
                                MbButton(
                                    text = stringResource(label),
                                    variant = if (target == StudentStatus.Withdrawn) MbButtonVariant.Danger else MbButtonVariant.Secondary,
                                    onClick = { statusTarget = target },
                                )
                            }
                        }
                    }
                    }
                }
            }
        }
    }

    val current = detail
    if (current != null && callTarget != null) {
        CallSheet(
            guardian = callTarget!!,
            studentSex = current.sex,
            onDismiss = { callTarget = null },
        )
    }
    if (current != null && showAddGuardian) {
        AddGuardianSheet(
            api = api,
            membershipId = membershipId,
            studentId = current.studentId,
            canEnterPhone = current.permissions.canViewContacts,
            onAdded = { updated ->
                detail = updated
                showAddGuardian = false
            },
            onDismiss = { showAddGuardian = false },
        )
    }
    if (current != null && changeTarget != null) {
        ChangeLinkSheet(
            viewModel = linkVm,
            studentId = current.studentId,
            link = changeTarget!!,
            onUpdated = { updated ->
                detail = updated
                changeTarget = null
            },
            onDismiss = { changeTarget = null },
        )
    }
    if (current != null && endTarget != null) {
        EndLinkSheet(
            viewModel = linkVm,
            studentId = current.studentId,
            link = endTarget!!,
            onUpdated = { updated ->
                detail = updated
                endTarget = null
            },
            onDismiss = { endTarget = null },
        )
    }
    if (current != null && statusTarget != null) {
        StatusSheet(
            viewModel = statusVm,
            student = current,
            targetStatus = statusTarget!!,
            onUpdated = { updated ->
                detail = updated
                statusTarget = null
            },
            onDismiss = { statusTarget = null },
        )
    }
}

@Composable
private fun OverviewTab(detail: StudentDetail) {
    val space = LocalMbSpacing.current
    val rows = buildList {
        add(MbDetailRow(stringResource(R.string.students_detail_school_number), detail.schoolNumber, ltrValue = true))
        detail.nameAr?.let { add(MbDetailRow(stringResource(R.string.students_detail_name), it)) }
        detail.nameLatin?.let { add(MbDetailRow(stringResource(R.string.students_detail_latin), it, ltrValue = true)) }
        detail.sex?.let { add(MbDetailRow(stringResource(R.string.students_detail_sex), stringResource(StudentLabels.sex(it)))) }
        detail.dateOfBirth?.let { add(MbDetailRow(stringResource(R.string.students_detail_dob), it, ltrValue = true)) }
        val statusText = stringResource(StudentLabels.status(detail.status, detail.sex))
        val since = detail.statusSince?.let { " · " + stringResource(R.string.students_status_since, it) }.orEmpty()
        add(MbDetailRow(stringResource(R.string.students_detail_status), statusText + since))
    }
    MbDetails(rows = rows, modifier = Modifier.padding(space.s4))
}

@Composable
private fun GuardiansTab(
    detail: StudentDetail,
    onCall: (GuardianLinkView) -> Unit,
    onOpenGuardian: ((String) -> Unit)?,
    onRequestPresence: ((String?) -> Unit)?,
    onAddGuardian: () -> Unit,
    onChangeLink: (GuardianLinkView) -> Unit,
    onEndLink: (GuardianLinkView) -> Unit,
    onMove: (Int, Int) -> Unit,
) {
    val space = LocalMbSpacing.current
    Column(modifier = Modifier.fillMaxWidth()) {
        if (detail.permissions.canEdit) {
            MbButton(
                text = stringResource(R.string.guardians_add_action),
                variant = MbButtonVariant.Secondary,
                onClick = onAddGuardian,
                modifier = Modifier.padding(space.s4),
            )
        }
        if (detail.guardians.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.guardians_empty))
            return
        }
        detail.guardians.forEachIndexed { idx, g ->
            val relLabel = stringResource(StudentLabels.relationship(g.relationship, detail.sex))
            val secondary = buildList {
                add(relLabel)
                add(stringResource(R.string.guardians_priority_label, g.priority.toString()))
                if (g.flags?.isPayer == true) add(stringResource(R.string.guardians_flag_payer))
                if (g.verification?.verified == true) add(stringResource(R.string.verified_chip_verified))
            }.joinToString(" · ")

            val canDial = detail.permissions.canCall && g.contact?.phoneE164 != null
            MbListRow(
                primary = g.displayName,
                secondary = secondary,
                onClick = when {
                    onOpenGuardian != null -> ({ onOpenGuardian(g.guardianId) })
                    canDial -> ({ onCall(g) })
                    else -> null
                },
                trailing = {
                    Row(horizontalArrangement = Arrangement.spacedBy(space.s1)) {
                        // 038 FR-022: ask this guardian only to come.
                        onRequestPresence?.let { request -> MbLink(stringResource(R.string.presence_web_ask), { request(g.guardianId) }) }
                        if (canDial) {
                            MbIconButton(
                                icon = R.drawable.ic_phone,
                                contentDescription = stringResource(R.string.call_action_aria, g.displayName),
                                onClick = { onCall(g) },
                            )
                        }
                        if (detail.permissions.canEdit) {
                            if (idx > 0) {
                                MbIconButton(
                                    icon = R.drawable.ic_arrow_up,
                                    contentDescription = stringResource(R.string.links_move_up),
                                    onClick = { onMove(idx, -1) },
                                )
                            }
                            if (idx < detail.guardians.lastIndex) {
                                MbIconButton(
                                    icon = R.drawable.ic_arrow_down,
                                    contentDescription = stringResource(R.string.links_move_down),
                                    onClick = { onMove(idx, +1) },
                                )
                            }
                            MbIconButton(
                                icon = R.drawable.ic_pencil,
                                contentDescription = stringResource(R.string.links_change_action),
                                onClick = { onChangeLink(g) },
                            )
                            MbIconButton(
                                icon = R.drawable.ic_x,
                                contentDescription = stringResource(R.string.links_end_action),
                                onClick = { onEndLink(g) },
                            )
                        }
                    }
                },
            )
        }
    }
}

@Composable
private fun GroupsTab(
    detail: StudentDetail,
    onTransfer: ((String) -> Unit)?,
) {
    if (detail.groups.isEmpty()) {
        MbEmptyState(text = stringResource(R.string.staff_no_groups))
        return
    }
    Column(modifier = Modifier.fillMaxWidth()) {
        detail.groups.forEach { g ->
            val range = if (g.endsOn == null) {
                stringResource(R.string.groups_membership_open, g.programmeName, g.startsOn)
            } else {
                stringResource(R.string.groups_membership_range, g.programmeName, g.startsOn, g.endsOn!!)
            }
            MbListRow(
                primary = g.groupLabel,
                secondary = range,
                trailing = if (g.endsOn == null && detail.permissions.canEdit && onTransfer != null) {
                    {
                        MbButton(
                            text = stringResource(R.string.groups_transfer),
                            variant = MbButtonVariant.Quiet,
                            onClick = { onTransfer(g.id) },
                        )
                    }
                } else {
                    null
                },
            )
        }
    }
}
