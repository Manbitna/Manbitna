package com.manbitna.app.cover

import com.manbitna.app.home.LoadEffect
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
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
import com.manbitna.app.api.CoverDecisionRequestDto
import com.manbitna.app.api.DeskItemDto
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.presence.CoverPresenceBlock
import com.manbitna.app.presence.CoverPresenceOption
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import kotlinx.coroutines.launch

/** Cover desk screen (feature 004 US2 T079). Reached by director, admin, and coordinator from teacher home. */
@Composable
fun CoverDeskScreen(
    vm: CoverDeskViewModel,
    date: String? = null,
    onOpenOptions: (DeskItemDto) -> Unit,
    onOpenHistory: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    LoadEffect("cover-desk", vm, date) { if (!vm.load(date)) markFailed() }
    val groups = vm.grouped()

    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(stringResource(R.string.cover_desk_title))
        vm.problem?.let { Text(it.title.ifBlank { stringResource(R.string.android_school_work_unavailable) }) }
        if (vm.loading) CircularProgressIndicator()
        if (groups.isEmpty() && !vm.loading && vm.problem == null) {
            MbEmptyState(text = stringResource(R.string.cover_desk_empty))
        } else {
            groups.forEach { (state, list) ->
                MbSectionHeader(text = stringResource(coverStateLabel(state)), count = list.size.toString())
                list.forEach { item ->
                    MbListRow(
                        primary = "${item.session.group.label} · ${item.absentTeacher.name}",
                        secondary = "\u2066${item.session.startTime}-${item.session.endTime}\u2069",
                        trailing = {
                            Column {
                                if (item.absenceStatus == "confirmed") {
                                    OutlinedButton(onClick = { onOpenOptions(item) }) {
                                        Text(stringResource(R.string.cover_options_title))
                                    }
                                }
                                OutlinedButton(onClick = { onOpenHistory(item.session.id) }) {
                                    Text(stringResource(R.string.cover_action_history))
                                }
                            }
                        },
                        onClick = { if (item.absenceStatus == "confirmed") onOpenOptions(item) else onOpenHistory(item.session.id) },
                    )
                }
            }
        }
    }
}

