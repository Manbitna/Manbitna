package com.manbitna.app.students

import com.manbitna.app.ui.components.MbFacts
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.components.MbAvatar
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.LocalMbDigits
import java.time.LocalDate
import java.time.Period
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.clickable
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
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
import com.manbitna.app.groups.AddToGroupSheet
import com.manbitna.app.guardians.AddGuardianSheet
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbProfilePortrait
import com.manbitna.app.ui.components.MbProfilePhotoEditor
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbTabs
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch
import androidx.compose.ui.Alignment
import com.manbitna.app.ui.components.MbRecordPage
import com.manbitna.app.ui.components.MbRecordName
import com.manbitna.app.ui.components.MbRecordPill
import com.manbitna.app.ui.components.MbRecordAction
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandMeta
import com.manbitna.app.ui.components.MbBottomSheet

/**
 * Student record screen (002 T046, T103, T116; US1, US2, US4, US5):
 * Overview, Guardians (with two-tap CallSheet, LinkSheets, reorder and AddGuardianSheet),
 * Groups (read-only memberships from feature 003 with transfer callback), and History tabs,
 * plus StatusSheet for activate/withdraw/graduate/re-enrol.
 */
@Composable
fun StudentRecordScreen(
    api: StudentsApi,
    groups: com.manbitna.app.api.SchedulingApi,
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
    /** 006 FR-019: what is owed for the pupil; null shows no trace of money. */
    balance: (@Composable () -> Unit)? = null,
    /** The tab the page opens on. */
    initialTab: String = "overview",
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var detail by rememberKept("student", studentId) { mutableStateOf<StudentDetail?>(null) }
    var error by rememberKept("student-error", studentId) { mutableStateOf<String?>(null) }
    var selectedTab by rememberSaveable(studentId) { mutableStateOf(initialTab) }
    val scope = rememberCoroutineScope()
    var callTarget by remember { mutableStateOf<GuardianLinkView?>(null) }
    var changeTarget by remember { mutableStateOf<GuardianLinkView?>(null) }
    var endTarget by remember { mutableStateOf<GuardianLinkView?>(null) }
    var showAddGuardian by remember { mutableStateOf(false) }
    var statusTarget by remember { mutableStateOf<StudentStatus?>(null) }
    var showMore by remember { mutableStateOf(false) }
    var addingToGroup by remember { mutableStateOf(false) }
    val linkVm = remember(api, membershipId) { LinkSheetsViewModel(api, membershipId) }
    val statusVm = remember(api, membershipId) { StatusSheetViewModel(api, membershipId) }

    val mark = com.manbitna.app.home.rememberInsuranceMark("students") {
        when (val r = studentRequest { api.getStudent(membershipId, studentId) }) {
            is ApiResult.Ok -> { detail = r.value }
            is ApiResult.Err -> { error = r.problem.title }
        }
    }

    val inviter = com.manbitna.app.ui.LocalInviter.current
    androidx.compose.runtime.LaunchedEffect(inviter?.revision) {
        if ((inviter?.revision ?: 0) > 0) (studentRequest { api.getStudent(membershipId, studentId) } as? ApiResult.Ok)?.let { detail = it.value }
    }

    LoadEffect("student", studentId, failed = { error != null }) {
        when (val r = studentRequest { api.getStudent(membershipId, studentId) }) {
            is ApiResult.Ok -> { detail = r.value; error = null }
            is ApiResult.Err -> error = r.problem.title
        }
    }

    val current = detail
    val targets = if (current?.permissions?.canEdit == true) statusVm.allowedTargets(current.status) else emptyList()
    val editLabel = stringResource(R.string.students_edit_action)
    val moreLabel = stringResource(R.string.nav_more)
    MbRecordPage(
        title = current?.displayName ?: stringResource(R.string.students_directory_title),
        onBack = onBack,
        modifier = modifier,
        actions = {
            if (current?.permissions?.canEdit == true) {
                MbBandButton(R.drawable.ic_pencil, editLabel, { onEditStudent(current) })
            }
            // Status changes are rare and one is destructive: behind «المزيد» (048 FR-005).
            if (targets.isNotEmpty()) MbBandButton(R.drawable.ic_ellipsis_vertical, moreLabel, { showMore = true })
        },
        portrait = current?.let { student ->
            {
                if (student.permissions.canEdit) {
                    MbProfilePhotoEditor(student.displayName, student.photo) { photo ->
                        error = null
                        when (val update = studentRequest { api.updateStudentPhoto(membershipId, studentId, photo) }) {
                            is ApiResult.Ok -> when (val refreshed = studentRequest { api.getStudent(membershipId, studentId) }) {
                                is ApiResult.Ok -> { detail = refreshed.value; true }
                                is ApiResult.Err -> { error = refreshed.problem.title; false }
                            }
                            is ApiResult.Err -> { error = update.problem.title; false }
                        }
                    }
                } else {
                    MbProfilePortrait(student.displayName, student.photo)
                }
            }
        },
        header = {
            Column(Modifier.fillMaxWidth().padding(top = space.s2), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(space.s2)) {
                MbRecordName(current?.displayName ?: stringResource(R.string.students_directory_title))
                if (current != null) {
                    Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbRecordPill(stringResource(StudentLabels.status(current.status, current.sex)))
                        if (current.adultLearner) MbRecordPill(stringResource(R.string.students_adult_chip))
                    }
                    val groups = current.groups.filter { it.endsOn == null }.map { it.groupLabel }
                    MbBandMeta((groups + "\u2066${current.schoolNumber}\u2069").joinToString(" · "))
                    // What the office opens a pupil for (028 M08), each only for who may (048 FR-004).
                    val main = listOfNotNull(
                        onOpenAttendance?.let { Triple(R.drawable.ic_clipboard_check, R.string.students_tile_attendance, it) },
                        onOpenTimetable?.let { Triple(R.drawable.ic_calendar, R.string.students_tile_timetable, it) },
                        onOpenProgress?.let { Triple(R.drawable.ic_book_open, R.string.students_tile_progress, it) },
                        onRequestPresence?.let { request -> Triple(R.drawable.ic_bell, R.string.students_tile_presence, { request(null) }) },
                    )
                    if (main.isNotEmpty()) {
                        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                            main.forEach { (icon, label, open) -> MbRecordAction(icon, stringResource(label), open, Modifier.weight(1f)) }
                        }
                    }
                }
            }
        },
        tabs = current?.let {
            {
                MbTabs(
                    tabs = listOf(
                        MbTabItem("overview", stringResource(R.string.students_tab_overview)),
                        MbTabItem("guardians", stringResource(R.string.students_tab_guardians)),
                        MbTabItem("groups", stringResource(R.string.students_tab_groups)),
                        MbTabItem("history", stringResource(R.string.students_tab_history)),
                    ) + if (behaviourTab != null) listOf(MbTabItem("behaviour", stringResource(R.string.behaviour_tab))) else emptyList(), // 040 behaviour notes
                    selectedId = selectedTab,
                    onSelect = { selectedTab = it },
                )
            }
        },
    ) {
        if (error != null) {
            MbBanner(kind = MbBannerKind.Error, text = error!!, modifier = Modifier.padding(space.s4))
        }
        if (error == null && current == null) MbSkeleton(modifier = Modifier.padding(space.s4))

        if (current != null) {
            presenceBanner?.invoke()
            when (selectedTab) {
                "overview" -> {
                    // Who to ring is why the office opens a pupil (002 FR-030).
                    FirstGuardian(current, onCall = { callTarget = it }, onOpenGuardian = onOpenGuardian, onAddGuardian = { showAddGuardian = true })
                    OverviewTab(current, onMarkInsurance = { insured -> mark(com.manbitna.app.home.oneForInsurance(studentId), insured) })
                    if (current.status != StudentStatus.Applicant) balance?.invoke()
                }
                "guardians" -> GuardiansTab(
                    detail = current,
                    onCall = { callTarget = it },
                    onOpenGuardian = onOpenGuardian,
                    onRequestPresence = onRequestPresence,
                    onAddGuardian = { showAddGuardian = true },
                    onChangeLink = { linkVm.open(); changeTarget = it },
                    onEndLink = { linkVm.open(); endTarget = it },
                    onMove = { idx, delta ->
                        scope.launch {
                            studentRequest { linkVm.moveGuardian(current.studentId, current.guardians, idx, delta) }
                            linkVm.uiState.updatedStudent?.let { detail = it }
                        }
                    },
                )
                "groups" -> GroupsTab(detail = current, onTransfer = onTransferGroup, onAdd = { addingToGroup = true })
                "behaviour" -> behaviourTab?.invoke(current) // 040 behaviour notes
                "history" -> HistoryTab(api = api, membershipId = membershipId, studentId = current.studentId)
            }
        }
    }

    if (showMore) {
        MbBottomSheet(title = moreLabel, onDismiss = { showMore = false }) {
            Column(Modifier.padding(bottom = space.s4)) {
                targets.forEach { target ->
                    val label = when {
                        current?.status == StudentStatus.Applicant && target == StudentStatus.Enrolled -> R.string.status_activate
                        current?.status == StudentStatus.Applicant && target == StudentStatus.Withdrawn -> R.string.status_decline
                        target == StudentStatus.Withdrawn -> R.string.status_withdraw
                        target == StudentStatus.Graduated -> R.string.status_graduate
                        else -> R.string.status_reenrol
                    }
                    MbListRow(
                        primary = stringResource(label),
                        danger = target == StudentStatus.Withdrawn,
                        onClick = { showMore = false; statusVm.open(); statusTarget = target },
                    )
                }
            }
        }
    }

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
            all = current.guardians,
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
            all = current.guardians,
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
            groups = groups,
            student = current,
            targetStatus = statusTarget!!,
            onUpdated = { updated ->
                detail = updated
                statusTarget = null
            },
            onDismiss = { statusTarget = null },
        )
    }
    if (current != null && addingToGroup) {
        val added = stringResource(R.string.students_grouped)
        AddToGroupSheet(
            api = groups, who = current.displayName, count = 1, studentIds = { listOf(current.studentId) },
            onAdded = { _, _ ->
                addingToGroup = false
                inviter?.say(added)
                scope.launch { (studentRequest { api.getStudent(membershipId, studentId) } as? ApiResult.Ok)?.let { detail = it.value } }
            },
            onDismiss = { addingToGroup = false },
        )
    }
}

