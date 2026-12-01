package com.manbitna.app.attendance

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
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
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import kotlinx.coroutines.launch

/** Teacher "My registers" screen (feature 004 US3 T109, US7 T150). */
@Composable
fun MyRegistersScreen(
    vm: RegisterViewModel,
    from: String,
    to: String,
    onOpenRegister: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    LaunchedEffect(from, to) { vm.loadMine(from, to) }
    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.register_my_title))
        if (vm.myRegisters.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.register_empty))
        } else {
            vm.myRegisters.forEach { item ->
                val scopeWord = stringResource(if (item.scope == "day") R.string.register_scope_day else R.string.register_scope_session)
                MbListRow(
                    primary = "${item.session.group.label} · $scopeWord",
                    secondary = "\u2066${item.session.sessionDate} ${item.session.startTime}-${item.session.endTime}\u2069",
                    trailing = {
                        MbStatusChip(
                            kind = if (item.cover) MbStatusKind.Excused else if (item.status == "submitted") MbStatusKind.Present else MbStatusKind.Late,
                            label = if (item.cover) stringResource(R.string.cover_badge) else item.status,
                        )
                    },
                    onClick = { onOpenRegister(item.session.id) },
                )
            }
        }
    }
}

/** Attendance register screen with mark-remaining, undo, sync indicator and offline queue (T109, T150). */
@Composable
fun RegisterScreen(
    vm: RegisterViewModel,
    sessionId: String,
    onCorrectPupil: (String, String?) -> Unit = { _, _ -> },
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    LaunchedEffect(sessionId) { vm.open(sessionId) }
    val reg = vm.register ?: return
    val scopeTitle = stringResource(if (reg.scope == "day") R.string.register_scope_day else R.string.register_scope_session)

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("$scopeTitle — ${reg.session.group.label}")
        Text(syncIndicatorLabel(vm.syncState))
        vm.problem?.let { p -> Text(p.title.ifBlank { p.code }) }

        if (reg.can.write) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(onClick = { scope.launch { vm.markRemainingPresent() } }) {
                    Text(stringResource(R.string.register_mark_remaining))
                }
                if (vm.undoIds.isNotEmpty()) {
                    OutlinedButton(onClick = { scope.launch { vm.undoMarkRemaining() } }) {
                        Text(stringResource(R.string.register_undo))
                    }
                }
            }
        }

        reg.roster.forEach { pupil ->
            val current = vm.marks[pupil.studentId]
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(pupil.name)
                if (reg.can.write) {
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        listOf(
                            "present" to reg.labels.present,
                            "absent" to reg.labels.absent,
                            "late" to reg.labels.late,
                            "excused" to reg.labels.excused,
                        ).forEach { (code, label) ->
                            if (current == code) {
                                Button(onClick = { scope.launch { vm.setMark(pupil.studentId, code) } }) { Text(label) }
                            } else {
                                OutlinedButton(onClick = { scope.launch { vm.setMark(pupil.studentId, code) } }) { Text(label) }
                            }
                        }
                    }
                } else {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        MbStatusChip(kind = MbStatusKind.Neutral, label = current ?: "")
                        if (reg.can.correct) {
                            OutlinedButton(onClick = { onCorrectPupil(pupil.studentId, current) }) {
                                Text(stringResource(R.string.register_correct_action))
                            }
                        }
                    }
                }
            }
        }

        if (reg.can.submit) {
            Button(onClick = { scope.launch { vm.submit() } }) {
                Text(stringResource(R.string.register_submit))
            }
        }
    }
}

/** Correction sheet reused by teachers (inside window) and office (any time) (T109, T121). */
@Composable
fun CorrectionSheet(
    vm: RegisterViewModel,
    sessionId: String,
    studentId: String,
    fromMark: String?,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var toMark by remember { mutableStateOf("present") }
    var reason by remember { mutableStateOf("") }

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(stringResource(R.string.register_correct_action))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf("present", "absent", "late", "excused").forEach { m ->
                OutlinedButton(onClick = { toMark = m }) { Text(m) }
            }
        }
        OutlinedTextField(
            value = reason,
            onValueChange = { reason = it },
            label = { Text(stringResource(R.string.register_correct_reason)) },
            modifier = Modifier.fillMaxWidth(),
        )
        Button(
            enabled = reason.trim().length >= 3,
            onClick = {
                scope.launch {
                    if (vm.correct(sessionId, studentId, fromMark, toMark, reason)) onDone()
                }
            },
        ) { Text(stringResource(R.string.register_correct_save)) }
    }
}

@Composable
private fun syncIndicatorLabel(state: SyncIndicatorState): String = when (state) {
    SyncIndicatorState.SAVED_LOCAL -> stringResource(R.string.sync_saved_local)
    SyncIndicatorState.SUBMITTED_LOCAL -> stringResource(R.string.sync_submitted_local)
    SyncIndicatorState.SENDING -> stringResource(R.string.sync_sending)
    SyncIndicatorState.SENT -> stringResource(R.string.register_submitted_toast)
    SyncIndicatorState.FAILED, SyncIndicatorState.NEEDS_SIGN_IN, SyncIndicatorState.NEEDS_DISCARD_CONFIRM -> stringResource(R.string.sync_failed)
}
