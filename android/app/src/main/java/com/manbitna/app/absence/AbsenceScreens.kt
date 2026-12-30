package com.manbitna.app.absence

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.AbsenceDto
import com.manbitna.app.cover.coverStateLabel
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.LocalInviter
import com.manbitna.app.ui.SchoolDates
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.timeRange
import kotlinx.coroutines.launch
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.OffsetDateTime

// `ReportAbsenceScreen` (teacher and on-behalf entry) lives in ReportAbsenceScreen.kt (015 FR-041).

/** The teacher's own absences (004 US1 T059) as the one data view (046). */
@Composable
internal fun MyAbsencesScreen(source: QueueSource, onOpenAbsence: (String) -> Unit, onNewAbsence: () -> Unit, modifier: Modifier = Modifier) = RowsScreen(
    source, "my-absences", "/absences/mine/print", stringResource(R.string.absence_my_title), stringResource(R.string.absence_empty), modifier,
    header = {
        MbButton(stringResource(R.string.android_report_my_absence), onNewAbsence, Modifier.fillMaxWidth().padding(vertical = 12.dp), icon = R.drawable.ic_plus)
    },
    onOpen = onOpenAbsence,
)

/**
 * One absence (T060): the office confirms or withdraws it over the sessions it hits; its teacher changes or withdraws
 * a report nobody confirmed (FR-043).
 */
