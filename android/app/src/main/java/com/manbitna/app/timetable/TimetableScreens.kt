package com.manbitna.app.timetable

import com.manbitna.app.home.LoadEffect
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.ui.components.BidiTimeText
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbTabs
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbWeekGrid
import com.manbitna.app.ui.components.MbWeekGridBlock
import com.manbitna.app.ui.components.MbWeekGridDay
import com.manbitna.app.ui.components.weekdayStringRes
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** US4 Timetable versions list with create / clone-as-special form. */
@Composable
fun TimetableVersionsScreen(
    vm: TimetableEditorViewModel,
    onOpenVersion: (String) -> Unit,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var showCreate by rememberSaveable { mutableStateOf(false) }
    var kind by rememberSaveable { mutableStateOf("regular") }
    var label by rememberScreenDraft("timetable-label") { mutableStateOf("") }
    var effectiveFrom by rememberSaveable { mutableStateOf("") }
    var effectiveTo by rememberSaveable { mutableStateOf("") }
    var cloneFromId by rememberSaveable { mutableStateOf("") }

    LoadEffect("timetables", vm) { if (!vm.loadVersions()) markFailed() }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.timetable_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
            actions = {
                MbButton(
                    text = stringResource(R.string.timetable_new),
                    onClick = { showCreate = !showCreate },
                    variant = MbButtonVariant.Quiet,
                )
            },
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
            modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            if (showCreate) {
                Column(
                    modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
                    verticalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    MbSegmented(
                        options = listOf(
                            MbOption("regular", stringResource(R.string.timetable_kind_regular)),
                            MbOption("special", stringResource(R.string.timetable_kind_special)),
                        ),
                        selectedId = kind,
                        onSelect = { kind = it },
                    )
                    MbTextField(label, { label = it }, label = stringResource(R.string.timetable_field_label))
                    MbTextField(effectiveFrom, { effectiveFrom = it }, label = stringResource(R.string.timetable_field_from), kind = MbFieldKind.Ltr)
                    if (kind == "special") {
                        MbTextField(effectiveTo, { effectiveTo = it }, label = stringResource(R.string.timetable_field_to), kind = MbFieldKind.Ltr)
                    }
                    val cloneChoices = listOf(MbOption("", stringResource(R.string.timetable_source_blank))) +
                        vm.versions.map { MbOption(it.id, it.label) }
                    MbSelect(
                        options = cloneChoices,
                        selectedId = cloneFromId,
                        onSelect = { cloneFromId = it },
                        label = stringResource(R.string.timetable_field_source),
                    )
                    MbButton(
                        text = stringResource(R.string.timetable_create),
                        onClick = {
                            scope.launch {
                                val created = vm.createDraft(
                                    kind = kind,
                                    label = label,
                                    effectiveFrom = effectiveFrom,
                                    effectiveTo = effectiveTo.ifBlank { null },
                                    cloneFromId = cloneFromId.ifBlank { null },
                                )
                                if (created != null) {
                                    showCreate = false
                                    label = ""
                                    onOpenVersion(created.id)
                                }
                            }
                        },
                        loading = vm.loading,
                    )
                }
            }

            if (vm.versions.isEmpty()) {
                MbEmptyState(text = stringResource(R.string.timetable_no_draft))
            } else {
                vm.versions.forEach { v ->
                    val statusRes = when (v.status) {
                        "published" -> R.string.timetable_status_published
                        "draft" -> R.string.timetable_status_draft
                        "superseded" -> R.string.timetable_status_superseded
                        "discarded" -> R.string.timetable_status_discarded
                        else -> R.string.timetable_status_withdrawn
                    }
                    val chipKind = when (v.status) {
                        "published" -> MbStatusKind.Present
                        "draft" -> MbStatusKind.Late
                        else -> MbStatusKind.Neutral
                    }
                    MbListRow(
                        primary = v.label,
                        secondary = if (v.effectiveTo == null) {
                            stringResource(R.string.timetable_dates_open, v.effectiveFrom)
                        } else {
                            stringResource(R.string.timetable_dates_range, v.effectiveFrom, v.effectiveTo)
                        },
                        trailing = { MbStatusChip(chipKind, stringResource(statusRes)) },
                        onClick = { onOpenVersion(v.id) },
                    )
                }
            }
        }
    }
}

