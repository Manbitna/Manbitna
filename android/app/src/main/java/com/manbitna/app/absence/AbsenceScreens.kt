package com.manbitna.app.absence

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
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
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import kotlinx.coroutines.launch

/** Teacher & on-behalf absence reporting screen (feature 004 US1 T059, T060). */
@Composable
fun ReportAbsenceScreen(
    vm: ReportAbsenceViewModel,
    staffId: String? = null,
    onReported: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var startsAt by remember { mutableStateOf("") }
    var endsAt by remember { mutableStateOf("") }
    var reason by remember { mutableStateOf("") }
    var lateReason by remember { mutableStateOf("") }
    val showLate = vm.needsLateReason(!staffId.isNullOrBlank(), startsAt)

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(stringResource(if (staffId == null) R.string.absence_new_title else R.string.absence_on_behalf_title))
        vm.problem?.let { p -> Text(p.title.ifBlank { p.code }) }
        OutlinedTextField(value = startsAt, onValueChange = { startsAt = it }, label = { Text(stringResource(R.string.absence_field_starts)) }, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = endsAt, onValueChange = { endsAt = it }, label = { Text(stringResource(R.string.absence_field_ends)) }, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = reason, onValueChange = { reason = it }, label = { Text(stringResource(R.string.absence_field_reason)) }, supportingText = { Text(stringResource(R.string.absence_reason_hint)) }, modifier = Modifier.fillMaxWidth())
        if (showLate) {
            OutlinedTextField(value = lateReason, onValueChange = { lateReason = it }, label = { Text(stringResource(R.string.absence_field_late_reason)) }, modifier = Modifier.fillMaxWidth())
        }
        Button(
            enabled = !vm.submitting,
            onClick = {
                scope.launch {
                    if (vm.submit(staffId, startsAt, endsAt, reason, lateReason)) {
                        vm.created?.id?.let(onReported)
                    }
                }
            },
        ) { Text(stringResource(R.string.absence_action_report)) }
    }
}

/** Teacher "My absences" list (feature 004 US1 T059). */
@Composable
fun MyAbsencesScreen(
    vm: AbsencesViewModel,
    onOpenAbsence: (String) -> Unit,
    onNewAbsence: () -> Unit,
    modifier: Modifier = Modifier,
) {
    LaunchedEffect(Unit) { vm.loadList() }
    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.absence_my_title))
        Button(onClick = onNewAbsence) { Text(stringResource(R.string.absence_new_title)) }
        if (vm.items.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.absence_empty))
        } else {
            vm.items.forEach { a ->
                MbListRow(
                    primary = "\u2066${a.startsAt}\u2069 — \u2066${a.endsAt}\u2069",
                    secondary = a.reason ?: "",
                    trailing = { MbStatusChip(kind = statusKind(a.status), label = a.status) },
                    onClick = { onOpenAbsence(a.id) },
                )
            }
        }
    }
}

/** Office & cover coordinator absences list (feature 004 US1 T060). */
@Composable
fun AbsencesScreen(
    vm: AbsencesViewModel,
    onOpenAbsence: (String) -> Unit,
    onEnterOnBehalf: () -> Unit,
    modifier: Modifier = Modifier,
) {
    LaunchedEffect(Unit) { vm.loadList() }
    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.absence_office_title))
        Button(onClick = onEnterOnBehalf) { Text(stringResource(R.string.absence_on_behalf_title)) }
        if (vm.items.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.absence_empty))
        } else {
            vm.items.forEach { a ->
                MbListRow(
                    primary = a.staff.name,
                    secondary = "\u2066${a.startsAt}\u2069 — \u2066${a.endsAt}\u2069",
                    trailing = { MbStatusChip(kind = statusKind(a.status), label = a.status) },
                    onClick = { onOpenAbsence(a.id) },
                )
            }
        }
    }
}

/** Office/coordinator absence detail with confirm, amend, withdraw and affected sessions (T060). */
@Composable
fun AbsenceDetailScreen(
    vm: AbsencesViewModel,
    absenceId: String,
    canConfirm: Boolean,
    onOpenCoverDesk: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var withdrawReason by remember { mutableStateOf("") }
    LaunchedEffect(absenceId) { vm.loadDetail(absenceId) }
    val absence = vm.detail ?: return

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(absence.staff.name)
        Text("\u2066${absence.startsAt}\u2069 — \u2066${absence.endsAt}\u2069")
        MbStatusChip(kind = statusKind(absence.status), label = absence.status)
        if (canConfirm && absence.status == "reported") {
            Button(onClick = { scope.launch { vm.confirm(absence.id) } }) {
                Text(stringResource(R.string.absence_action_confirm))
            }
        }
        Text(stringResource(R.string.absence_affected_title))
        absence.affectedSessions.forEach { s ->
            MbListRow(
                primary = s.session.group.label,
                secondary = "\u2066${s.session.sessionDate} ${s.session.startTime}-${s.session.endTime}\u2069",
                trailing = { MbStatusChip(kind = if (s.state == "assigned") MbStatusKind.Present else MbStatusKind.Late, label = s.state) },
                onClick = { onOpenCoverDesk(s.session.sessionDate) },
            )
        }
        if (absence.status != "withdrawn") {
            OutlinedTextField(value = withdrawReason, onValueChange = { withdrawReason = it }, label = { Text(stringResource(R.string.absence_field_withdraw_reason)) }, modifier = Modifier.fillMaxWidth())
            Button(enabled = withdrawReason.trim().length >= 3, onClick = { scope.launch { vm.withdraw(absence.id, withdrawReason) } }) {
                Text(stringResource(R.string.absence_action_withdraw))
            }
        }
    }
}

private fun statusKind(status: String): MbStatusKind = when (status) {
    "confirmed" -> MbStatusKind.Present
    "reported" -> MbStatusKind.Late
    else -> MbStatusKind.Neutral
}