@Composable
fun AbsenceDetailScreen(
    vm: AbsencesViewModel,
    absenceId: String,
    canConfirm: Boolean,
    modifier: Modifier = Modifier,
    onEdit: (() -> Unit)? = null,
    /** The desk's view of the affected sessions (046): it scrolls [header], the absence and its actions, above them. */
    sessions: (@Composable (absence: AbsenceDto, header: @Composable () -> Unit) -> Unit)? = null,
) {
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val colors = LocalMbColors.current
    val scope = rememberCoroutineScope()
    val inviter = LocalInviter.current
    val withdrawn = stringResource(R.string.absence_withdrawn_toast)
    var withdrawing by rememberSaveable { mutableStateOf(false) }
    var withdrawReason by rememberScreenDraft("absence-withdraw-reason") { mutableStateOf("") }
    LoadEffect("absence", vm, absenceId) { if (!vm.loadDetail(absenceId)) markFailed() }

    val absence = vm.detail
    val problem: @Composable () -> Unit = { vm.problem?.let { MbBanner(MbBannerKind.Error, problemText(it)) } }
    val withdrawDialog: @Composable (AbsenceDto) -> Unit = { a ->
        if (withdrawing) MbDialog(
            title = stringResource(R.string.absence_action_withdraw), body = "${a.staff.name} · ${absenceRange().write(a.startsAt, a.endsAt)}",
            confirmLabel = stringResource(R.string.absence_action_withdraw), destructive = true, reasonRequired = true,
            reason = withdrawReason, onReasonChange = { withdrawReason = it }, reasonLabel = stringResource(R.string.absence_field_withdraw_reason),
            onDismiss = { withdrawing = false },
            onConfirm = {
                withdrawing = false
                scope.launch {
                    if (vm.withdraw(a.id, withdrawReason)) {
                        withdrawReason = ""
                        inviter?.say(withdrawn)
                    }
                }
            },
        )
    }
    val summary: @Composable (AbsenceDto) -> Unit = { a ->
        problem()
        BasicText(a.staff.name, style = type.bodyStrong.copy(color = colors.fg))
        BasicText(absenceRange().write(a.startsAt, a.endsAt), style = type.body.copy(color = colors.fg))
        MbStatusChip(kind = statusKind(a.status), label = stringResource(statusLabel(a.status)))
        if (sessions == null && canConfirm && a.status == "reported") {
            MbButton(stringResource(R.string.absence_action_confirm), { scope.launch { vm.confirm(a.id) } }, Modifier.fillMaxWidth(), loading = vm.loading)
        }
        if (!canConfirm && a.status == "reported" && onEdit != null) {
            MbButton(stringResource(R.string.action_edit), onEdit, Modifier.fillMaxWidth(), MbButtonVariant.Secondary, icon = R.drawable.ic_pencil)
        }
    }
    val withdraw: @Composable (AbsenceDto) -> Unit = { a ->
        if (a.status != "withdrawn" && (canConfirm || a.status == "reported")) {
            MbButton(stringResource(R.string.absence_action_withdraw), { withdrawing = true }, Modifier.fillMaxWidth(), MbButtonVariant.Danger, loading = vm.loading)
        }
        withdrawDialog(a)
    }
    if (sessions != null && absence != null) {
        sessions(absence) {
            Column(Modifier.fillMaxWidth().padding(vertical = space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                summary(absence)
                val showConfirm = canConfirm && absence.status == "reported"
                val showWithdraw = absence.status != "withdrawn" && (canConfirm || absence.status == "reported")
                if (showConfirm || showWithdraw) {
                    com.manbitna.app.ui.components.MbButtonRow { button ->
                        if (showWithdraw) {
                            MbButton(stringResource(R.string.absence_action_withdraw), { withdrawing = true }, button, MbButtonVariant.Danger, loading = vm.loading)
                        }
                        if (showConfirm) {
                            MbButton(stringResource(R.string.absence_action_confirm), { scope.launch { vm.confirm(absence.id) } }, button, loading = vm.loading)
                        }
                    }
                }
                withdrawDialog(absence)
                BasicText(stringResource(R.string.absence_affected_title), style = type.bodyStrong.copy(color = colors.fg))
            }
        }
        return
    }

    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        if (absence == null) {
            problem()
            if (vm.problem == null) MbSkeleton(rows = 4)
            return@Column
        }
        summary(absence)
        BasicText(stringResource(R.string.absence_affected_title), style = type.bodyStrong.copy(color = colors.fg))
        if (absence.affectedSessions.isEmpty()) {
            BasicText(stringResource(R.string.absence_affected_empty), style = type.small.copy(color = colors.fg2))
        }
        val dates = schoolDates()
        absence.affectedSessions.forEach { s ->
            MbListRow(
                primary = s.session.group.label,
                secondary = "${dates.day(s.session.sessionDate)} · ${timeRange(s.session.startTime, s.session.endTime, dates.digits)}",
                trailing = {
                    MbStatusChip(
                        kind = if (s.state == "assigned") MbStatusKind.Present else MbStatusKind.Late,
                        label = stringResource(coverStateLabel(s.state)),
                    )
                },
            )
        }
        withdraw(absence)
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

/**
 * Writes the time of an absence (004 FR-043): a whole day by its day, several by the first and the last, anything else
 * with its times. Text that cannot be read stays as it came.
 */
internal class AbsenceRange(private val dates: SchoolDates, private val wholeDay: String, private val range: String) {
    fun write(startsAt: String, endsAt: String): String {
        val zone = dates.settings.zoneId
        fun local(at: String) = runCatching { OffsetDateTime.parse(at).atZoneSameInstant(zone).toLocalDateTime() }.getOrNull()
        val from = local(startsAt) ?: return "$startsAt · $endsAt"
        val to = local(endsAt) ?: return "$startsAt · $endsAt"
        fun day(d: LocalDateTime) = dates.day(d.toLocalDate().toString())
        return when {
            from.toLocalTime() == LocalTime.MIDNIGHT && to.toLocalTime() == LocalTime.MIDNIGHT && to > from ->
                if (to.minusDays(1) == from) wholeDay.format(day(from)) else range.format(day(from), day(to.minusDays(1)))
            from.toLocalDate() == to.toLocalDate() ->
                "${day(from)} ${timeRange(from.toLocalTime().toString(), to.toLocalTime().toString(), dates.digits)}"
            else -> range.format(dates.moment(startsAt), dates.moment(endsAt))
        }
    }
}

@Composable
internal fun absenceRange() = AbsenceRange(schoolDates(), stringResource(R.string.absence_whole_day), stringResource(R.string.absence_range))
