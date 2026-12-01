package com.manbitna.app.groups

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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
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
            Column(modifier = Modifier.weight(1f).verticalScroll(rememberScrollState())) {
                vm.groups.forEach { g ->
                    val countLabel = if (g.capacity != null) {
                        stringResource(R.string.groups_count_of, g.studentCount.toString(), g.capacity.toString())
                    } else {
                        stringResource(R.string.groups_count_plain, g.studentCount.toString())
                    }
                    MbListRow(
                        primary = g.label,
                        secondary = "${g.programmeName} · ${g.termLabel}",
                        trailing = { MbStatusChip(MbStatusKind.Neutral, countLabel) },
                        onClick = { onOpenGroup(g.id) },
                    )
                }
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
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var onDate by remember { mutableStateOf("") }
    var studentId by remember { mutableStateOf("") }
    var startsOn by remember { mutableStateOf("") }
    var overrideReason by remember { mutableStateOf("") }
    var transferTargetId by remember { mutableStateOf("") }
    var transferDate by remember { mutableStateOf("") }
    var transferReason by remember { mutableStateOf("") }

    LaunchedEffect(vm, groupId, teacherMode) {
        vm.loadGroup(groupId, office = !teacherMode)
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
                        MbDetailRow(stringResource(R.string.groups_fact_term), group.termLabel),
                        MbDetailRow(
                            stringResource(R.string.groups_fact_capacity),
                            group.capacity?.toString() ?: stringResource(R.string.groups_capacity_none),
                        ),
                    ),
                    modifier = Modifier.padding(horizontal = space.s4),
                )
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
            vm.roster?.entries.orEmpty().forEach { entry ->
                MbListRow(primary = entry.name)
            }

            if (!teacherMode) {
                // Teachers section.
                MbSectionHeader(text = stringResource(R.string.groups_teachers_section))
                vm.assignments.forEach { a ->
                    val range = if (a.endsOn == null) {
                        stringResource(R.string.groups_assignment_open, a.startsOn)
                    } else {
                        stringResource(R.string.groups_assignment_range, a.startsOn, a.endsOn)
                    }
                    MbListRow(primary = a.staffName, secondary = range)
                }

                // Add student (with capacity warning → override reason).
                MbSectionHeader(text = stringResource(R.string.groups_add_student_title))
                Column(
                    modifier = Modifier.padding(horizontal = space.s4),
                    verticalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    vm.capacityWarning?.let { w ->
                        MbBanner(kind = MbBannerKind.Warning, text = w.title)
                        MbTextField(
                            value = overrideReason,
                            onValueChange = { overrideReason = it },
                            label = stringResource(R.string.groups_override_reason),
                            required = true,
                        )
                    }
                    MbTextField(studentId, { studentId = it }, label = stringResource(R.string.groups_student_field), kind = MbFieldKind.Ltr)
                    MbTextField(startsOn, { startsOn = it }, label = stringResource(R.string.groups_add_from), kind = MbFieldKind.Ltr)
                    MbButton(
                        text = stringResource(R.string.groups_add_button),
                        onClick = {
                            scope.launch {
                                val reason = overrideReason.ifBlank { null }
                                if (vm.addStudent(groupId, studentId, startsOn, reason)) {
                                    studentId = ""
                                    overrideReason = ""
                                }
                            }
                        },
                        loading = vm.loading,
                    )
                }

                // Transfer section.
                MbSectionHeader(text = stringResource(R.string.groups_transfer_title))
                Column(
                    modifier = Modifier.padding(horizontal = space.s4),
                    verticalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    val otherGroups = vm.groups.filter { it.id != groupId }.map { MbOption(it.id, it.label) }
                    if (otherGroups.isNotEmpty()) {
                        MbSelect(
                            options = otherGroups,
                            selectedId = transferTargetId.ifBlank { null },
                            onSelect = { transferTargetId = it },
                            label = stringResource(R.string.groups_transfer_to),
                        )
                    }
                    MbTextField(transferDate, { transferDate = it }, label = stringResource(R.string.groups_transfer_date), kind = MbFieldKind.Ltr)
                    MbTextField(transferReason, { transferReason = it }, label = stringResource(R.string.groups_membership_reason))
                    MbButton(
                        text = stringResource(R.string.groups_transfer_button),
                        onClick = {
                            scope.launch {
                                vm.transferStudent(studentId, groupId, transferTargetId, transferDate, transferReason)
                            }
                        },
                        variant = MbButtonVariant.Secondary,
                        loading = vm.loading,
                    )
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
