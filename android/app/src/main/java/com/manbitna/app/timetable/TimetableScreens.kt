package com.manbitna.app.timetable

import com.manbitna.app.followup.LocalRows
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbIconButton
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
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbMissing
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbTabs
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTimePicker
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.Needs
import com.manbitna.app.ui.components.MbWeekGrid
import com.manbitna.app.ui.components.MbWeekGridBlock
import com.manbitna.app.ui.components.MbWeekGridDay
import com.manbitna.app.ui.components.weekdayStringRes
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.timeRange
import kotlinx.coroutines.launch
import java.time.LocalDate

/** US4 Timetable versions list with create / clone-as-special form. */
@Composable
internal fun TimetableVersionsScreen(
    vm: TimetableEditorViewModel,
    source: QueueSource,
    onOpenVersion: (String) -> Unit,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    /** Opens on the form of a new draft. */
    creating: Boolean = false,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var showCreate by rememberSaveable { mutableStateOf(creating) }
    var kind by rememberSaveable { mutableStateOf("regular") }
    var label by rememberScreenDraft("timetable-label") { mutableStateOf("") }
    val schoolToday = LocalDate.now(LocalMbDateSettings.current.zoneId).toString()
    var effectiveFrom by rememberSaveable { mutableStateOf(schoolToday) }
    var effectiveTo by rememberSaveable { mutableStateOf("") }
    var cloneFromId by rememberSaveable { mutableStateOf("") }
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }

    LoadEffect("timetables", vm) { if (!vm.loadVersions()) markFailed() }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.timetable_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
            actions = {
                MbIconButton(R.drawable.ic_plus, stringResource(R.string.timetable_new), { showCreate = true })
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
        val dates = schoolDates()
        LocalRows(
            source, "/timetables/print", stringResource(R.string.timetable_title), stringResource(R.string.timetable_no_draft),
            rows = vm.versions.map { v ->
                MbDataRow(
                    v.id, v.label,
                    if (v.effectiveTo == null) stringResource(R.string.timetable_dates_open, dates.date(v.effectiveFrom))
                    else stringResource(R.string.timetable_dates_range, dates.date(v.effectiveFrom), dates.date(v.effectiveTo)),
                    chip = when (v.status) {
                        "published" -> MbDataChip(MbStatusKind.Present, stringResource(R.string.timetable_status_published))
                        "draft" -> MbDataChip(MbStatusKind.Late, stringResource(R.string.timetable_status_draft))
                        "superseded" -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.timetable_status_superseded))
                        "discarded" -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.timetable_status_discarded))
                        else -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.timetable_status_withdrawn))
                    },
                )
            },
            modifier = Modifier.weight(1f).padding(top = space.s2),
            state = state,
            onState = { state = it },
            onOpen = onOpenVersion,
        )
        if (showCreate) {
            MbBottomSheet(onDismiss = { showCreate = false }, title = stringResource(R.string.timetable_new)) {
                Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    vm.problem?.let { MbBanner(MbBannerKind.Error, it.title) }
                    MbSegmented(
                        options = listOf(
                            MbOption("regular", stringResource(R.string.timetable_kind_regular)),
                            MbOption("special", stringResource(R.string.timetable_kind_special)),
                        ),
                        selectedId = kind,
                        onSelect = { kind = it },
                    )
                    MbTextField(label, { label = it }, label = stringResource(R.string.timetable_field_label))
                    MbDateField(effectiveFrom, { effectiveFrom = it }, label = stringResource(R.string.timetable_field_from))
                    if (kind == "special") {
                        MbDateField(effectiveTo, { effectiveTo = it }, label = stringResource(R.string.timetable_field_to))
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
    staff: SlotChoices = SlotChoices(),
    arabicIndic: Boolean = false,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    /** Opens on a new lesson of this group (from its empty week). */
    newForGroup: String? = null,
    onAddGroup: (() -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var confirmOrphans by remember { mutableStateOf(false) }
    var selectedDay by rememberSaveable(timetableId) { mutableStateOf<Int?>(null) }
    var editorTarget by rememberSaveable(timetableId) { mutableStateOf(newForGroup?.let { "" }) }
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
                    schoolDates().date(pub.materialisedUntil ?: pub.affectedFrom)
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
                    .padding(top = space.s3, bottom = space.s6),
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
                                    timeRange = timeRange(s.startTime, s.endTime),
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
                    MbEmptyState(text = stringResource(R.string.wg_day_empty))
                } else {
                    daySlots.forEachIndexed { index, slot ->
                        if (index > 0 && daySlots[index - 1].endTime < slot.startTime) {
                            MbListRow(
                                primary = timeRange(daySlots[index - 1].endTime, slot.startTime, LocalMbDigits.current),
                                secondary = stringResource(R.string.wg_day_empty),
                                enabled = false,
                            )
                        }
                        MbListRow(
                            primary = slot.groupLabel,
                            secondary = listOfNotNull(slot.teacherName, slot.roomName).joinToString(" · "),
                            trailing = { BidiTimeText(timeRange(slot.startTime, slot.endTime), arabicIndic = arabicIndic) },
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
                                text = listOfNotNull(b.resourceName, b.groupLabel, timeRange(b.startTime, b.endTime, LocalMbDigits.current)).filter { it.isNotEmpty() }.joinToString(" · "),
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
                            // The lessons it is about (003 FR-028).
                            detail?.slots.orEmpty().filter { it.id in w.slotIds }.forEach { slot ->
                                MbListRow(
                                    primary = slot.groupLabel,
                                    secondary = listOfNotNull(
                                        stringResource(weekdayStringRes(slot.weekday)), timeRange(slot.startTime, slot.endTime, LocalMbDigits.current), slot.teacherName,
                                    ).joinToString(" · "),
                                    onClick = if (!isDraft) null else {
                                        {
                                            selectedDay = slot.weekday
                                            vm.selectWeekday(slot.weekday)
                                            editorTarget = slot.id
                                            editorRevision = slot.revision
                                            vm.openEditSlotSheet(slot)
                                        }
                                    },
                                )
                            }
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
            staff = staff,
            presetGroup = newForGroup,
            onAddGroup = onAddGroup,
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
    staff: SlotChoices,
    presetGroup: String?,
    onAddGroup: (() -> Unit)?,
    onClose: () -> Unit,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val editing = vm.editingSlot
    var groupId by rememberSaveable(editing?.id) { mutableStateOf(editing?.groupId ?: presetGroup ?: groups.firstOrNull()?.id.orEmpty()) }
    var teacherId by rememberSaveable(editing?.id) { mutableStateOf(editing?.teacherId.orEmpty()) }
    var roomId by rememberSaveable(editing?.id) { mutableStateOf(editing?.roomId.orEmpty()) }
    var startTime by rememberSaveable(editing?.id) { mutableStateOf(editing?.startTime ?: "08:00") }
    var endTime by rememberSaveable(editing?.id) { mutableStateOf(editing?.endTime ?: "09:00") }
    val errors = vm.slotProblem?.errors.orEmpty()

    MbBottomSheet(
        onDismiss = onClose,
        title = stringResource(if (editing == null) R.string.timetable_slot_add else R.string.timetable_slot_change),
    ) {
        if (groups.isEmpty()) {
            MbMissing(Needs.Group, onAddGroup)
            return@MbBottomSheet
        }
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
                        text = listOfNotNull(c.resourceName, c.groupLabel, timeRange(c.startTime, c.endTime, LocalMbDigits.current)).filter { it.isNotEmpty() }.joinToString(" · "),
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

            MbTimePicker(stringResource(R.string.timetable_field_start), startTime, { startTime = it }, error = errors["start_time"])
            MbTimePicker(stringResource(R.string.timetable_field_end), endTime, { endTime = it }, error = errors["end_time"])

            val teachers = staff.teachers(editing?.teacherId?.let { NamedRef(it, editing.teacherName.orEmpty()) })
            if (teachers.isNotEmpty()) {
                MbSelect(
                    options = listOf(MbOption("", stringResource(R.string.timetable_none))) + teachers,
                    selectedId = teacherId,
                    onSelect = { teacherId = it },
                    label = stringResource(R.string.timetable_field_teacher),
                    error = errors["teacher_id"],
                )
            }
            val rooms = staff.rooms(editing?.roomId?.let { NamedRef(it, editing.roomName.orEmpty()) })
            if (rooms.isNotEmpty()) {
                MbSelect(
                    options = listOf(MbOption("", stringResource(R.string.timetable_none))) + rooms,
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