/**
 * US4 Phone & Tablet Timetable Editor (research R11):
 * - Day tabs ordered from the school's first teaching day (`vm.weekOrder`).
 * - Time-ordered list per day with visible gaps between sessions.
 * - Slot bottom sheet with 5-minute time steps; NO drag or resize on phones.
 * - Tablets (≥ 600 dp) additionally render the read-only [MbWeekGrid].
 */
@Composable
fun TimetableEditorScreen(
    vm: TimetableEditorViewModel,
    timetableId: String,
    groups: List<GroupRef> = emptyList(),
    teachers: List<NamedRef> = emptyList(),
    rooms: List<NamedRef> = emptyList(),
    arabicIndic: Boolean = false,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var confirmOrphans by remember { mutableStateOf(false) }
    var selectedDay by rememberSaveable(timetableId) { mutableStateOf<Int?>(null) }
    var editorTarget by rememberSaveable(timetableId) { mutableStateOf<String?>(null) }
    var editorRevision by rememberSaveable(timetableId) { mutableStateOf<Int?>(null) }
    var staleSlot by remember(timetableId) { mutableStateOf(false) }

    LoadEffect("timetable", vm, timetableId) {
        if (!vm.openVersion(timetableId)) markFailed()
        selectedDay?.takeIf { it in vm.weekOrder }?.let(vm::selectWeekday)
        val target = editorTarget
        if (target != null && vm.detail?.summary?.status == "draft") {
            if (target.isEmpty()) vm.openNewSlotSheet()
            else {
                val slot = vm.detail?.slots?.firstOrNull { it.id == target && it.revision == editorRevision }
                if (slot != null) vm.openEditSlotSheet(slot)
                else {
                    editorTarget = null
                    staleSlot = true
                }
            }
        }
    }

    val detail = vm.detail
    val isDraft = detail?.summary?.status == "draft"

    BoxWithConstraints(modifier = modifier.fillMaxSize().background(colors.bg)) {
        val isTablet = maxWidth >= 600.dp

        Column(modifier = Modifier.fillMaxSize()) {
            MbTopBar(
                title = detail?.summary?.label ?: stringResource(R.string.timetable_title),
                onBack = onBack,
                backLabel = stringResource(R.string.action_back),
                actions = if (isDraft) {
                    {
                        MbButton(
                            text = stringResource(R.string.timetable_slot_add),
                            onClick = {
                                editorTarget = ""
                                editorRevision = null
                                vm.openNewSlotSheet()
                            },
                            variant = MbButtonVariant.Quiet,
                        )
                    }
                } else null,
            )

            // Generation progress banner while a publication's 14-day windows are still materialising.
            vm.publication?.let { pub ->
                val bannerText = if (pub.done) {
                    stringResource(R.string.timetable_notice_published)
                } else {
                    pub.materialisedUntil ?: pub.affectedFrom
                }
                MbBanner(
                    kind = if (pub.done) MbBannerKind.Success else MbBannerKind.Info,
                    text = bannerText,
                    actionLabel = if (!pub.done) stringResource(R.string.action_continue) else null,
                    onAction = if (!pub.done) {
                        { scope.launch { vm.pollPublication() } }
                    } else null,
                    modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
                )
            }

            vm.problem?.let { p ->
                MbBanner(
                    kind = MbBannerKind.Error,
                    text = p.title,
                    onClose = vm::clearProblem,
                    closeLabel = stringResource(R.string.action_close),
                    modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
                )
            }
            if (staleSlot) {
                MbBanner(
                    kind = MbBannerKind.Warning,
                    text = stringResource(R.string.problem_stale_revision),
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }

            if (vm.weekOrder.isNotEmpty()) {
                val tabs = vm.weekOrder.map { day ->
                    MbTabItem(day.toString(), stringResource(weekdayStringRes(day)))
                }
                MbTabs(
                    tabs = tabs,
                    selectedId = vm.selectedWeekday.toString(),
                    onSelect = { id -> id.toIntOrNull()?.let { selectedDay = it; vm.selectWeekday(it) } },
                )
            }

            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = space.s6),
                verticalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                // Read-only week grid on tablets (≥ 600 dp; R11).
                if (isTablet && detail != null) {
                    val gridDays = detail.weekOrder.map { day ->
                        val daySlots = detail.slots
                            .filter { it.weekday == day }
                            .sortedBy { it.startTime }
                        MbWeekGridDay(
                            weekday = day,
                            label = stringResource(weekdayStringRes(day)),
                            blocks = daySlots.map { s ->
                                MbWeekGridBlock(
                                    id = s.id,
                                    title = s.groupLabel,
                                    subtitle = listOfNotNull(s.teacherName, s.roomName).joinToString(" · "),
                                    timeRange = "${s.startTime}–${s.endTime}",
                                )
                            },
                        )
                    }
                    MbWeekGrid(
                        days = gridDays,
                        arabicIndic = arabicIndic,
                        modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
                    )
                }

                // Time-ordered day list with explicit gaps (no drag/resize on phones).
                val daySlots = vm.slotsForSelectedDay
                if (daySlots.isEmpty()) {
                    MbEmptyState(text = stringResource(R.string.timetable_none))
                } else {
                    daySlots.forEachIndexed { index, slot ->
                        if (index > 0 && daySlots[index - 1].endTime < slot.startTime) {
                            MbListRow(
                                primary = "${daySlots[index - 1].endTime}–${slot.startTime}",
                                secondary = stringResource(R.string.timetable_none),
                                enabled = false,
                            )
                        }
                        MbListRow(
                            primary = slot.groupLabel,
                            secondary = listOfNotNull(slot.teacherName, slot.roomName).joinToString(" · "),
                            trailing = { BidiTimeText("${slot.startTime}–${slot.endTime}", arabicIndic = arabicIndic) },
                            onClick = if (isDraft) {
                                {
                                    editorTarget = slot.id
                                    editorRevision = slot.revision
                                    vm.openEditSlotSheet(slot)
                                }
                            } else null,
                        )
                    }
                }

                // Check: blocking items and non-blocking warnings.
                vm.check?.let { chk ->
                    if (chk.blocking.isNotEmpty()) {
                        MbSectionHeader(text = stringResource(R.string.timetable_blocking_title))
                        chk.blocking.forEach { b ->
                            MbBanner(
                                kind = MbBannerKind.Error,
                                text = listOfNotNull(b.resourceName, b.groupLabel, "${b.startTime}–${b.endTime}").filter { it.isNotEmpty() }.joinToString(" · "),
                                modifier = Modifier.padding(horizontal = space.s4),
                            )
                        }
                    }
                    if (chk.warnings.isNotEmpty()) {
                        MbSectionHeader(text = stringResource(R.string.timetable_warnings_title))
                        chk.warnings.forEach { w ->
                            MbBanner(
                                kind = MbBannerKind.Warning,
                                text = w.message,
                                modifier = Modifier.padding(horizontal = space.s4),
                            )
                        }
                    }
                }

                // Preview & publish controls for drafts.
                if (isDraft) {
                    Row(
                        modifier = Modifier.padding(horizontal = space.s4),
                        horizontalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        MbButton(
                            text = stringResource(R.string.timetable_preview_publish),
                            onClick = { scope.launch { vm.loadPreview() } },
                            variant = MbButtonVariant.Secondary,
                            loading = vm.loading,
                        )
                    }
                }

                vm.preview?.let { p ->
                    MbSectionHeader(text = stringResource(R.string.timetable_preview_title))
                    Column(
                        modifier = Modifier.padding(horizontal = space.s4),
                        verticalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        MbListRow(
                            primary = stringResource(R.string.timetable_preview_students),
                            trailing = { BidiTimeText(p.studentCount.toString(), arabicIndic = arabicIndic) },
                        )
                        MbListRow(
                            primary = stringResource(R.string.timetable_preview_guardians),
                            trailing = { BidiTimeText(p.guardianCount.toString(), arabicIndic = arabicIndic) },
                        )
                        if (p.sessions.orphanedOneOffs > 0) {
                            MbCheckbox(
                                checked = confirmOrphans,
                                onCheckedChange = { confirmOrphans = it },
                                label = stringResource(R.string.timetable_preview_confirm_one_offs),
                            )
                        }
                        MbButton(
                            text = stringResource(R.string.timetable_publish),
                            onClick = { scope.launch { vm.publish(confirmOrphans) } },
                            enabled = p.blocking.isEmpty() && (p.sessions.orphanedOneOffs == 0 || confirmOrphans),
                            loading = vm.loading,
                        )
                    }
                }
            }
        }
    }

    if (vm.slotSheetOpen) {
        SlotEditorSheet(
            vm = vm,
            groups = groups,
            teachers = teachers,
            rooms = rooms,
            onClose = {
                editorTarget = null
                editorRevision = null
                vm.closeSlotSheet()
            },
        )
    }
}

