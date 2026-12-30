package com.manbitna.app.extrasessions

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.manbitna.app.R
import com.manbitna.app.api.ExtraSession
import com.manbitna.app.api.ExtraSessionAdded
import com.manbitna.app.api.FreeTeacher
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionType
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbMissing
import com.manbitna.app.ui.components.MbOption
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTimePicker
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.Needs
import com.manbitna.app.ui.components.monthStyleOf
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** What the form offers: the reader's groups, the active types, and the rooms when the school lets the reader list them. */
private data class FormOptions(val groups: List<GroupRef>, val types: List<SessionType>, val rooms: List<NamedRef>)

private suspend fun <T> optional(read: suspend () -> T): T? = try {
    read()
} catch (cancelled: CancellationException) {
    throw cancelled
} catch (_: Exception) {
    null
}

/**
 * Add or edit an extra session (FR-001, FR-002, FR-014, FR-025), in steps on a phone: when and where (with the live
 * check under the room), the teacher for the direction (free first), then the type, reason and note.
 */
@Composable
internal fun ExtraSessionFormScreen(
    api: SchedulingApi,
    office: Boolean,
    sessionId: String?,
    groupId: String?,
    date: String?,
    today: LocalDate,
    monthNames: String?,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    onOpenSession: (ExtraSession) -> Unit = {},
    onAddGroup: () -> Unit = {},
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val scope = rememberCoroutineScope()
    val state = rememberScreenDraft("extra-session-form") { ExtraSessionFormState(office, sessionId, groupId, date) }
    var options by remember { mutableStateOf<FormOptions?>(null) }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    var attempt by remember { mutableIntStateOf(0) }

    LaunchedEffect(api, attempt) {
        failure = null
        try {
            coroutineScope {
                val groups = async { api.listGroups().filter { !it.archived }.map { GroupRef(it.id, it.label) } }
                val types = async { api.listExtraSessionTypes() }
                val rooms = async { optional { api.listRooms() }?.filter { !it.archived }?.map { NamedRef(it.id, it.name) }.orEmpty() }
                val editing = sessionId?.takeIf { !state.prefilled }?.let { id -> async { api.getExtraSession(id) } }
                editing?.await()?.let { state.prefill(it.session) }
                options = FormOptions(groups.await(), types.await(), rooms.await())
            }
            if (state.typeId == null) state.typeId = options?.types?.firstOrNull()?.id
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }

    // The live check, 300 ms after the last change of what it reads (FR-011, web-routes `delay:300ms`).
    val checkInput = state.checkInput()
    LaunchedEffect(checkInput) {
        val input = checkInput
        if (input == null) {
            state.check = null
            return@LaunchedEffect
        }
        state.checking = true
        try {
            delay(300)
            state.answered(optional { api.checkExtraSession(input) })
        } finally {
            state.checking = false
        }
    }

    val back: () -> Unit = { if (state.done != null || !state.previous()) onBack() }
    BackHandler(state.done == null && state.step != ExtraStep.When) { state.previous() }

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(if (state.editing) R.string.extra_edit_title else R.string.extra_add_action),
            subtitle = stringResource(
                when (state.step) {
                    ExtraStep.When -> R.string.extra_step_when
                    ExtraStep.Teacher -> R.string.extra_picker_title
                    ExtraStep.Why -> R.string.extra_step_why
                },
            ).takeIf { state.done == null },
            onBack = back,
        )
        Column(
            // Each step starts at its top.
            Modifier.weight(1f).verticalScroll(remember(state.step) { ScrollState(0) }).padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            val loaded = options
            state.done?.let { banner ->
                MbBanner(MbBannerKind.Success, stringResource(banner))
                state.saved?.let { s ->
                    MbListCard {
                        MbListRow(
                            primary = extraWhenLine(s.group.label, s.date, s.start, s.end, s.room?.name, monthNames),
                            secondary = s.type.label, icon = R.drawable.ic_calendar, chevron = true, showDivider = false,
                            onClick = { onOpenSession(s) },
                        )
                    }
                }
                MbButton(
                    stringResource(if (office) R.string.extra_form_back_list else R.string.extra_form_back),
                    onBack,
                    Modifier.fillMaxWidth(),
                    MbButtonVariant.Secondary,
                )
                return@Column
            }
            failure?.let {
                MbEmptyState(text = failureText(it), actionLabel = stringResource(R.string.sync_retry), onAction = { attempt++ })
                return@Column
            }
            if (loaded == null || !state.prefilled) {
                MbSkeleton(rows = 4)
                return@Column
            }
            if (loaded.groups.isEmpty() && !state.editing) {
                MbMissing(Needs.Group, onAddGroup.takeIf { office })
                return@Column
            }
            if (!state.editable) MbBanner(MbBannerKind.Warning, stringResource(R.string.extra_error_not_editable))
            state.problem?.let { MbBanner(MbBannerKind.Error, problemText(it), onClose = { state.problem = null }) }
            when (state.step) {
                ExtraStep.When -> WhenStep(state, loaded, today, monthNames)
                ExtraStep.Teacher -> TeacherStep(state, loaded, monthNames)
                ExtraStep.Why -> WhyStep(state, loaded, monthNames) { draft ->
                    val input = state.input(draft) ?: return@WhyStep
                    scope.launch {
                        state.saving = true
                        state.problem = null
                        try {
                            val editing = state.editingId
                            state.done = if (editing != null) {
                                state.saved = api.editExtraSession(editing, input)
                                R.string.extra_updated_banner
                            } else when (val added = api.addExtraSession(input)) {
                                is ExtraSessionAdded.Draft -> R.string.extra_draft_banner
                                is ExtraSessionAdded.Live -> {
                                    state.saved = added.session
                                    if (office) R.string.extra_added_banner_office else R.string.extra_added_banner
                                }
                            }
                        } catch (cancelled: CancellationException) {
                            throw cancelled
                        } catch (refused: ProblemException) {
                            state.refused(refused.problem)
                        } finally {
                            state.saving = false
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun WhenStep(state: ExtraSessionFormState, options: FormOptions, today: LocalDate, monthNames: String?) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    BasicText(stringResource(R.string.extra_form_lead), style = type.body.copy(color = colors.fg2))
    val group = options.groups.firstOrNull { it.id == state.groupId }
    if (state.groupLocked) {
        MbTextField(group?.label.orEmpty(), {}, stringResource(R.string.extra_field_group), readOnly = true)
    } else {
        MbSelect(
            options = options.groups.map { MbOption(it.id, it.label) },
            selectedId = state.groupId.ifBlank { null },
            onSelect = { state.groupId = it },
            label = stringResource(R.string.extra_field_group),
        )
        if (!state.office) MbFieldMessage(stringResource(R.string.extra_field_group_hint))
    }
    val dateErrors = state.findings("date")
    MbDatePicker(
        label = stringResource(R.string.extra_field_date),
        value = runCatching { LocalDate.parse(state.date) }.getOrNull(),
        onChange = { state.date = it.toString() },
        today = today,
        minDate = today,
        monthStyle = monthStyleOf(monthNames),
        error = dateErrors.firstOrNull { it.severity == "block" }?.text,
    )
    MbFieldMessage(stringResource(R.string.extra_field_date_hint))
    val timeBlock = state.findings("time").firstOrNull { it.severity == "block" }?.text
        ?: stringResource(R.string.timetable_error_time_order).takeIf { state.timeReversed }
    MbTimePicker(stringResource(R.string.extra_field_start), state.start, state::pickStart)
    MbTimePicker(stringResource(R.string.extra_field_end), state.end, state::pickEnd, error = timeBlock)
    MbSelect(
        options = listOf(MbOption(NO_ROOM, stringResource(R.string.extra_room_none))) + options.rooms.map { MbOption(it.id, it.name) },
        selectedId = state.roomId ?: NO_ROOM,
        onSelect = { state.roomId = it.takeIf { id -> id != NO_ROOM } },
        label = stringResource(R.string.extra_field_room),
        error = state.findings("room").firstOrNull { it.severity == "block" }?.text,
    )
    val freeRooms = state.check?.freeRooms.orEmpty()
    if (freeRooms.isNotEmpty()) {
        BasicText(stringResource(R.string.extra_free_rooms), style = type.small.copy(color = colors.fg2))
        ExtraChipRow {
            freeRooms.forEach { room -> ExtraChoiceChip(room.name, state.roomId == room.id, { state.roomId = room.id }) }
            ExtraChoiceChip(stringResource(R.string.extra_room_none), state.roomId == null, { state.roomId = null })
        }
    }
    if (state.whenComplete) ExtraCheckBlock(state.check, state.roomId != null)
    MbButton(stringResource(R.string.extra_step_next), state::next, Modifier.fillMaxWidth(), enabled = state.canLeaveWhen && state.editable)
}

/** The direction's teacher step (FR-014): who is free first, then who is not, with why. */
@Composable
private fun TeacherStep(state: ExtraSessionFormState, options: FormOptions, monthNames: String?) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val group = options.groups.firstOrNull { it.id == state.groupId }?.label
    BasicText(extraWhenLine(group, state.date, state.start, state.end, null, monthNames), style = type.small.copy(color = colors.fg2))
    val teachers = state.check?.freeTeachers
    if (teachers == null) {
        MbSkeleton(rows = 3)
        return
    }
    val (teaching, others) = teachers.partition { it.teaching }
    val (free, busy) = teaching.partition { it.free }
    TeacherGroup(stringResource(R.string.extra_teachers_free), free, state)
    TeacherGroup(stringResource(R.string.extra_teachers_busy), busy, state)
    TeacherGroup(stringResource(R.string.staff_other_employees), others, state)
    state.findings("teacher").forEach { FindingLine(it) }
    MbButton(stringResource(R.string.extra_step_next), state::next, Modifier.fillMaxWidth(), enabled = state.teacherId != null)
}

@Composable
private fun TeacherGroup(title: String, teachers: List<FreeTeacher>, state: ExtraSessionFormState) {
    if (teachers.isEmpty()) return
    MbSectionHeader(title, horizontalPadding = 0.dp)
    MbListCard {
        teachers.forEachIndexed { i, t ->
            MbListRow(
                primary = t.name,
                secondary = t.whyNot,
                selected = state.teacherId == t.id,
                icon = if (state.teacherId == t.id) R.drawable.ic_circle_check else R.drawable.ic_user,
                showDivider = i < teachers.lastIndex,
                onClick = { state.pickTeacher(t.id) },
            )
        }
    }
}

@Composable
private fun WhyStep(state: ExtraSessionFormState, options: FormOptions, monthNames: String?, onSave: (draft: Boolean) -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val group = options.groups.firstOrNull { it.id == state.groupId }?.label
    val room = options.rooms.firstOrNull { it.id == state.roomId }?.name ?: state.check?.freeRooms?.firstOrNull { it.id == state.roomId }?.name
    MbListCard {
        MbListRow(
            primary = extraWhenLine(group, state.date, state.start, state.end, room, monthNames),
            secondary = state.check?.freeTeachers?.firstOrNull { it.id == state.teacherId }?.name,
            trailing = { BasicText(stringResource(R.string.extra_edit), style = type.bodyStrong.copy(color = colors.mainText)) },
            showDivider = false,
            onClick = { state.step = ExtraStep.When },
        )
    }
    state.check?.findings?.filter { it.severity != "info" }?.forEach { FindingLine(it) }
    BasicText(stringResource(R.string.extra_field_type), Modifier.semantics { heading() }, style = type.caption.copy(color = colors.fg))
    ExtraChipRow {
        options.types.forEach { t -> ExtraChoiceChip(t.label, state.typeId == t.id, { state.typeId = t.id }) }
    }
    MbTextArea(
        value = state.reason,
        onValueChange = { state.reason = it },
        label = stringResource(R.string.extra_field_reason),
        maxChars = REASON_MAX,
        help = stringResource(R.string.extra_field_reason_hint),
        error = stringResource(R.string.extra_error_reason_length).takeIf { state.reasonTooLong },
    )
    MbTextArea(
        value = state.note,
        onValueChange = { state.note = it },
        label = stringResource(R.string.extra_field_note),
        maxChars = NOTE_MAX,
        help = stringResource(R.string.extra_field_note_hint),
        error = stringResource(R.string.extra_error_note_length).takeIf { state.noteTooLong },
    )
    BasicText(
        stringResource(
            when {
                state.editing -> R.string.extra_edit_families_hint
                state.office -> R.string.extra_form_footer_office
                else -> R.string.extra_form_footer_teacher
            },
        ),
        style = type.small.copy(color = colors.fg2),
    )
    val primary = when {
        state.editing -> R.string.extra_edit_submit
        state.office -> R.string.extra_apply_now
        else -> R.string.extra_submit
    }
    MbButtonRow { button ->
        if (state.office && !state.editing) {
            MbButton(stringResource(R.string.extra_save_draft), { onSave(true) }, button, MbButtonVariant.Secondary, enabled = state.canSubmit)
        }
        MbButton(stringResource(primary), { onSave(false) }, button, loading = state.saving, enabled = state.canSubmit)
    }
}

private const val NO_ROOM = "none"