/** The first guardian in call order, with their relationship and the call; or the way to add one. */
@Composable
private fun FirstGuardian(detail: StudentDetail, onCall: (GuardianLinkView) -> Unit, onOpenGuardian: ((String) -> Unit)?, onAddGuardian: () -> Unit) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    if (detail.guardians.isEmpty() && !detail.permissions.canEdit) return
    Column(Modifier.fillMaxWidth().padding(start = space.s4, top = space.s4, end = space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        val first = detail.guardians.firstOrNull()
        if (first == null) {
            if (detail.permissions.canEdit) {
                MbSectionHeader(stringResource(R.string.students_first_guardian), horizontalPadding = 0.dp)
                Row(
                    Modifier.fillMaxWidth().mbCard().padding(space.s3),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s3),
                ) {
                    com.manbitna.app.ui.components.MbIconTile(R.drawable.ic_users)
                    BasicText(stringResource(R.string.guardians_none), Modifier.weight(1f), style = type.bodyStrong.copy(color = colors.fg))
                    MbButton(stringResource(R.string.action_add), onAddGuardian, variant = MbButtonVariant.Tinted)
                }
            }
            return@Column
        }
        val canDial = detail.permissions.canCall && first.contact?.phoneE164 != null
        val open: (() -> Unit)? = when {
            onOpenGuardian != null -> ({ onOpenGuardian(first.guardianId) })
            canDial -> ({ onCall(first) })
            else -> null
        }
        val secondary = buildList {
            add(stringResource(StudentLabels.relationship(first.relationship, detail.sex)))
            first.verification?.let { add(stringResource(if (it.verified) R.string.link_verified else R.string.link_unverified)) }
        }.joinToString(" · ")
        MbSectionHeader(stringResource(R.string.guardians_first), horizontalPadding = 0.dp)
        Row(
            Modifier.fillMaxWidth().mbCard().then(if (open != null) Modifier.clickable(onClick = open) else Modifier).padding(space.s3),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbAvatar(first.displayName, size = space.touchTarget)
            Column(Modifier.weight(1f)) {
                BasicText(first.displayName, style = type.bodyStrong.copy(color = colors.fg))
                BasicText(secondary, style = type.small.copy(color = colors.fg2))
            }
            if (canDial) {
                Box(Modifier.clip(CircleShape).background(colors.mainTint)) {
                    MbIconButton(R.drawable.ic_phone, stringResource(R.string.call_action_aria, first.displayName), { onCall(first) })
                }
            } else if (open != null) {
                Icon(painterResource(R.drawable.ic_chevron_right), null, tint = colors.fg2, modifier = Modifier.size(18.dp))
            }
        }
    }
}

