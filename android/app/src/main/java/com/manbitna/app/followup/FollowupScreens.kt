package com.manbitna.app.followup

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import java.time.LocalDate
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.api.OutstandingItemDto
import com.manbitna.app.api.AttendanceSessionRef
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.Alignment
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.OutlinedButton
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
import com.manbitna.api.students.Relationship
import com.manbitna.api.students.StudentDetail
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import kotlinx.coroutines.launch

/** US4 T121 + US6 T143: pupil attendance with corrections and separate contact attempts. */
@Composable
fun PupilAttendanceScreen(
    vm: PupilAttendanceViewModel,
    studentId: String,
    modifier: Modifier = Modifier,
    showContactAttempts: Boolean = true,
) {
    LoadEffect("pupil-attendance", vm, studentId) { if (!vm.load(studentId)) markFailed() }
    FollowupColumn(modifier) {
        val data = vm.attendance
        if (data == null) {
            Text(stringResource(R.string.pupil_attendance_title))
            if (vm.problem == null) CircularProgressIndicator() else FollowupProblem(vm.problem)
            return@FollowupColumn
        }
        Text("${stringResource(R.string.pupil_attendance_title)} · ${data.student.name}")
        data.entries.forEach { e ->
            MbListRow(
                primary = "${e.group.label} · \u2066${e.registerDate}\u2069",
                secondary = e.corrections.joinToString(" | ") { "${it.correctedBy}: ${it.reason}" }.takeIf { it.isNotEmpty() },
                trailing = { MbStatusChip(kind = MbStatusKind.Neutral, label = stringResource(markResource(e.mark))) },
            )
        }
        if (!showContactAttempts) return@FollowupColumn
        Text(stringResource(R.string.contact_attempts_title))
        if (vm.contactAttempts.isEmpty()) {
            Text(stringResource(R.string.contact_attempts_empty))
        } else {
            vm.contactAttempts.forEach { a ->
                MbListRow(
                    primary = stringResource(outcomeResources[a.outcome] ?: R.string.contact_called),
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
    onOpenRegister: ((String) -> Unit)? = null,
) {
    val scope = rememberCoroutineScope()
    var loaded by rememberKept("release-loaded", vm) { mutableStateOf(false) }
    LoadEffect("release-queue", vm) { if (!vm.load()) markFailed(); loaded = true }

    FollowupColumn(modifier) {
        Text(stringResource(R.string.release_queue_title))
        if (!loaded) CircularProgressIndicator()
        FollowupProblem(vm.problem)
        if (loaded && vm.items.isEmpty() && vm.problem == null) {
            MbEmptyState(text = stringResource(R.string.release_queue_empty))
        } else {
            vm.items.forEach { item ->
                MbListRow(
                    primary = item.session.group.label,
                    secondary = "\u2066${item.session.sessionDate}\u2069 · ${item.absent}/${item.late}/${item.present}",
                    onClick = onOpenRegister?.let { open -> { open(item.session.id) } },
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
    var loaded by rememberKept("absent-loaded", vm) { mutableStateOf(false) }
    LoadEffect("absent-pupils", vm) { if (!vm.load()) markFailed(); loaded = true }
    FollowupColumn(modifier) {
        Text(stringResource(R.string.contact_absent_title))
        if (!loaded) CircularProgressIndicator()
        FollowupProblem(vm.problem)
        if (loaded && vm.items.isEmpty() && vm.problem == null) {
            MbEmptyState(text = stringResource(R.string.contact_absent_empty))
        } else {
            vm.items.forEach { item ->
                MbListRow(
                    primary = "${item.student.name} · ${item.group.label}",
                    secondary = stringResource(outcomeResources[item.lastOutcome] ?: if (item.attempts == 0) R.string.contact_not_called else R.string.contact_called),
                    trailing = { MbStatusChip(kind = MbStatusKind.Absent, label = stringResource(markResource(item.mark))) },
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
    student: StudentDetail,
) {
    val scope = rememberCoroutineScope()
    var loaded by rememberKept("call-loaded", vm, studentId) { mutableStateOf<Boolean?>(null) }
    var busy by remember { mutableStateOf(false) }
    var pendingAttemptId by rememberSaveable { mutableStateOf<String?>(null) }
    var outcome by rememberSaveable { mutableStateOf<String?>(null) }
    LoadEffect("call", vm, studentId, failed = { loaded == false }) { loaded = vm.load(studentId) }

    FollowupColumn(modifier) {
        Text(stringResource(R.string.contact_call_sheet_title))
        Text(student.displayName)
        FollowupProblem(vm.problem)
        if (loaded == null) CircularProgressIndicator()
        val opts = vm.options?.takeIf { loaded == true } ?: return@FollowupColumn
        if (opts.guardians.isEmpty()) MbEmptyState(text = stringResource(R.string.guardians_empty))
        val pending = pendingAttemptId?.let { id ->
            (opts.attempts + listOfNotNull(vm.lastAttempt)).firstOrNull { it.id == id }
                ?.takeIf { it.studentId == studentId && it.attendanceMarkId == attendanceMarkId && it.outcome == null }
        }
        opts.guardians.forEach { g ->
            val contact = student.guardians.firstOrNull { it.guardianId == g.guardianId }?.contact
            val number = contact?.phoneDisplay ?: contact?.phoneE164
            val relationship = Relationship.fromWire(g.relationship)
            MbListRow(
                primary = g.guardianName,
                secondary = listOfNotNull(
                    relationship?.let { stringResource(StudentLabels.relationship(it, student.sex)) },
                    number?.let { "\u2066$it\u2069" },
                    when {
                        number == null -> stringResource(R.string.call_no_number)
                        !g.numberVerified -> stringResource(R.string.contact_unverified)
                        else -> null
                    },
                ).joinToString(" · ").ifEmpty { null },
                trailing = {
                    if (number != null) {
                        Button(enabled = !busy && pending == null, onClick = {
                            busy = true
                            scope.launch {
                                try {
                                    if (vm.callGuardian(studentId, g.guardianId, attendanceMarkId, onOpenDialer)) {
                                        pendingAttemptId = vm.lastAttempt?.id
                                        outcome = null
                                    }
                                } finally {
                                    busy = false
                                }
                            }
                        }) { Text(stringResource(R.string.contact_call_action)) }
                    }
                },
            )
        }
        if (pending != null) {
            opts.guardians.firstOrNull { it.guardianId == pending.guardianId }?.let { Text(it.guardianName) }
            MbSelect(
                options = outcomeResources.map { (code, label) -> MbOption(code, stringResource(label)) },
                selectedId = outcome.orEmpty(),
                onSelect = { outcome = it },
                label = stringResource(R.string.contact_outcome_save),
            )
            Button(enabled = !busy && outcome != null, onClick = {
                val selected = outcome ?: return@Button
                busy = true
                scope.launch {
                    try {
                        if (vm.recordOutcome(pending.id, selected)) {
                            pendingAttemptId = null
                            outcome = null
                        }
                    } finally {
                        busy = false
                    }
                }
            }) { Text(stringResource(R.string.contact_outcome_save)) }
        }
    }
}

@Composable
private fun FollowupColumn(modifier: Modifier, content: @Composable () -> Unit) {
    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) { content() }
}

@Composable
private fun FollowupProblem(problem: ApiProblem?) {
    if (problem != null) Text(problem.title.ifBlank { stringResource(R.string.server_error_title) })
}

private val outcomeResources = mapOf(
    "reached" to R.string.contact_outcome_reached,
    "no_answer" to R.string.contact_outcome_no_answer,
    "wrong_number" to R.string.contact_outcome_wrong_number,
    "left_message" to R.string.contact_outcome_left_message,
)

private fun markResource(mark: String): Int = when (mark) {
    "present" -> R.string.mark_present
    "absent" -> R.string.mark_absent
    "late" -> R.string.mark_late
    "excused" -> R.string.mark_excused
    else -> R.string.mark_unmarked
}
