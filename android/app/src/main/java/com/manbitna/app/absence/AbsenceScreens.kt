package com.manbitna.app.absence

import com.manbitna.app.home.LoadEffect
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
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
import com.manbitna.app.api.AbsenceDto
import com.manbitna.app.api.DeskItemDto
import com.manbitna.app.cover.coverStateLabel
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.formatMoment
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import kotlinx.coroutines.launch

// `ReportAbsenceScreen` (teacher and on-behalf entry) lives in ReportAbsenceScreen.kt (015 FR-041).

/** Teacher "My absences" list (feature 004 US1 T059). */
@Composable
fun MyAbsencesScreen(
    vm: AbsencesViewModel,
    onOpenAbsence: (String) -> Unit,
    onNewAbsence: () -> Unit,
    modifier: Modifier = Modifier,
    staffId: String? = null,
    zone: String = "UTC",
    monthNames: String? = null,
) {
    LoadEffect("my-absences", vm, staffId) { if (!vm.loadList(staffId = staffId)) markFailed() }
    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(stringResource(R.string.absence_my_title))
        Button(onClick = onNewAbsence) { Text(stringResource(R.string.android_report_my_absence)) }
        if (vm.loading) CircularProgressIndicator()
        vm.problem?.let { Text(it.title.ifBlank { stringResource(R.string.android_school_work_unavailable) }) }
        if (vm.items.isEmpty() && !vm.loading && vm.problem == null) {
            MbEmptyState(text = stringResource(R.string.absence_empty))
        } else {
            vm.items.forEach { a ->
                MbListRow(
                    primary = absenceRangeLabel(a, zone, monthNames),
                    secondary = a.reason ?: "",
                    trailing = { MbStatusChip(kind = statusKind(a.status), label = stringResource(statusLabel(a.status))) },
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
    onEnterOnBehalf: (() -> Unit)?,
    modifier: Modifier = Modifier,
    zone: String = "UTC",
    monthNames: String? = null,
) {
    LoadEffect("absences", vm) { if (!vm.loadList()) markFailed() }
    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(stringResource(R.string.absence_office_title))
        onEnterOnBehalf?.let { Button(onClick = it) { Text(stringResource(R.string.absence_on_behalf_title)) } }
        if (vm.loading) CircularProgressIndicator()
        vm.problem?.let { Text(it.title.ifBlank { stringResource(R.string.android_school_work_unavailable) }) }
        if (vm.items.isEmpty() && !vm.loading && vm.problem == null) {
            MbEmptyState(text = stringResource(R.string.absence_empty))
        } else {
            vm.items.forEach { a ->
                MbListRow(
                    primary = a.staff.name,
                    secondary = absenceRangeLabel(a, zone, monthNames),
                    trailing = { MbStatusChip(kind = statusKind(a.status), label = stringResource(statusLabel(a.status))) },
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
    onOpenCoverDesk: ((String) -> Unit)?,
    modifier: Modifier = Modifier,
    onReviewCover: ((DeskItemDto) -> Unit)? = null,
    zone: String = "UTC",
    monthNames: String? = null,
) {
    val scope = rememberCoroutineScope()
    var withdrawReason by rememberScreenDraft("absence-withdraw-reason") { mutableStateOf("") }
    LoadEffect("absence", vm, absenceId) { if (!vm.loadDetail(absenceId)) markFailed() }

    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        vm.problem?.let { Text(it.title.ifBlank { stringResource(R.string.android_school_work_unavailable) }) }
        val absence = vm.detail
        if (absence == null) {
            if (vm.problem == null) CircularProgressIndicator()
            return@Column
        }
        Text(absence.staff.name)
        Text(absenceRangeLabel(absence, zone, monthNames))
        MbStatusChip(kind = statusKind(absence.status), label = stringResource(statusLabel(absence.status)))
        if (canConfirm && absence.status == "reported") {
            Button(enabled = !vm.loading, onClick = { scope.launch { vm.confirm(absence.id) } }) {
                Text(stringResource(R.string.absence_action_confirm))
            }
        }
        Text(stringResource(R.string.absence_affected_title))
        absence.affectedSessions.forEach { s ->
            MbListRow(
                primary = s.session.group.label,
                secondary = "\u2066${s.session.sessionDate} ${s.session.startTime}-${s.session.endTime}\u2069",
                trailing = {
                    MbStatusChip(
                        kind = if (s.state == "assigned") MbStatusKind.Present else MbStatusKind.Late,
                        label = stringResource(coverStateLabel(s.state)),
                    )
                },
                onClick = if (onReviewCover != null) {
                    { onReviewCover(s) }
                } else onOpenCoverDesk?.let { open -> { open(s.session.sessionDate) } },
            )
        }
        if (absence.status != "withdrawn" && (canConfirm || absence.status == "reported")) {
            OutlinedTextField(value = withdrawReason, onValueChange = { withdrawReason = it }, label = { Text(stringResource(R.string.absence_field_withdraw_reason)) }, modifier = Modifier.fillMaxWidth())
            Button(enabled = !vm.loading && withdrawReason.trim().length >= 3, onClick = { scope.launch { vm.withdraw(absence.id, withdrawReason) } }) {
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

private fun statusLabel(status: String): Int = when (status) {
    "confirmed" -> R.string.absence_status_confirmed
    "reported" -> R.string.absence_status_reported
    "withdrawn" -> R.string.absence_status_withdrawn
    else -> R.string.status_none
}

@Composable
private fun absenceRangeLabel(absence: AbsenceDto, zone: String, monthNames: String?): String {
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    val start = formatMoment(absence.startsAt, zone, language, monthNames, digits)
    val end = formatMoment(absence.endsAt, zone, language, monthNames, digits)
    return "$start · $end"
}
