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
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.SessionView
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.BidiTimeText
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** US5 One-off changes & holidays screen: sessions list, change sheet, drafts queue, preview & publish. */
@Composable
fun ChangesScreen(
    vm: ChangesViewModel,
    from: String,
    to: String,
    groups: List<GroupRef> = emptyList(),
    teachers: List<NamedRef> = emptyList(),
    rooms: List<NamedRef> = emptyList(),
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    initialSessionId: String? = null,
    onCancelSession: ((String) -> Unit)? = null,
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
                MbButton(
                    text = stringResource(R.string.changes_new_session),
                    onClick = {
                        sessionId = null
                        sheetOpen = true
                    },
                    variant = MbButtonVariant.Quiet,
                )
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

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(top = space.s3, bottom = space.s6),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            // Sessions in window: tap any session to open the change sheet.
            MbSectionHeader(text = stringResource(R.string.changes_section_sessions))
            vm.sessions.forEach { s ->
                MbListRow(
                    primary = s.group.label,
                    secondary = listOfNotNull(s.sessionDate, s.room?.name, s.teacher?.name).joinToString(" · "),
                    trailing = { BidiTimeText("${s.startTime}–${s.endTime}") },
                    onClick = {
                        sessionId = s.id
                        sheetOpen = true
                    },
                )
            }

            // Drafts ready to publish (one-off changes + calendar exceptions).
            MbSectionHeader(text = stringResource(R.string.changes_drafts_waiting, vm.draftChanges.size))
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
                    label = "${ex.label} (${ex.startsOn}–${ex.endsOn})",
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }

            if (vm.selectedChangeIds.isNotEmpty() || vm.selectedExceptionIds.isNotEmpty()) {
                Row(
                    modifier = Modifier.padding(horizontal = space.s4),
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    MbButton(
                        text = stringResource(R.string.changes_preview_action),
                        onClick = { scope.launch { vm.previewPublish() } },
                        variant = MbButtonVariant.Secondary,
                        loading = vm.loading,
                    )
                    MbButton(
                        text = stringResource(R.string.changes_publish_action),
                        onClick = { scope.launch { vm.publishSelected() } },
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
        }
    }

    if (sheetOpen && (sessionId == null || sheetSession != null)) {
        ChangeDraftSheet(
            vm = vm,
            session = sheetSession,
            groups = groups,
            teachers = teachers,
            rooms = rooms,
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
    teachers: List<NamedRef>,
    rooms: List<NamedRef>,
    onCancelSession: ((String) -> Unit)?,
    onDismiss: () -> Unit,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var kind by rememberSaveable(session?.id) { mutableStateOf(if (session == null) "add" else "room") }
    var reason by rememberScreenDraft("session-change-reason/${session?.id.orEmpty()}") { mutableStateOf("") }
    var roomId by rememberSaveable(session?.id) { mutableStateOf(session?.room?.id.orEmpty()) }
    var teacherId by rememberSaveable(session?.id) { mutableStateOf(session?.teacher?.id.orEmpty()) }
    var startTime by rememberSaveable(session?.id) { mutableStateOf(session?.startTime ?: "08:00") }
    var endTime by rememberSaveable(session?.id) { mutableStateOf(session?.endTime ?: "09:00") }
    var groupId by rememberSaveable(session?.id) { mutableStateOf(session?.group?.id ?: groups.firstOrNull()?.id.orEmpty()) }
    var sessionDate by rememberSaveable(session?.id) { mutableStateOf(session?.sessionDate.orEmpty()) }

    val availableKinds = if (session == null) listOf("add") else listOf("room", "time", "teacher")

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(if (session == null) R.string.changes_new_title else R.string.changes_change_title),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbSelect(
                options = availableKinds.map { MbOption(it, stringResource(changeKindRes(it))) },
                selectedId = kind,
                onSelect = { kind = it },
                label = stringResource(R.string.changes_field_kind),
            )
            if (kind == "room" || kind == "add") {
                MbSelect(
                    options = listOf(MbOption("", stringResource(R.string.changes_no_room))) + rooms.map { MbOption(it.id, it.name) },
                    selectedId = roomId,
                    onSelect = { roomId = it },
                    label = stringResource(R.string.changes_field_room),
                )
            }
            if (kind == "teacher" || kind == "add") {
                MbSelect(
                    options = listOf(MbOption("", stringResource(R.string.changes_no_teacher))) + teachers.map { MbOption(it.id, it.name) },
                    selectedId = teacherId,
                    onSelect = { teacherId = it },
                    label = stringResource(R.string.changes_field_teacher),
                )
            }
            if (kind == "time" || kind == "add") {
                MbTextField(startTime, { startTime = it }, label = stringResource(R.string.changes_field_start), kind = MbFieldKind.Time)
                MbTextField(endTime, { endTime = it }, label = stringResource(R.string.changes_field_end), kind = MbFieldKind.Time)
            }
            if (kind == "add") {
                if (groups.isNotEmpty()) {
                    MbSelect(
                        options = groups.map { MbOption(it.id, it.label) },
                        selectedId = groupId.ifBlank { null },
                        onSelect = { groupId = it },
                        label = stringResource(R.string.changes_field_group),
                    )
                }
                MbTextField(sessionDate, { sessionDate = it }, label = stringResource(R.string.changes_field_date), kind = MbFieldKind.Ltr)
            }
            MbTextArea(
                value = reason,
                onValueChange = { reason = it },
                label = stringResource(R.string.changes_form_title),
                required = true,
            )
            MbButton(
                text = stringResource(R.string.changes_draft_action),
                onClick = {
                    scope.launch {
                        val ok = vm.draftChange(
                            kind = kind,
                            sessionId = session?.id,
                            reason = reason,
                            roomId = if (kind == "room" || kind == "add") roomId else null,
                            startTime = if (kind == "time" || kind == "add") startTime else null,
                            endTime = if (kind == "time" || kind == "add") endTime else null,
                            teacherId = if (kind == "teacher" || kind == "add") teacherId else null,
                            groupId = if (kind == "add") groupId else null,
                            sessionDate = if (kind == "add") sessionDate else null,
                        )
                        if (ok) onDismiss()
                    }
                },
                enabled = vm.isReasonValid(reason),
                loading = vm.loading,
            )
            // 038 FR-047: cancelling has its own confirmation, applied at once.
            if (session != null && onCancelSession != null) {
                MbButton(stringResource(R.string.session_cancel_action), { onDismiss(); onCancelSession(session.id) }, variant = MbButtonVariant.Danger)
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
