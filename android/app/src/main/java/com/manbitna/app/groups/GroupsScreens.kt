package com.manbitna.app.groups

import java.time.LocalDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.api.SessionView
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.NamedRef
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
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

    LaunchedEffect(vm) { vm.loadGroups() }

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
                val count = if (g.capacity != null) {
                    stringResource(R.string.groups_count_of, g.studentCount, g.capacity.toString())
                } else stringResource(R.string.groups_count_plain, g.studentCount)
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
    /** The group's coming lessons, dated (028 M08); each opens its register. */
    loadLessons: (suspend () -> List<SessionView>)? = null,
    onOpenSession: ((SessionView) -> Unit)? = null,
    language: String = "ar",
    monthNames: String? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val digits = LocalMbDigits.current
    var lessons by remember(groupId) { mutableStateOf<List<SessionView>?>(null) }
    LaunchedEffect(groupId) { lessons = runCatching { loadLessons?.invoke() }.getOrNull() }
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

    LaunchedEffect(vm, groupId, teacherMode) {
        val loaded = vm.loadGroup(groupId, onDate = onDate.ifBlank { null }, office = !teacherMode)
        if (loaded && !teacherMode) vm.loadGroups()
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
            if (group != null) {
                MbDetails(
                    rows = listOf(
                        MbDetailRow(stringResource(R.string.groups_fact_programme), group.programmeName),
                        MbDetailRow(stringResource(R.string.groups_field_year), group.periodLabel),
                        MbDetailRow(
                            stringResource(R.string.groups_fact_capacity),
                            group.capacity?.toString() ?: stringResource(R.string.groups_capacity_none),
                        ),
                    ),
                    modifier = Modifier.padding(horizontal = space.s4),
                )
                onOpenWeek?.let {
                    MbButton(stringResource(R.string.subject_timetable_action), it, variant = MbButtonVariant.Secondary, modifier = Modifier.padding(horizontal = space.s4))
                }
            }

            if (loadLessons != null) {
                MbSectionHeader(text = stringResource(R.string.groups_lessons_title))
                val next = lessons?.filter { it.status != "cancelled" }.orEmpty()
                if (lessons != null && next.isEmpty()) {
                    MbEmptyState(stringResource(R.string.groups_lessons_empty))
                } else if (next.isNotEmpty()) {
                    MbListCard(Modifier.padding(horizontal = space.s4)) {
                        next.forEachIndexed { i, s ->
                            val day = runCatching { LocalDate.parse(s.sessionDate) }.getOrNull()
                            MbListRow(
                                primary = day?.let { formatDayDate(it, language, monthNames, digits) } ?: s.sessionDate,
                                secondary = listOfNotNull(
                                    isolate(digits.format("${s.startTime.take(5)}–${s.endTime.take(5)}")), s.room?.name,
                                ).joinToString(" · "),
                                chevron = onOpenSession != null, showDivider = i < next.lastIndex,
                                onClick = onOpenSession?.let { open -> { open(s) } },
                            )
                        }
                    }
                }
            }
            // Roster by date (names only — FR-010, Constitution III).
            MbSectionHeader(text = stringResource(R.string.groups_roster_title))
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = space.s4),
                horizontalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                MbTextField(
                    value = onDate,
                    onValueChange = { onDate = it },
                    label = stringResource(R.string.groups_roster_on),
                    kind = MbFieldKind.Ltr,
                    modifier = Modifier.weight(1f),
                )
                MbButton(
                    text = stringResource(R.string.groups_roster_show),
                    onClick = { scope.launch { vm.loadRoster(groupId, onDate) } },
                    variant = MbButtonVariant.Secondary,
                )
            }
            val entries = vm.roster?.entries.orEmpty()
            if (entries.isNotEmpty()) MbListCard(Modifier.padding(horizontal = space.s4)) {
                entries.forEachIndexed { i, entry ->
                    MbListRow(
                        primary = entry.name, chevron = onOpenStudent != null, showDivider = i < entries.lastIndex,
                        onClick = onOpenStudent?.let { open -> { open(entry.studentId) } },
                    )
                }
            }

            if (!teacherMode) {
                // Teachers section.
                MbSectionHeader(text = stringResource(R.string.groups_teachers_section))
                if (vm.assignments.isNotEmpty()) MbListCard(Modifier.padding(horizontal = space.s4)) {
                    vm.assignments.forEachIndexed { i, a ->
                        val range = if (a.endsOn == null) {
                            stringResource(R.string.groups_assignment_open, a.startsOn)
                        } else {
                            stringResource(R.string.groups_assignment_range, a.startsOn, a.endsOn)
                        }
                        MbListRow(primary = a.staffName, secondary = range, showDivider = i < vm.assignments.lastIndex)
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
                vm.enrolments.forEach { e ->
                    val range = if (e.endsOn == null) {
                        stringResource(R.string.groups_membership_open, e.startsOn)
                    } else {
                        stringResource(R.string.groups_membership_range, e.startsOn, e.endsOn)
                    }
                    MbListRow(primary = e.studentName, secondary = range)
                }
            }
        }
    }
}
