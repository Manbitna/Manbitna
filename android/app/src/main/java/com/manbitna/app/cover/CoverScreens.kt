package com.manbitna.app.cover

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.CandidateDto
import com.manbitna.app.api.CoverDecisionRequestDto
import com.manbitna.app.api.DeskItemDto
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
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
    LaunchedEffect(date) { vm.load(date) }
    val groups = vm.grouped()

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(stringResource(R.string.cover_desk_title))
        if (groups.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.cover_desk_empty))
        } else {
            groups.forEach { (state, list) ->
                MbSectionHeader(text = state, count = list.size.toString())
                list.forEach { item ->
                    MbListRow(
                        primary = "${item.session.group.label} · ${item.absentTeacher.name}",
                        secondary = "\u2066${item.session.startTime}-${item.session.endTime}\u2069",
                        trailing = { MbStatusChip(kind = if (state == "assigned") MbStatusKind.Present else MbStatusKind.Late, label = state) },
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
) {
    val scope = rememberCoroutineScope()
    LaunchedEffect(item.session.id) { vm.loadOptions(item.session.id) }
    val opts = vm.options ?: return
    var selected by remember { mutableStateOf<CandidateDto?>(null) }
    var overrideReason by remember { mutableStateOf("") }
    var changeReason by remember { mutableStateOf("") }
    var note by remember { mutableStateOf("") }
    var inviteEmail by remember { mutableStateOf("") }
    var allowAnnouncements by remember { mutableStateOf(false) }

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(stringResource(R.string.cover_options_title))
        vm.problem?.let { p -> Text(p.title.ifBlank { p.code }) }

        Text(stringResource(R.string.cover_options_free))
        opts.free.forEach { c ->
            MbListRow(
                primary = c.name,
                secondary = if (!c.hasAccount) stringResource(R.string.cover_options_no_account) else null,
                selected = selected?.staffId == c.staffId,
                onClick = { selected = c },
            )
        }
        if (opts.override.isNotEmpty()) {
            Text(stringResource(R.string.cover_options_override))
            opts.override.forEach { c ->
                MbListRow(
                    primary = c.name,
                    secondary = c.overrideFlags.joinToString(" · "),
                    selected = selected?.staffId == c.staffId,
                    onClick = { selected = c },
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
        OutlinedTextField(value = note, onValueChange = { note = it }, label = { Text(stringResource(R.string.cover_options_uncovered_note)) }, modifier = Modifier.fillMaxWidth())

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(enabled = selected != null, onClick = {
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
            Button(onClick = {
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
            Button(onClick = {
                scope.launch {
                    val ok = vm.decide(
                        item.session.id,
                        CoverDecisionRequestDto(
                            absenceId = item.absenceId,
                            expectedDecisionId = item.decision?.id,
                            kind = "cancelled",
                            note = note.takeIf { it.isNotBlank() },
                            changeReason = changeReason.takeIf { it.isNotBlank() },
                        ),
                    )
                    if (ok) onDecided()
                }
            }) { Text(stringResource(R.string.cover_action_cancel)) }
        }
    }
}

/** Cover decision history screen (feature 004 US2 T079). */
@Composable
fun CoverHistoryScreen(
    vm: CoverOptionsViewModel,
    sessionId: String,
    modifier: Modifier = Modifier,
) {
    LaunchedEffect(sessionId) { vm.loadHistory(sessionId) }
    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.cover_history_title))
        if (vm.history.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.cover_history_empty))
        } else {
            vm.history.forEach { d ->
                MbListRow(
                    primary = listOfNotNull(d.kind, d.substitute?.name).joinToString(" — "),
                    secondary = listOfNotNull(d.decidedBy, d.changeReason, d.note).joinToString(" · "),
                )
            }
        }
    }
}
