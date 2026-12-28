package com.manbitna.app.groups

import com.manbitna.app.home.DataListView
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.home.LoadEffect
import android.content.res.Resources
import androidx.compose.ui.platform.LocalContext
import java.time.LocalDate
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.foldedContains
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.api.GroupSummary
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import com.manbitna.app.ui.components.MbBottomSheet
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.monthStyleOf
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.NamedRef
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** The groups of the school on the data view (046): active and archived, programme and year filters. */
@Composable
internal fun GroupsListScreen(
    vm: GroupsViewModel,
    teacherMode: Boolean = false,
    onOpenGroup: (String) -> Unit,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray,
    onOpenWeek: ((String) -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val digits = LocalMbDigits.current
    val timetable = stringResource(R.string.staff_action_timetable)
    val archived = stringResource(R.string.groups_archived_chip)
    val full = stringResource(R.string.groups_full_chip)
    val rows = vm.data.page.items.map { g ->
        val size = digits.format(if (g.capacity != null) "${g.studentCount}/${g.capacity}" else "${g.studentCount}")
        MbDataRow(
            id = g.id,
            title = g.label,
            second = listOf(g.programmeName, g.teachers.joinToString("، ") { it.name }, size).filter { it.isNotEmpty() }.joinToString(" · "),
            chip = when {
                g.archived -> MbDataChip(MbStatusKind.Neutral, archived)
                g.capacity != null && g.studentCount >= g.capacity -> MbDataChip(MbStatusKind.Late, full)
                else -> null
            },
            menu = listOfNotNull(onOpenWeek?.let { open -> MbDataAction(timetable, R.drawable.ic_calendar) { open(g.id) } }),
        )
    }
    val views = vm.data.page.views.map { (key, count) ->
        MbViewTab(key, stringResource(if (key == "archived") R.string.groups_archived_chip else R.string.groups_view_active), count)
    }
    val filters = listOfNotNull(
        vm.programmes.takeIf { it.isNotEmpty() }?.let { choices ->
            MbDataFilter("programme", stringResource(R.string.groups_filter_programme), choices.map { MbOption(it.id, it.name) })
        },
        vm.years.takeIf { it.isNotEmpty() }?.let { choices ->
            MbDataFilter("year", stringResource(R.string.groups_field_year), choices.map { MbOption(it.id, it.name) })
        },
    )
    LaunchedEffect(vm) { vm.loadFilters() }

    // 046: a teacher's classes are one data view.
    if (teacherMode) {
        MyGroupsScreen(vm, onOpenGroup, onBack, modifier)
        return
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(if (teacherMode) R.string.groups_teacher_title else R.string.groups_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        DataListView(
            name = "groups-list",
            list = vm.data,
            rows = rows,
            printTitle = stringResource(if (teacherMode) R.string.groups_teacher_title else R.string.groups_title),
            emptyText = stringResource(if (teacherMode) R.string.groups_teacher_empty else R.string.groups_no_match),
            print = { print("groups/print", it) },
            modifier = Modifier.weight(1f),
            views = views,
            searchLabel = stringResource(R.string.groups_search_label),
            filters = filters,
            onOpen = { onOpenGroup(it.id) },
        )
    }
}

/** US3 Group detail screen: teachers, roster by date (names only), enrolment history, add/override/transfer. */
@Composable
fun GroupDetailScreen(
    vm: GroupsViewModel,
    groupId: String,
    teacherMode: Boolean = false,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    onOpenStudent: ((String) -> Unit)? = null,
    searchStudents: (suspend (String) -> List<NamedRef>?)? = null,
    onOpenWeek: (() -> Unit)? = null,
    monthNames: String? = null,
    /** 039 FR-006: «إضافة حصة إضافية» for this group, prefilled and locked in the form. */
    onAddExtra: (() -> Unit)? = null,
    // 040 behaviour notes: tick pupils and write one note for each (FR-004, FR-009); null hides the ticks.
    behaviour: com.manbitna.app.api.BehaviourNotesApi? = null,
    /** The office roster's print. */
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray = { _, _ -> ByteArray(0) },
) {
    // 046: a teacher's class is one data view.
    if (teacherMode) {
        ClassRosterScreen(vm, groupId, onBack, modifier, onOpenStudent, onOpenWeek, onAddExtra, behaviour)
        return
    }
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var ticked by rememberSaveable(groupId) { mutableStateOf<List<String>>(emptyList()) } // 040 behaviour notes
    var composing by remember { mutableStateOf(false) }
    val digits = LocalMbDigits.current
    var onDate by rememberSaveable { mutableStateOf("") }
    var query by rememberScreenDraft("group-student-search") { mutableStateOf("") }
    var studentChoices by remember { mutableStateOf<List<NamedRef>?>(emptyList()) }
    var searching by remember { mutableStateOf(false) }
    var selectedStudentId by rememberSaveable { mutableStateOf<String?>(null) }
    var startsOn by rememberSaveable { mutableStateOf("") }
    var overrideReason by rememberScreenDraft("group-override") { mutableStateOf("") }
    var transferStudentId by rememberSaveable { mutableStateOf<String?>(null) }
    var transferTargetId by rememberSaveable { mutableStateOf("") }
    var transferDate by rememberSaveable { mutableStateOf("") }
    var transferReason by rememberScreenDraft("group-transfer") { mutableStateOf("") }

    LoadEffect("group", vm, groupId, teacherMode) {
        val loaded = vm.loadGroup(groupId, onDate = onDate.ifBlank { null }, office = !teacherMode)
        if (loaded && !teacherMode) vm.loadGroups()
        if (!loaded) markFailed()
    }
    LaunchedEffect(query, searchStudents != null) {
        if (searchStudents != null && query.isNotBlank()) {
            searching = true
            studentChoices = emptyList()
            kotlinx.coroutines.delay(300)
            studentChoices = searchStudents(query.trim())
            searching = false
        } else {
            studentChoices = emptyList()
            searching = false
        }
    }

    val group = vm.currentGroup

    // The office's roster is its own list (046); the teacher's stays on this page.
    var rosterOpen by rememberSaveable(groupId) { mutableStateOf(false) }
    var noted by remember { mutableStateOf<List<com.manbitna.app.behaviour.ComposePupil>>(emptyList()) }
    var ending by remember { mutableStateOf<com.manbitna.app.api.RosterEntry?>(null) }
    var endOn by rememberSaveable { mutableStateOf("") }
    var endReason by rememberScreenDraft("group-end") { mutableStateOf("") }
    val rosterList = remember(groupId) { vm.rosterList(groupId) }
    val rosterTitle = stringResource(R.string.groups_roster_title)

    if (rosterOpen && !teacherMode) {
        val sentText = stringResource(R.string.behaviour_compose_sent)
        val context = LocalContext.current
        GroupRosterScreen(
            list = rosterList,
            title = group?.label ?: rosterTitle,
            onBack = { rosterOpen = false },
            print = { print("groups/$groupId/roster", it) },
            modifier = modifier,
            onOpenStudent = onOpenStudent,
            onTransfer = {
                transferStudentId = it.studentId
                rosterOpen = false
            },
            onEnd = { ending = it; endOn = ""; endReason = "" },
            onNote = behaviour?.let { { entries -> noted = entries.map { com.manbitna.app.behaviour.ComposePupil(it.studentId, it.name) } } },
        )
        androidx.activity.compose.BackHandler { rosterOpen = false }
        if (behaviour != null && noted.isNotEmpty()) com.manbitna.app.behaviour.BehaviourComposeSheet(
            api = behaviour,
            pupils = noted,
            onDismiss = { noted = emptyList() },
            send = { com.manbitna.app.behaviour.onlineSend(behaviour, it) },
            onDone = {
                noted = emptyList()
                rosterList.state = rosterList.state.copy(ids = emptySet(), all = false, selecting = false)
                android.widget.Toast.makeText(context, sentText, android.widget.Toast.LENGTH_SHORT).show()
            },
            groupId = groupId,
        )
        ending?.let { entry ->
            MbBottomSheet(onDismiss = { ending = null }, title = stringResource(R.string.groups_membership_end)) {
                Column(Modifier.padding(horizontal = space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    BasicText(entry.name, style = LocalMbType.current.body.copy(color = colors.fg))
                    MbTextField(endOn, { endOn = it }, label = stringResource(R.string.groups_end_from), kind = MbFieldKind.Ltr)
                    MbTextField(endReason, { endReason = it }, label = stringResource(R.string.groups_membership_reason))
                    MbButton(
                        text = stringResource(R.string.groups_membership_end),
                        onClick = {
                            scope.launch {
                                if (vm.endMembership(groupId, entry.enrolmentId.orEmpty(), endOn, endReason)) {
                                    ending = null
                                    rosterList.load()
                                }
                            }
                        },
                        enabled = endOn.isNotBlank() && endReason.trim().length >= 3,
                        variant = MbButtonVariant.Danger,
                        loading = vm.loading,
                    )
                }
            }
        }
        return
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = group?.label ?: stringResource(R.string.groups_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )

        vm.problem?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = p.title,
                onClose = vm::clearProblem,
                closeLabel = stringResource(R.string.action_close),
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            )
        }

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(top = space.s3, bottom = space.s6),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            // The group's facts on one line, its timetable at the end, so the roster starts near the top (as on iPhone).
            if (group != null) Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = space.s4),
                horizontalArrangement = Arrangement.spacedBy(space.s2),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val capacity = group.capacity?.let { stringResource(R.string.groups_fact_capacity) + " " + digits.format(it) }
                BasicText(
                    listOfNotNull(group.programmeName, group.periodLabel, capacity).filter { it.isNotBlank() }.joinToString(" · "),
                    style = LocalMbType.current.body.copy(color = colors.fg2),
                    modifier = Modifier.weight(1f),
                )
                onOpenWeek?.let { MbButton(stringResource(R.string.subject_timetable_action), it, variant = MbButtonVariant.Secondary) }
            }
            onAddExtra?.takeIf { group?.archived == false }?.let {
                MbButton(
                    stringResource(R.string.extra_add_action), it,
                    Modifier.fillMaxWidth().padding(horizontal = space.s4), MbButtonVariant.Secondary, icon = R.drawable.ic_plus,
                )
            }
            if (!teacherMode) {
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    MbListRow(primary = rosterTitle, chevron = true, showDivider = false, onClick = { rosterOpen = true })
                }
            } else {
                // Roster by date (names only — FR-010, Constitution III). Picking a day shows its list at once; no picked day is today's.
                MbSectionHeader(text = stringResource(R.string.groups_roster_title))
                Column(Modifier.padding(horizontal = space.s4)) {
                    MbDatePicker(
                        label = stringResource(R.string.groups_roster_on),
                        value = runCatching { LocalDate.parse(onDate) }.getOrNull(),
                        onChange = { onDate = it.toString(); scope.launch { vm.loadRoster(groupId, onDate) } },
                        monthStyle = monthStyleOf(monthNames),
                    )
                    if (onDate.isNotBlank()) {
                        MbButton(
                            text = stringResource(R.string.android_date_clear),
                            onClick = { onDate = ""; scope.launch { vm.loadRoster(groupId, null) } },
                            variant = MbButtonVariant.Quiet,
                        )
                    }
                }
                val entries = vm.roster?.entries.orEmpty()
                // 040 behaviour notes: «ملاحظة سلوك للمحدَّدين (N)» once a pupil is ticked.
                if (behaviour != null && ticked.isNotEmpty()) {
                    MbButton(
                        text = digits.format(stringResource(R.string.behaviour_note_selected, ticked.size)),
                        onClick = { composing = true },
                        modifier = Modifier.fillMaxWidth().padding(horizontal = space.s4),
                        variant = MbButtonVariant.Tinted,
                        icon = R.drawable.ic_pencil,
                    )
                }
                if (entries.isNotEmpty()) MbListCard(Modifier.padding(horizontal = space.s4)) {
                    entries.forEachIndexed { i, entry ->
                        MbListRow(
                            primary = entry.name, chevron = onOpenStudent != null, showDivider = i < entries.lastIndex,
                            onClick = onOpenStudent?.let { open -> { open(entry.studentId) } },
                            leading = behaviour?.let { // 040 behaviour notes
                                {
                                    com.manbitna.app.behaviour.PupilTick(entry.studentId in ticked, entry.name) {
                                        ticked = if (entry.studentId in ticked) ticked - entry.studentId else ticked + entry.studentId
                                    }
                                }
                            },
                        )
                    }
                }
                if (behaviour != null && composing) {
                    val sentText = stringResource(R.string.behaviour_compose_sent)
                    val context = androidx.compose.ui.platform.LocalContext.current
                    com.manbitna.app.behaviour.BehaviourComposeSheet(
                        api = behaviour,
                        pupils = entries.filter { it.studentId in ticked }.map { com.manbitna.app.behaviour.ComposePupil(it.studentId, it.name) },
                        onDismiss = { composing = false },
                        send = { com.manbitna.app.behaviour.onlineSend(behaviour, it) },
                        onDone = {
                            composing = false
                            ticked = emptyList()
                            android.widget.Toast.makeText(context, sentText, android.widget.Toast.LENGTH_SHORT).show()
                        },
                        groupId = groupId,
                    )
                }
            }

            if (!teacherMode) {
                // Teachers section.
                MbSectionHeader(text = stringResource(R.string.groups_teachers_section))
                if (vm.assignments.isNotEmpty()) MbListCard(Modifier.padding(horizontal = space.s4)) {
                    val res = LocalContext.current.resources
                    val write = com.manbitna.app.conversations.rememberWrite(vm.assignments.map { it.staffId }, "staff")
                    val writeLabel = stringResource(R.string.conversations_write)
                    vm.assignments.forEachIndexed { i, a ->
                        MbListRow(primary = namedPeriod(res, a.staffName, a.startsOn, a.endsOn, R.string.groups_assignment_open, R.string.groups_assignment_range), trailing = write[a.staffId]?.let { open ->
                            { MbIconButton(R.drawable.ic_message_circle, writeLabel, open) }
                        }, showDivider = i < vm.assignments.lastIndex)
                    }
                }

                vm.capacityWarning?.let { w ->
                    MbBanner(kind = MbBannerKind.Warning, text = w.title)
                    MbTextField(
                        value = overrideReason,
                        onValueChange = { overrideReason = it },
                        label = stringResource(R.string.groups_override_reason),
                        required = true,
                    )
                }
                if (searchStudents != null) {
                    MbSectionHeader(text = stringResource(R.string.groups_add_student_title))
                    Column(
                        modifier = Modifier.padding(horizontal = space.s4),
                        verticalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        MbSearchField(
                            query = query,
                            onQueryChange = { query = it; selectedStudentId = null },
                            label = stringResource(R.string.students_directory_search_label),
                            clearLabel = stringResource(R.string.action_close),
                            loading = searching,
                        )
                        val matches = studentChoices
                        if (matches == null) {
                            MbBanner(kind = MbBannerKind.Error, text = stringResource(R.string.android_school_work_unavailable))
                        } else if (matches.isNotEmpty() && !searching) {
                            MbSelect(
                                options = matches.map { MbOption(it.id, it.name) },
                                selectedId = selectedStudentId,
                                onSelect = { selectedStudentId = it },
                                label = stringResource(R.string.groups_student_field),
                            )
                        } else if (query.isNotBlank() && !searching) {
                            MbEmptyState(text = stringResource(R.string.students_empty_query, query))
                        }
                        MbTextField(startsOn, { startsOn = it }, label = stringResource(R.string.groups_add_from), kind = MbFieldKind.Ltr)
                        MbButton(
                            text = stringResource(R.string.groups_add_button),
                            onClick = {
                                val student = matches?.firstOrNull { it.id == selectedStudentId } ?: return@MbButton
                                scope.launch {
                                    val reason = overrideReason.ifBlank { null }
                                    if (vm.addStudent(groupId, student.id, startsOn, reason)) {
                                        query = ""
                                        selectedStudentId = null
                                        overrideReason = ""
                                    }
                                }
                            },
                            enabled = !searching && startsOn.isNotBlank() && matches?.any { it.id == selectedStudentId } == true,
                            loading = vm.loading,
                        )
                    }
                }

                // Transfer section.
                MbSectionHeader(text = stringResource(R.string.groups_transfer_title))
                Column(
                    modifier = Modifier.padding(horizontal = space.s4),
                    verticalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    val otherGroups = vm.groups.filter { it.id != groupId && !it.archived }.map { MbOption(it.id, it.label) }
                    val eligibleStudents = vm.enrolments.filter { it.endsOn == null }.distinctBy { it.studentId }
                    if (otherGroups.isNotEmpty() && eligibleStudents.isNotEmpty()) {
                        MbSelect(
                            options = eligibleStudents.map { MbOption(it.studentId, it.studentName) },
                            selectedId = transferStudentId,
                            onSelect = { transferStudentId = it },
                            label = stringResource(R.string.groups_student_field),
                        )
                        MbSelect(
                            options = otherGroups,
                            selectedId = transferTargetId.ifBlank { null },
                            onSelect = { transferTargetId = it },
                            label = stringResource(R.string.groups_transfer_to),
                        )
                        MbTextField(transferDate, { transferDate = it }, label = stringResource(R.string.groups_transfer_date), kind = MbFieldKind.Ltr)
                        MbTextField(transferReason, { transferReason = it }, label = stringResource(R.string.groups_membership_reason))
                        MbButton(
                            text = stringResource(R.string.groups_transfer_button),
                            onClick = {
                                val pupil = eligibleStudents.firstOrNull { it.studentId == transferStudentId } ?: return@MbButton
                                scope.launch {
                                    if (vm.transferStudent(pupil.studentId, groupId, transferTargetId, transferDate, transferReason, overrideReason.ifBlank { null })) {
                                        transferStudentId = null
                                        overrideReason = ""
                                    }
                                }
                            },
                            enabled = eligibleStudents.any { it.studentId == transferStudentId } &&
                                otherGroups.any { it.id == transferTargetId } && transferDate.isNotBlank() && transferReason.trim().length >= 3,
                            variant = MbButtonVariant.Secondary,
                            loading = vm.loading,
                        )
                    }
                }
            }
        }
    }
}

/** «name: since date» or «name: from date to date», one line as on iPhone and the web; the strings take the name as %1$s. */
internal fun namedPeriod(res: Resources, name: String, from: String, to: String?, openRes: Int, rangeRes: Int): String =
    if (to == null) res.getString(openRes, name, from) else res.getString(rangeRes, name, from, to)