/** Cover options sheet: free teachers first, override behind reason, blocked greyed, external invite & announcements (T079). */
@Composable
fun CoverOptionsSheet(
    vm: CoverOptionsViewModel,
    item: DeskItemDto,
    onDecided: () -> Unit,
    modifier: Modifier = Modifier,
    /** 038 FR-009 to FR-011: ask the group's guardians to come; null for whoever may not send requests. */
    presence: CoverPresenceOption? = null,
) {
    val scope = rememberCoroutineScope()
    LoadEffect("cover-options", vm, item.session.id) { if (!vm.loadOptions(item.session.id)) markFailed() }
    LoadEffect("cover-presence", item.session.id, presence) { if (presence?.load(item.session.id) == false) markFailed() }
    val originalDecisionId by rememberSaveable { mutableStateOf(item.decision?.id) }
    var selectedId by rememberSaveable { mutableStateOf<String?>(null) }
    var overrideReason by rememberScreenDraft("cover-override") { mutableStateOf("") }
    var changeReason by rememberScreenDraft("cover-change") { mutableStateOf("") }
    var note by rememberScreenDraft("cover-note") { mutableStateOf("") }
    var inviteEmail by rememberScreenDraft("cover-invite") { mutableStateOf("") }
    var allowAnnouncements by rememberSaveable { mutableStateOf(false) }
    var confirmCancel by remember { mutableStateOf(false) }

    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(stringResource(R.string.cover_options_title))
        Text("${item.session.group.label} · \u2066${item.session.startTime}–${item.session.endTime}\u2069")
        vm.problem?.let { p -> Text(p.title.ifBlank { stringResource(R.string.server_error_title) }) }
        if (originalDecisionId != item.decision?.id || vm.conflictDetected) {
            Text(stringResource(R.string.problem_cover_conflict))
            return@Column
        }
        val opts = vm.options
        if (opts == null) {
            if (vm.problem == null) CircularProgressIndicator()
            return@Column
        }
        val selected = (opts.free + opts.override).firstOrNull { it.staffId == selectedId }

        Text(stringResource(R.string.cover_options_free))
        opts.free.forEach { c ->
            MbListRow(
                primary = c.name,
                secondary = if (!c.hasAccount) stringResource(R.string.cover_options_no_account) else null,
                selected = selected?.staffId == c.staffId,
                onClick = { selectedId = c.staffId },
            )
        }
        if (opts.override.isNotEmpty()) {
            Text(stringResource(R.string.cover_options_override))
            opts.override.forEach { c ->
                MbListRow(
                    primary = c.name,
                    secondary = c.overrideFlags.joinToString(" · "),
                    selected = selected?.staffId == c.staffId,
                    onClick = { selectedId = c.staffId },
                )
            }
        }
        if (selected?.let(vm::needsOverrideReason) == true) {
            OutlinedTextField(value = overrideReason, onValueChange = { overrideReason = it }, label = { Text(stringResource(R.string.cover_options_override_reason)) }, modifier = Modifier.fillMaxWidth())
        }
        if (selected?.hasAccount == false) {
            OutlinedTextField(value = inviteEmail, onValueChange = { inviteEmail = it }, label = { Text(stringResource(R.string.cover_options_invite_email)) }, modifier = Modifier.fillMaxWidth())
        }
        Row {
            Checkbox(checked = allowAnnouncements, onCheckedChange = { allowAnnouncements = it })
            Text(stringResource(R.string.cover_options_allow_announcements))
        }
        if (item.decision != null) {
            OutlinedTextField(value = changeReason, onValueChange = { changeReason = it }, label = { Text(stringResource(R.string.cover_options_change_reason)) }, modifier = Modifier.fillMaxWidth())
        }
        OutlinedTextField(value = note, onValueChange = { note = it }, label = { Text(stringResource(R.string.field_reason_required)) }, modifier = Modifier.fillMaxWidth())

        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(enabled = selected != null && !vm.loading, onClick = {
                scope.launch {
                    val ok = vm.decide(
                        item.session.id,
                        CoverDecisionRequestDto(
                            absenceId = item.absenceId,
                            expectedDecisionId = item.decision?.id,
                            kind = "assigned",
                            substituteStaffId = selected?.staffId,
                            overrideReason = overrideReason.takeIf { it.isNotBlank() },
                            changeReason = changeReason.takeIf { it.isNotBlank() },
                            inviteEmail = inviteEmail.takeIf { it.isNotBlank() },
                            allowAnnouncements = allowAnnouncements,
                        ),
                        selected,
                    )
                    if (ok) onDecided()
                }
            }) { Text(stringResource(R.string.cover_action_assign)) }
            Button(enabled = !vm.loading, onClick = {
                scope.launch {
                    val ok = vm.decide(
                        item.session.id,
                        CoverDecisionRequestDto(
                            absenceId = item.absenceId,
                            expectedDecisionId = item.decision?.id,
                            kind = "uncovered",
                            note = note,
                            changeReason = changeReason.takeIf { it.isNotBlank() },
                        ),
                    )
                    if (ok) onDecided()
                }
            }) { Text(stringResource(R.string.cover_action_uncovered)) }
            presence?.let { CoverPresenceBlock(it) }
            Button(enabled = !vm.loading && note.trim().length >= 3, onClick = { confirmCancel = true }) {
                Text(stringResource(R.string.cover_action_cancel))
            }
        }
    }
    if (confirmCancel && !vm.conflictDetected && originalDecisionId == item.decision?.id) {
        MbDialog(
            title = stringResource(R.string.cover_action_cancel),
            body = "${item.session.group.label} · \u2066${item.session.sessionDate} ${item.session.startTime}–${item.session.endTime}\u2069",
            confirmLabel = stringResource(R.string.cover_action_cancel),
            cancelLabel = stringResource(R.string.action_back),
            destructive = true,
            onDismiss = { confirmCancel = false },
            onConfirm = {
                confirmCancel = false
                scope.launch {
                    val ok = vm.decide(
                        item.session.id,
                        CoverDecisionRequestDto(
                            absenceId = item.absenceId,
                            expectedDecisionId = originalDecisionId,
                            kind = "cancelled",
                            note = note.trim(),
                            changeReason = changeReason.trim().takeIf { it.isNotBlank() },
                            presence = presence?.member(),
                        ),
                    )
                    if (ok) onDecided()
                }
            },
        )
    }
}

/** Cover decision history screen (feature 004 US2 T079). */
@Composable
fun CoverHistoryScreen(
    vm: CoverOptionsViewModel,
    sessionId: String,
    modifier: Modifier = Modifier,
) {
    LoadEffect("cover-history", vm, sessionId) { if (!vm.loadHistory(sessionId)) markFailed() }
    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(stringResource(R.string.cover_history_title))
        vm.problem?.let { Text(it.title.ifBlank { stringResource(R.string.android_school_work_unavailable) }) }
        if (vm.loading) CircularProgressIndicator()
        if (vm.history.isEmpty() && !vm.loading && vm.problem == null) {
            MbEmptyState(text = stringResource(R.string.cover_history_empty))
        } else {
            vm.history.forEach { d ->
                MbListRow(
                    primary = listOfNotNull(stringResource(coverStateLabel(d.kind)), d.substitute?.name).joinToString(" · "),
                    secondary = listOfNotNull(d.decidedBy, d.changeReason, d.note).joinToString(" · "),
                )
            }

        }
    }
}

internal fun coverStateLabel(state: String): Int = when (state) {
    "pending_confirmation" -> R.string.desk_state_pending_confirmation
    "pending" -> R.string.desk_state_pending
    "assigned" -> R.string.desk_state_assigned
    "cancelled" -> R.string.desk_state_cancelled
    "uncovered" -> R.string.desk_state_uncovered
    else -> R.string.status_none
}
