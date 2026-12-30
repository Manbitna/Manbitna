package com.manbitna.app.followup

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import java.time.LocalDate
import com.manbitna.app.ui.schoolDates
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
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.api.OutstandingItemDto
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.ContactAttemptDto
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
import androidx.compose.material3.CircularProgressIndicator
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
    /** 059: the absences the family announced; null for a teacher, who is not told why (FR-013). */
    onReports: (() -> Unit)? = null,
) {
    LoadEffect("pupil-attendance", vm, studentId) { if (!vm.load(studentId)) markFailed() }
    FollowupColumn(modifier) {
        val data = vm.attendance
        if (data == null) {
            if (vm.problem == null) CircularProgressIndicator() else FollowupProblem(vm.problem)
            return@FollowupColumn
        }
        Text(data.student.name)
        onReports?.let {
            MbButton(stringResource(R.string.absence_notice_title), it, Modifier.fillMaxWidth(), MbButtonVariant.Secondary, icon = R.drawable.ic_calendar)
        }
        val dates = schoolDates()
        data.entries.forEach { e ->
            MbListRow(
                primary = "${e.group.label} · ${dates.day(e.registerDate)}",
                secondary = e.corrections.joinToString(" | ") { "${it.correctedBy}: ${it.reason}" }.takeIf { it.isNotEmpty() },
                trailing = { MbStatusChip(kind = MbStatusKind.Neutral, label = stringResource(markResource(e.mark))) },
            )
        }
        if (!showContactAttempts) return@FollowupColumn
        Text(stringResource(R.string.contact_attempts_title))
        ContactAttempts(vm.contactAttempts)
    }
}

/** The calls made so far: the outcome, whom ([names] by guardian id), who called and when. */
@Composable
private fun ContactAttempts(attempts: List<ContactAttemptDto>, names: Map<String, String> = emptyMap()) {
    if (attempts.isEmpty()) {
        Text(stringResource(R.string.contact_attempts_empty))
        return
    }
    val dates = schoolDates()
    MbListCard {
        attempts.forEachIndexed { i, a ->
            MbListRow(
                primary = stringResource(outcomeResources[a.outcome] ?: R.string.contact_called),
                secondary = listOfNotNull(names[a.guardianId], a.startedBy, dates.moment(a.startedAt)).joinToString(" · "),
                showDivider = i < attempts.lastIndex,
            )
        }
    }
}

/** What [com.manbitna.app.home.SchoolPage.CallGuardian] is about, in its `relatedId`: an attendance entry, or a pickup request (038 FR-065). */
internal fun presenceCallTopic(requestId: String) = "presence:$requestId"

/** US6 T143: CallSheet showing guardian name & relationship above call button; logs before dialling. */
@Composable
fun CallSheet(
    vm: CallSheetViewModel,
    studentId: String,
    topic: String? = null,
    onOpenDialer: (String) -> Unit,
    modifier: Modifier = Modifier,
    student: StudentDetail,
) {
    val presenceRequestId = topic?.substringAfter("presence:", "")?.ifEmpty { null }
    val attendanceMarkId = topic.takeIf { presenceRequestId == null }
    val scope = rememberCoroutineScope()
    var loaded by rememberKept("call-loaded", vm, studentId) { mutableStateOf<Boolean?>(null) }
    var busy by remember { mutableStateOf(false) }
    var pendingAttemptId by rememberSaveable { mutableStateOf<String?>(null) }
    var outcome by rememberSaveable { mutableStateOf<String?>(null) }
    var saved by rememberSaveable { mutableStateOf(false) }
    LoadEffect("call", vm, studentId, failed = { loaded == false }) { loaded = vm.load(studentId) }

    FollowupColumn(modifier) {
        BasicText(student.displayName, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg))
        FollowupProblem(vm.problem)
        if (saved) MbBanner(MbBannerKind.Success, stringResource(R.string.contact_saved_toast))
        if (loaded == null) CircularProgressIndicator()
        val opts = vm.options?.takeIf { loaded == true } ?: return@FollowupColumn
        if (opts.guardians.isEmpty()) MbEmptyState(text = stringResource(R.string.guardians_empty))
        val pending = pendingAttemptId?.let { id ->
            (opts.attempts + listOfNotNull(vm.lastAttempt)).firstOrNull { it.id == id }
                ?.takeIf { it.studentId == studentId && it.attendanceMarkId == attendanceMarkId && it.outcome == null }
        }
        val write = com.manbitna.app.conversations.rememberWrite(opts.guardians.map { it.guardianId }, "guardian")
        // One block per guardian: who, then the call beside the message (015 FR-027).
        opts.guardians.forEach { g ->
            val contact = student.guardians.firstOrNull { it.guardianId == g.guardianId }?.contact
            val number = contact?.phoneDisplay ?: contact?.phoneE164
            val relationship = Relationship.fromWire(g.relationship)
            val message = write[g.guardianId]
            MbListCard {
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
                    showDivider = false,
                )
                if (message != null || number != null) {
                    MbButtonRow(Modifier.padding(start = 16.dp, end = 16.dp, bottom = 12.dp)) { button ->
                        message?.let { com.manbitna.app.conversations.WriteButton(it, button) }
                        if (number != null) {
                            MbButton(stringResource(R.string.contact_call_action), {
                                busy = true
                                saved = false
                                scope.launch {
                                    try {
                                        if (vm.callGuardian(studentId, g.guardianId, attendanceMarkId, presenceRequestId, onOpenDialer)) {
                                            pendingAttemptId = vm.lastAttempt?.id
                                            outcome = null
                                        }
                                    } finally {
                                        busy = false
                                    }
                                }
                            }, button, icon = R.drawable.ic_phone, enabled = !busy && pending == null)
                        }
                    }
                }
            }
        }
        if (pending != null) {
            opts.guardians.firstOrNull { it.guardianId == pending.guardianId }?.let {
                BasicText(it.guardianName, style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg))
            }
            MbSelect(
                options = outcomeResources.map { (code, label) -> MbOption(code, stringResource(label)) },
                selectedId = outcome.orEmpty(),
                onSelect = { outcome = it },
                label = stringResource(R.string.contact_outcome_label),
                placeholder = stringResource(R.string.contact_outcome_choose),
            )
            MbButton(stringResource(R.string.contact_outcome_save), {
                val selected = outcome ?: return@MbButton
                busy = true
                scope.launch {
                    try {
                        if (vm.recordOutcome(pending.id, selected)) {
                            pendingAttemptId = null
                            outcome = null
                            saved = true
                        }
                    } finally {
                        busy = false
                    }
                }
            }, Modifier.fillMaxWidth(), enabled = !busy && outcome != null)
        }
        BasicText(
            stringResource(R.string.contact_attempts_title), Modifier.semantics { heading() },
            style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg),
        )
        ContactAttempts(opts.attempts, opts.guardians.associate { it.guardianId to it.guardianName })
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

internal val outcomeResources = mapOf(
    "reached" to R.string.contact_outcome_reached,
    "no_answer" to R.string.contact_outcome_no_answer,
    "wrong_number" to R.string.contact_outcome_wrong_number,
    "left_message" to R.string.contact_outcome_left_message,
)

internal fun markResource(mark: String): Int = when (mark) {
    "present" -> R.string.mark_present
    "absent" -> R.string.mark_absent
    "late" -> R.string.mark_late
    "excused" -> R.string.mark_excused
    else -> R.string.mark_unmarked
}
