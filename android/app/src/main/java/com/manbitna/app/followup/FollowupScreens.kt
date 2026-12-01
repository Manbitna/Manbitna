package com.manbitna.app.followup

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import kotlinx.coroutines.launch

/** US4 T121: office outstanding registers screen. */
@Composable
fun OutstandingRegistersScreen(
    vm: OutstandingRegistersViewModel,
    onOpenRegister: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    LaunchedEffect(Unit) { vm.load() }

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.outstanding_title))
        if (vm.items.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.outstanding_empty))
        } else {
            vm.items.forEach { item ->
                MbListRow(
                    primary = "${item.session.group.label} · ${item.teacher.name}",
                    secondary = "\u2066${item.session.sessionDate} ${item.session.startTime}-${item.session.endTime}\u2069",
                    trailing = {
                        OutlinedButton(onClick = { scope.launch { vm.remind(item.session.id) } }) {
                            Text(stringResource(R.string.outstanding_remind))
                        }
                    },
                    onClick = { onOpenRegister(item.session.id) },
                )
            }
        }
    }
}

/** US4 T121 + US6 T143: pupil attendance with corrections and separate contact attempts. */
@Composable
fun PupilAttendanceScreen(
    vm: PupilAttendanceViewModel,
    studentId: String,
    modifier: Modifier = Modifier,
) {
    LaunchedEffect(studentId) { vm.load(studentId) }
    val data = vm.attendance ?: return

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("${stringResource(R.string.pupil_attendance_title)} — ${data.student.name}")
        data.entries.forEach { e ->
            MbListRow(
                primary = "${e.group.label} · \u2066${e.registerDate}\u2069",
                secondary = e.corrections.joinToString(" | ") { "${it.correctedBy}: ${it.reason}" }.takeIf { it.isNotEmpty() },
                trailing = { MbStatusChip(kind = MbStatusKind.Neutral, label = e.mark) },
            )
        }
        Text(stringResource(R.string.contact_attempts_title))
        if (vm.contactAttempts.isEmpty()) {
            Text(stringResource(R.string.contact_attempts_empty))
        } else {
            vm.contactAttempts.forEach { a ->
                MbListRow(
                    primary = a.outcome ?: stringResource(R.string.contact_called),
                    secondary = "${a.startedBy} · \u2066${a.startedAt}\u2069",
                )
            }
        }
    }
}

/** US5 T132: office release queue screen. */
@Composable
fun ReleaseQueueScreen(
    vm: ReleaseQueueViewModel,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    LaunchedEffect(Unit) { vm.load() }

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.release_queue_title))
        if (vm.items.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.release_queue_empty))
        } else {
            vm.items.forEach { item ->
                MbListRow(
                    primary = item.session.group.label,
                    secondary = "\u2066${item.session.sessionDate}\u2069 · ${item.absent}/${item.late}/${item.present}",
                    trailing = {
                        Button(onClick = { scope.launch { vm.release(item.session.id) } }) {
                            Text(stringResource(R.string.release_action))
                        }
                    },
                )
            }
        }
    }
}

/** US6 T143: office absent pupils list (tap row -> CallSheet). */
@Composable
fun AbsentPupilsScreen(
    vm: AbsentPupilsViewModel,
    onOpenCallSheet: (String, String) -> Unit,
    modifier: Modifier = Modifier,
) {
    LaunchedEffect(Unit) { vm.load() }
    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.contact_absent_title))
        if (vm.items.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.contact_absent_empty))
        } else {
            vm.items.forEach { item ->
                MbListRow(
                    primary = "${item.student.name} · ${item.group.label}",
                    secondary = item.lastOutcome ?: stringResource(R.string.contact_not_called),
                    trailing = { MbStatusChip(kind = MbStatusKind.Absent, label = item.mark) },
                    onClick = { onOpenCallSheet(item.student.id, item.markId) },
                )
            }
        }
    }
}

/** US6 T143: CallSheet showing guardian name & relationship above call button; logs before dialling. */
@Composable
fun CallSheet(
    vm: CallSheetViewModel,
    studentId: String,
    attendanceMarkId: String? = null,
    onOpenDialer: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    LaunchedEffect(studentId) { vm.load(studentId) }
    val opts = vm.options ?: return

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(stringResource(R.string.contact_call_sheet_title))
        vm.problem?.let { p -> Text(p.title.ifBlank { p.code }) }
        opts.guardians.forEach { g ->
            MbListRow(
                primary = g.guardianName,
                secondary = listOfNotNull(
                    g.relationship,
                    if (!g.numberVerified) stringResource(R.string.contact_unverified) else null,
                ).joinToString(" · "),
                trailing = {
                    Button(onClick = {
                        scope.launch { vm.callGuardian(studentId, g.guardianId, attendanceMarkId, onOpenDialer) }
                    }) { Text(stringResource(R.string.contact_call_action)) }
                },
            )
        }
    }
}
