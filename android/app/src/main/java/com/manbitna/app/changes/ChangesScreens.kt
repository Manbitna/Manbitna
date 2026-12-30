package com.manbitna.app.changes

import com.manbitna.app.home.LoadEffect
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
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.timetable.SlotChoices
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.SessionView
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.BidiTimeText
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTimePicker
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.timeRange
import kotlinx.coroutines.launch
import java.time.LocalDate

/** US5 One-off changes & holidays screen: sessions list, change sheet, drafts queue, preview & publish. */
@Composable
fun ChangesScreen(
    vm: ChangesViewModel,
    from: String,
    to: String,
    groups: List<GroupRef> = emptyList(),
    staff: SlotChoices = SlotChoices(),
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    initialSessionId: String? = null,
    onCancelSession: ((String) -> Unit)? = null,
    /** Only this teacher's lessons: those a departed teacher left (003 FR-027). */
    teacherId: String? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var sessionId by rememberSaveable(initialSessionId) { mutableStateOf(initialSessionId) }
    var sheetOpen by rememberSaveable(initialSessionId) { mutableStateOf(initialSessionId != null) }
    val sheetSession = vm.sessions.firstOrNull { it.id == sessionId }

    LoadEffect("changes", vm, from, to) { if (!vm.load(from, to)) markFailed() }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.changes_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
            actions = {
                MbIconButton(R.drawable.ic_plus, stringResource(R.string.changes_new_session), {
                    sessionId = null
                    sheetOpen = true
                })
            },
        )

        vm.problem?.let { p ->
            if (p.title.isNotBlank()) {
                MbBanner(
                    kind = MbBannerKind.Error,
                    text = p.title,
                    onClose = vm::clearProblem,
                    closeLabel = stringResource(R.string.action_close),
                    modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
                )
            }
        }

        if (vm.lastPublished != null) {
            MbBanner(
                kind = MbBannerKind.Success,
                text = stringResource(R.string.changes_notice_published),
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
            val dates = schoolDates()
            // The drafts come first: the week under them is long.
            val drafts = vm.draftChanges.size + vm.draftExceptions.size
            if (drafts > 0) MbSectionHeader(text = stringResource(R.string.changes_drafts_waiting, drafts))
            vm.draftChanges.forEach { ch ->
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = space.s4),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    MbCheckbox(
                        checked = ch.id in vm.selectedChangeIds,
                        onCheckedChange = { vm.toggleChangeSelection(ch.id) },
                        label = "${stringResource(changeKindRes(ch.kind))} · ${ch.reason}",
                        modifier = Modifier.weight(1f),
                    )
                    MbButton(
                        text = stringResource(R.string.changes_discard),
                        onClick = { scope.launch { vm.discardChange(ch.id) } },
                        variant = MbButtonVariant.Quiet,
                    )
                }
            }
            vm.draftExceptions.forEach { ex ->
                MbCheckbox(
                    checked = ex.id in vm.selectedExceptionIds,
                    onCheckedChange = { vm.toggleExceptionSelection(ex.id) },
                    label = "${ex.label} (${dates.date(ex.startsOn)} – ${dates.date(ex.endsOn)})",
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }

            if (vm.selectedChangeIds.isNotEmpty() || vm.selectedExceptionIds.isNotEmpty()) {
                MbCheckbox(
                    vm.notifyFamilies, { vm.notifyFamilies = it }, stringResource(R.string.changes_notify_families),
                    Modifier.padding(horizontal = space.s4),
                )
                MbFieldMessage(stringResource(R.string.changes_notify_help), Modifier.padding(horizontal = space.s4))
                MbButtonRow(Modifier.padding(horizontal = space.s4)) { button ->
                    MbButton(
                        text = stringResource(R.string.changes_preview_title),
                        onClick = { scope.launch { vm.previewPublish() } },
                        modifier = button,
                        variant = MbButtonVariant.Secondary,
                        loading = vm.loading,
                    )
                    MbButton(
                        text = stringResource(R.string.changes_publish_action),
                        onClick = { scope.launch { vm.publishSelected() } },
                        modifier = button,
                        loading = vm.loading,
                    )
                }
            }

            vm.preview?.let { p ->
                MbSectionHeader(text = stringResource(R.string.changes_preview_title))
                MbListRow(
                    primary = stringResource(R.string.timetable_preview_students),
                    trailing = { BidiTimeText(p.studentCount.toString()) },
                )
                MbListRow(
                    primary = stringResource(R.string.timetable_preview_guardians),
                    trailing = { BidiTimeText(p.guardianCount.toString()) },
                )
            }

            // Sessions in window: tap any session to open the change sheet.
            MbSectionHeader(text = stringResource(R.string.changes_section_sessions))
            vm.sessions.filter { teacherId == null || it.teacher?.id == teacherId && it.needsTeacher == "teacher_ended" }.forEach { s ->
                MbListRow(
                    primary = s.group.label,
                    secondary = listOfNotNull(dates.day(s.sessionDate), s.room?.name, s.teacher?.name).joinToString(" · "),
                    trailing = { BidiTimeText(timeRange(s.startTime, s.endTime)) },
                    onClick = {
                        sessionId = s.id
                        sheetOpen = true
                    },
                )
            }
        }
    }

    if (sheetOpen && (sessionId == null || sheetSession != null)) {
        ChangeDraftSheet(
            vm = vm,
            session = sheetSession,
            groups = groups,
            staff = staff,
            onCancelSession = onCancelSession,
            onDismiss = { sheetOpen = false },
        )
    }
}