@Composable
private fun SlotEditorSheet(
    vm: TimetableEditorViewModel,
    groups: List<GroupRef>,
    teachers: List<NamedRef>,
    rooms: List<NamedRef>,
    onClose: () -> Unit,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val editing = vm.editingSlot
    var groupId by rememberSaveable(editing?.id) { mutableStateOf(editing?.groupId ?: groups.firstOrNull()?.id.orEmpty()) }
    var teacherId by rememberSaveable(editing?.id) { mutableStateOf(editing?.teacherId.orEmpty()) }
    var roomId by rememberSaveable(editing?.id) { mutableStateOf(editing?.roomId.orEmpty()) }
    var startTime by rememberSaveable(editing?.id) { mutableStateOf(editing?.startTime ?: "08:00") }
    var endTime by rememberSaveable(editing?.id) { mutableStateOf(editing?.endTime ?: "09:00") }
    val errors = vm.slotProblem?.errors.orEmpty()

    MbBottomSheet(
        onDismiss = onClose,
        title = stringResource(if (editing == null) R.string.timetable_slot_add else R.string.timetable_slot_change),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            // Inline server problem from localized `title` + `errors` + `clashes`.
            vm.slotProblem?.let { p ->
                MbBanner(kind = MbBannerKind.Error, text = p.title)
                p.clashes.forEach { c ->
                    MbBanner(
                        kind = MbBannerKind.Error,
                        text = listOfNotNull(c.resourceName, c.groupLabel, "${c.startTime}–${c.endTime}").filter { it.isNotEmpty() }.joinToString(" · "),
                    )
                }
            }

            if (groups.isNotEmpty()) {
                MbSelect(
                    options = groups.map { MbOption(it.id, it.label) },
                    selectedId = groupId.ifBlank { null },
                    onSelect = { groupId = it },
                    label = stringResource(R.string.timetable_field_group),
                    error = errors["group_id"],
                )
            }

            // 5-minute step time pickers (no drag/resize on phones).
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                MbTextField(
                    value = startTime,
                    onValueChange = { startTime = it },
                    label = stringResource(R.string.timetable_field_start),
                    kind = MbFieldKind.Time,
                    error = errors["start_time"],
                    modifier = Modifier.weight(1f),
                )
                MbButton(
                    text = "+5",
                    onClick = { startTime = TimetableEditorViewModel.stepFiveMinutes(startTime, 5) },
                    variant = MbButtonVariant.Secondary,
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                MbTextField(
                    value = endTime,
                    onValueChange = { endTime = it },
                    label = stringResource(R.string.timetable_field_end),
                    kind = MbFieldKind.Time,
                    error = errors["end_time"],
                    modifier = Modifier.weight(1f),
                )
                MbButton(
                    text = "+5",
                    onClick = { endTime = TimetableEditorViewModel.stepFiveMinutes(endTime, 5) },
                    variant = MbButtonVariant.Secondary,
                )
            }

            if (teachers.isNotEmpty()) {
                MbSelect(
                    options = listOf(MbOption("", stringResource(R.string.timetable_none))) + teachers.map { MbOption(it.id, it.name) },
                    selectedId = teacherId,
                    onSelect = { teacherId = it },
                    label = stringResource(R.string.timetable_field_teacher),
                    error = errors["teacher_id"],
                )
            }
            if (rooms.isNotEmpty()) {
                MbSelect(
                    options = listOf(MbOption("", stringResource(R.string.timetable_none))) + rooms.map { MbOption(it.id, it.name) },
                    selectedId = roomId,
                    onSelect = { roomId = it },
                    label = stringResource(R.string.timetable_field_room),
                    error = errors["room_id"],
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                MbButton(
                    text = stringResource(R.string.action_save),
                    onClick = {
                        scope.launch {
                            if (vm.saveSlot(
                                groupId = groupId,
                                weekday = vm.selectedWeekday,
                                startTime = startTime,
                                endTime = endTime,
                                teacherId = teacherId.ifBlank { null },
                                roomId = roomId.ifBlank { null },
                            )) onClose()
                        }
                    },
                    enabled = groupId.isNotBlank(),
                    loading = vm.loading,
                )
                if (editing != null) {
                    MbButton(
                        text = stringResource(R.string.timetable_slot_remove),
                        onClick = { scope.launch { if (vm.removeEditingSlot()) onClose() } },
                        variant = MbButtonVariant.Danger,
                        loading = vm.loading,
                    )
                }
            }
        }
    }
}