/** What the header does not already say, side by side, with insurance and student invite inside the card (048 amendment 2026-12-30). */
@Composable
private fun OverviewTab(detail: StudentDetail, onMarkInsurance: (Boolean) -> Unit) {
    val dates = schoolDates()
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val facts = buildList {
        detail.dateOfBirth?.let { dob ->
            add(stringResource(R.string.students_detail_dob) to dates.date(dob))
            val age = runCatching { Period.between(LocalDate.parse(dob), LocalDate.now()).years }.getOrNull()
            if (age != null && age >= 0) {
                add(stringResource(R.string.students_detail_age) to pluralStringResource(R.plurals.students_detail_age_years, age, age, digits.format(age.toString())))
            }
        }
        detail.sex?.let { add(stringResource(R.string.students_detail_sex) to stringResource(StudentLabels.sex(it))) }
        detail.statusSince?.let {
            val status = stringResource(StudentLabels.status(detail.status, detail.sex))
            add(stringResource(R.string.students_detail_since, status) to dates.date(it))
        }
    }
    val latin = detail.nameLatin?.let { stringResource(R.string.students_detail_latin) to "\u2066$it\u2069" }
    val showInvite = detail.status != StudentStatus.Applicant && detail.invite != null && detail.invite?.state != "account"
    val hasCard = facts.isNotEmpty() || latin != null || detail.insured != null || showInvite
    if (!hasCard) return
    Column(Modifier.fillMaxWidth().padding(space.s4).mbCard()) {
        if (facts.isNotEmpty() || latin != null) {
            Column(Modifier.fillMaxWidth().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                facts.chunked(2).forEach { pair ->
                    Row(horizontalArrangement = Arrangement.spacedBy(space.s3)) {
                        pair.forEach { (k, v) ->
                            Column(Modifier.weight(1f)) {
                                BasicText(k, style = type.small.copy(color = colors.fg2))
                                BasicText(v, style = type.bodyStrong.copy(color = colors.fg))
                            }
                        }
                        if (pair.size == 1) Spacer(Modifier.weight(1f))
                    }
                }
                latin?.let { (k, v) ->
                    Column(Modifier.fillMaxWidth()) {
                        BasicText(k, style = type.small.copy(color = colors.fg2))
                        BasicText(v, style = type.bodyStrong.copy(color = colors.fg))
                    }
                }
            }
        }
        detail.insured?.let { insured ->
            if (facts.isNotEmpty() || latin != null) androidx.compose.material3.HorizontalDivider(color = colors.line)
            com.manbitna.app.home.InsuranceRow(insured, onMarkInsurance)
        }
        if (showInvite) {
            androidx.compose.material3.HorizontalDivider(color = colors.line)
            com.manbitna.app.ui.InviteRecordAction(detail.personId, detail.displayName, detail.invite, "student")
        }
    }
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
                variant = MbButtonVariant.Tinted,
                icon = R.drawable.ic_plus,
                onClick = onAddGuardian,
                modifier = Modifier.fillMaxWidth().padding(space.s4),
            )
        }
        if (detail.guardians.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.guardians_empty))
            return
        }
        val colors = LocalMbColors.current
        val type = LocalMbType.current
        var menuFor by remember { mutableStateOf<Int?>(null) }
        val write = com.manbitna.app.conversations.rememberWrite(detail.guardians.map { it.guardianId }, "guardian")
        val moreLabel = stringResource(R.string.nav_more)
        // One card per guardian: who they are and «⋮», then calling and asking them to come (048 FR-016).
        detail.guardians.forEachIndexed { idx, g ->
            val relLabel = stringResource(StudentLabels.relationship(g.relationship, detail.sex))
            val secondary = buildList {
                add(relLabel)
                add(stringResource(R.string.guardians_priority_label, g.priority.toString()))
                if (g.flags?.isPayer == true) add(stringResource(R.string.guardians_flag_payer))
                g.verification?.let { add(stringResource(if (it.verified) R.string.link_verified else R.string.link_unverified)) }
            }.joinToString(" · ")

            val canDial = detail.permissions.canCall && g.contact?.phoneE164 != null
            // 038 amendment 2026-12-30: hide presence request on adult-learner self-links.
            val canAsk = onRequestPresence != null && g.relationship != com.manbitna.api.students.Relationship.Self
            val inviteParts = com.manbitna.app.ui.rememberInviteParts()(g.personId, g.displayName, g.invite, "guardian", null)
            val open: (() -> Unit)? = when {
                onOpenGuardian != null -> ({ onOpenGuardian(g.guardianId) })
                canDial -> ({ onCall(g) })
                else -> null
            }
            val rowActions = mutableListOf<Triple<String, Int, () -> Unit>>()
            val callText = stringResource(R.string.call_action)
            val callAria = stringResource(R.string.call_action_aria, g.displayName)
            val askText = stringResource(R.string.presence_web_ask)
            val inviteText = stringResource(R.string.invite_record_action)
            if (canDial) rowActions += Triple(callText, R.drawable.ic_phone) { onCall(g) }
            if (canAsk) rowActions += Triple(askText, R.drawable.ic_bell) { onRequestPresence!!(g.guardianId) }
            val inviteOverflow = inviteParts.button != null && rowActions.size >= 2
            if (inviteParts.button != null && !inviteOverflow) {
                rowActions += Triple(inviteText, inviteParts.button.icon, inviteParts.button.onClick)
            }
            Column(Modifier.padding(start = space.s4, end = space.s4, bottom = space.s3).fillMaxWidth().mbCard()) {
                Row(
                    Modifier.fillMaxWidth().then(if (open != null) Modifier.clickable(onClick = open) else Modifier).padding(space.s3),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s3),
                ) {
                    MbAvatar(g.displayName, size = space.touchTarget)
                    Column(Modifier.weight(1f)) {
                        BasicText(g.displayName, style = type.bodyStrong.copy(color = colors.fg))
                        BasicText(secondary, style = type.small.copy(color = colors.fg2))
                    }
                    if (detail.permissions.canEdit || inviteOverflow || inviteParts.menu.isNotEmpty() || write[g.guardianId] != null) {
                        MbIconButton(icon = R.drawable.ic_ellipsis_vertical, contentDescription = moreLabel, onClick = { menuFor = idx })
                    }
                }
                if (rowActions.isNotEmpty()) {
                    Row(
                        Modifier.fillMaxWidth().padding(start = space.s3, end = space.s3, bottom = space.s3),
                        horizontalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        rowActions.forEach { (label, icon, act) ->
                            val ariaMod = if (label == callText) Modifier.weight(1f).semantics { contentDescription = callAria } else Modifier.weight(1f)
                            MbButton(label, act, ariaMod, MbButtonVariant.Tinted, icon = icon)
                        }
                    }
                }
            }
        }
        menuFor?.let { idx ->
            val g = detail.guardians.getOrNull(idx) ?: return@let
            val inviteParts = com.manbitna.app.ui.rememberInviteParts()(g.personId, g.displayName, g.invite, "guardian", null)
            MbBottomSheet(title = g.displayName, onDismiss = { menuFor = null }) {
                Column(Modifier.padding(bottom = space.s4)) {
                    write[g.guardianId]?.let { openWrite ->
                        MbListRow(primary = stringResource(R.string.conversations_write), icon = R.drawable.ic_message_circle, onClick = { menuFor = null; openWrite() })
                    }
                    inviteParts.button?.let { btn ->
                        MbListRow(primary = stringResource(R.string.invite_record_action), icon = btn.icon, onClick = { menuFor = null; btn.onClick() })
                    }
                    inviteParts.menu.forEach { item ->
                        MbListRow(primary = item.label, icon = item.icon, danger = item.danger, onClick = { menuFor = null; item.onClick() })
                    }
                    if (detail.permissions.canEdit) {
                        if (idx > 0) {
                            MbListRow(primary = stringResource(R.string.links_move_up), onClick = { menuFor = null; onMove(idx, -1) })
                        }
                        if (idx < detail.guardians.lastIndex) {
                            MbListRow(primary = stringResource(R.string.links_move_down), onClick = { menuFor = null; onMove(idx, +1) })
                        }
                        MbListRow(primary = stringResource(R.string.links_change_action), onClick = { menuFor = null; onChangeLink(g) })
                        MbListRow(
                            primary = stringResource(R.string.links_end_action), danger = true,
                            onClick = { menuFor = null; onEndLink(g) },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun GroupsTab(
    detail: StudentDetail,
    onTransfer: ((String) -> Unit)?,
    onAdd: () -> Unit,
) {
    val dates = schoolDates()
    // A pupil who left the school joins no group (003).
    if (detail.permissions.canEdit && detail.status == StudentStatus.Enrolled) {
        MbButton(
            stringResource(R.string.students_add_to_group), onAdd,
            Modifier.fillMaxWidth().padding(LocalMbSpacing.current.s4), MbButtonVariant.Tinted, icon = R.drawable.ic_plus,
        )
    }
    if (detail.groups.isEmpty()) {
        MbEmptyState(text = stringResource(R.string.staff_no_groups))
        return
    }
    com.manbitna.app.ui.components.MbListCard(Modifier.padding(horizontal = LocalMbSpacing.current.s4)) {
        detail.groups.forEachIndexed { index, g ->
            val range = if (g.endsOn == null) {
                stringResource(R.string.groups_membership_open, g.programmeName, dates.date(g.startsOn))
            } else {
                stringResource(R.string.groups_membership_range, g.programmeName, dates.date(g.startsOn), dates.date(g.endsOn!!))
            }
            MbListRow(
                primary = g.groupLabel,
                secondary = range,
                showDivider = index < detail.groups.lastIndex,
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