@Composable
private fun ChangeDraftSheet(
    vm: ChangesViewModel,
    session: SessionView?,
    groups: List<GroupRef>,
    staff: SlotChoices,
    onCancelSession: ((String) -> Unit)?,
    onDismiss: () -> Unit,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var nothing by remember(session?.id) { mutableStateOf(false) }
    var reason by rememberScreenDraft("session-change-reason/${session?.id.orEmpty()}") { mutableStateOf("") }
    var roomId by rememberSaveable(session?.id) { mutableStateOf(session?.room?.id.orEmpty()) }
    var teacherId by rememberSaveable(session?.id) { mutableStateOf(session?.teacher?.id.orEmpty()) }
    var startTime by rememberSaveable(session?.id) { mutableStateOf(session?.startTime?.take(5) ?: "08:00") }
    var endTime by rememberSaveable(session?.id) { mutableStateOf(session?.endTime?.take(5) ?: "09:00") }
    var groupId by rememberSaveable(session?.id) { mutableStateOf(session?.group?.id ?: groups.firstOrNull()?.id.orEmpty()) }
    val schoolToday = LocalDate.now(LocalMbDateSettings.current.zoneId).toString()
    var sessionDate by rememberSaveable(session?.id) { mutableStateOf(session?.sessionDate ?: schoolToday) }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(if (session == null) R.string.changes_new_title else R.string.changes_change_title),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (session != null) {
                val dates = schoolDates()
                MbListRow(
                    primary = session.group.label, secondary = "${dates.day(session.sessionDate)} · ${timeRange(session.startTime, session.endTime, dates.digits)}",
                    showDivider = false,
                )
                MbFieldMessage(stringResource(R.string.changes_help_fields))
            }
            if (session == null) {
                if (groups.isNotEmpty()) {
                    MbSelect(
                        options = groups.map { MbOption(it.id, it.label) },
                        selectedId = groupId.ifBlank { null },
                        onSelect = { groupId = it },
                        label = stringResource(R.string.changes_field_group),
                    )
                }
                MbDateField(sessionDate, { sessionDate = it }, label = stringResource(R.string.changes_field_date))
            }
            MbSelect(
                options = listOf(MbOption("", stringResource(R.string.changes_no_room))) + staff.rooms(session?.room),
                selectedId = roomId,
                onSelect = { roomId = it; nothing = false },
                label = stringResource(R.string.changes_field_room),
            )
            MbTimePicker(stringResource(R.string.changes_field_start), startTime, { startTime = it; nothing = false })
            MbTimePicker(stringResource(R.string.changes_field_end), endTime, { endTime = it; nothing = false })
            MbSelect(
                options = listOf(MbOption("", stringResource(R.string.changes_no_teacher))) + staff.teachers(session?.teacher),
                selectedId = teacherId,
                onSelect = { teacherId = it; nothing = false },
                label = stringResource(R.string.changes_field_teacher),
            )
            MbTextArea(
                value = reason,
                onValueChange = { reason = it },
                label = stringResource(R.string.changes_form_title),
                required = true,
            )
            // What became of the save is said beside the button that caused it.
            vm.problem?.let { MbBanner(MbBannerKind.Error, it.errors["kind"] ?: problemText(it)) }
            if (nothing) MbBanner(MbBannerKind.Warning, stringResource(R.string.changes_error_nothing))
            // 038 FR-047: cancelling has its own confirmation, applied at once.
            val cancel = onCancelSession?.takeIf { session != null }?.let { open ->
                MbDataAction(stringResource(R.string.session_cancel_action), R.drawable.ic_x, danger = true) { onDismiss(); open(session!!.id) }
            }
            MbButtonRow(more = listOfNotNull(cancel)) { button ->
                MbButton(
                    modifier = button,
                    text = stringResource(R.string.changes_draft_action),
                    onClick = {
                        if (session != null && ChangesViewModel.changedKinds(session, roomId, teacherId, startTime, endTime).isEmpty()) {
                            nothing = true
                            return@MbButton
                        }
                        scope.launch {
                            val ok = if (session != null) vm.changeSession(session, reason, roomId, teacherId, startTime, endTime)
                            else vm.draftChange(
                                kind = "add", sessionId = null, reason = reason, roomId = roomId, startTime = startTime, endTime = endTime,
                                teacherId = teacherId, groupId = groupId, sessionDate = sessionDate,
                            )
                            if (ok) onDismiss()
                        }
                    },
                    enabled = vm.isReasonValid(reason),
                    loading = vm.loading,
                )
            }
        }
    }
}

private fun changeKindRes(kind: String): Int = when (kind) {
    "room" -> R.string.changes_kind_room
    "time" -> R.string.changes_kind_time
    "teacher" -> R.string.changes_kind_teacher
    "cancel" -> R.string.changes_kind_cancel
    "restore" -> R.string.changes_kind_restore
    else -> R.string.changes_kind_add
}
