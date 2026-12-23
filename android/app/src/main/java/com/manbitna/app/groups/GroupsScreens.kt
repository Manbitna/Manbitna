package com.manbitna.app.groups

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

/** US3 Group list screen (used by office for all groups and by teachers for their assigned groups). */
@Composable
fun GroupsListScreen(
    vm: GroupsViewModel,
    teacherMode: Boolean = false,
    onOpenGroup: (String) -> Unit,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current

    LoadEffect("groups", vm) { if (!vm.loadGroups()) markFailed() }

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
        vm.problem?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = p.title,
                onClose = vm::clearProblem,
                closeLabel = stringResource(R.string.action_close),
                modifier = Modifier.padding(space.s4),
            )
        }
        if (vm.groups.isEmpty()) {
            MbEmptyState(text = stringResource(if (teacherMode) R.string.groups_teacher_empty else R.string.groups_title))
        } else {
            GroupsListContent(vm.groups, onOpenGroup, Modifier.weight(1f))
        }
    }
}

/** M08 groups: totals, a search over group and teacher names that survives opening a group, then the cards. */
@Composable
internal fun GroupsListContent(groups: List<GroupSummary>, onOpenGroup: (String) -> Unit, modifier: Modifier = Modifier) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    var query by rememberSaveable { mutableStateOf("") }
    val shown = groups.filter { g ->
        foldedContains(g.label, query) || g.teachers.any { foldedContains(it.name, query) }
    }
    Column(modifier.verticalScroll(rememberScrollState()).padding(vertical = space.s3), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        Column(Modifier.padding(horizontal = space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
            BasicText(
                stringResource(R.string.groups_totals, digits.format(groups.size.toString()), digits.format(groups.sumOf { it.studentCount }.toString())),
                style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg),
            )
            MbSearchField(query, { query = it }, stringResource(R.string.groups_search_or_teacher), showsLabel = false)
        }
        if (shown.isEmpty()) MbEmptyState(stringResource(R.string.groups_no_match))
        else MbListCard(Modifier.padding(horizontal = space.s4)) {
            shown.forEachIndexed { i, g ->
                // %d takes the device locale's digits; normalise the whole chip to the school's.
                val count = digits.format(
                    if (g.capacity != null) stringResource(R.string.groups_count_of, g.studentCount, g.capacity.toString())
                    else stringResource(R.string.groups_count_plain, g.studentCount),
                )
                MbListRow(
                    primary = g.label,
                    secondary = listOfNotNull(g.teachers.joinToString("، ") { it.name }.ifEmpty { null }, g.programmeName).joinToString(" · "),
                    trailing = { MbStatusChip(MbStatusKind.Neutral, count) },
                    chevron = true, showDivider = i < shown.lastIndex, onClick = { onOpenGroup(g.id) },
                )
            }
        }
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
                .padding(bottom = space.s6),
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

            if (!teacherMode) {
                // Teachers section.
                MbSectionHeader(text = stringResource(R.string.groups_teachers_section))
                if (vm.assignments.isNotEmpty()) MbListCard(Modifier.padding(horizontal = space.s4)) {
                    val res = LocalContext.current.resources
                    vm.assignments.forEachIndexed { i, a ->
                        MbListRow(primary = namedPeriod(res, a.staffName, a.startsOn, a.endsOn, R.string.groups_assignment_open, R.string.groups_assignment_range), showDivider = i < vm.assignments.lastIndex)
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

                // Enrolment history.
                MbSectionHeader(text = stringResource(R.string.groups_history_title))
                val res = LocalContext.current.resources
                vm.enrolments.forEach { e ->
                    MbListRow(primary = namedPeriod(res, e.studentName, e.startsOn, e.endsOn, R.string.groups_membership_open, R.string.groups_membership_range))
                }
            }
        }
    }
}

/** «name: since date» or «name: from date to date», one line as on iPhone and the web; the strings take the name as %1$s. */
internal fun namedPeriod(res: Resources, name: String, from: String, to: String?, openRes: Int, rangeRes: Int): String =
    if (to == null) res.getString(openRes, name, from) else res.getString(rangeRes, name, from, to)
