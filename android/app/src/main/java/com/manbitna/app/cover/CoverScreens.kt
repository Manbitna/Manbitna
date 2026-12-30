package com.manbitna.app.cover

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
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.CandidateDto
import com.manbitna.app.api.CoverDecisionRequestDto
import com.manbitna.app.api.CoverOptionsDto
import com.manbitna.app.api.DeskItemDto
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbOption
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.grouped
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.timeRange
import kotlinx.coroutines.launch

/**
 * What happens to one session of an absent teacher (004 US2): a substitute, no cover with a note, or 038's cancellation.
 * An absence nobody confirmed is confirmed first (FR-042). A refusal keeps everything chosen and typed (FR-011).
 */
@Composable
fun CoverOptionsSheet(
    vm: CoverOptionsViewModel,
    item: DeskItemDto,
    onDecided: () -> Unit,
    modifier: Modifier = Modifier,
    /** Opens 038's confirmation, which offers the families' notice. */
    onCancelSession: () -> Unit = {},
    /** The composer addressed to the group's guardians (FR-010); null for whoever may not write to them from here. */
    onNotifyFamilies: (() -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    LoadEffect("cover-options", vm, item.session.id) { if (!vm.loadOptions(item.session.id)) markFailed() }
    val originalDecisionId by rememberSaveable { mutableStateOf(item.decision?.id) }
    var selectedId by rememberSaveable { mutableStateOf<String?>(null) }
    var overrideReason by rememberScreenDraft("cover-override") { mutableStateOf("") }
    var changeReason by rememberScreenDraft("cover-change") { mutableStateOf("") }
    var note by rememberScreenDraft("cover-note") { mutableStateOf("") }
    var inviteEmail by rememberScreenDraft("cover-invite") { mutableStateOf("") }
    var allowAnnouncements by rememberSaveable { mutableStateOf(false) }
    val muted = type.small.copy(color = colors.fg2)

    Column(
        modifier = modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        val dates = schoolDates()
        BasicText(item.session.group.label, style = type.bodyStrong.copy(color = colors.fg))
        BasicText(
            "${dates.day(item.session.sessionDate)} · ${timeRange(item.session.startTime, item.session.endTime, dates.digits)} · ${item.absentTeacher.name}",
            style = muted,
        )
        item.decision?.let {
            val now = listOfNotNull(stringResource(coverStateLabel(it.kind)), it.substitute?.name).joinToString(" · ")
            BasicText(stringResource(R.string.cover_options_current, now), style = muted)
            if (it.kind == "assigned" && onNotifyFamilies != null) {
                MbButton(stringResource(R.string.cover_notify_families), onNotifyFamilies, Modifier.fillMaxWidth(), MbButtonVariant.Secondary)
            }
        }
        if (originalDecisionId != item.decision?.id || vm.conflictDetected) {
            MbBanner(MbBannerKind.Warning, stringResource(R.string.problem_cover_conflict))
            return@Column
        }
        val opts = vm.options
        if (opts == null) {
            vm.problem?.let { MbBanner(MbBannerKind.Error, coverProblemText(it)) } ?: MbSkeleton(rows = 4)
            return@Column
        }
        if (opts.absenceStatus == "reported") {
            vm.problem?.let { MbBanner(MbBannerKind.Error, coverProblemText(it)) }
            MbBanner(MbBannerKind.Warning, stringResource(R.string.cover_options_unconfirmed))
            MbButton(
                stringResource(R.string.absence_action_confirm),
                { scope.launch { vm.confirmAbsence(item.absenceId, item.session.id) } }, Modifier.fillMaxWidth(), loading = vm.loading,
            )
            return@Column
        }
        val selected = (opts.free + opts.override).firstOrNull { it.staffId == selectedId }
        BasicText(stringResource(R.string.cover_options_intro), style = muted)
        if (opts.changeReasonRequired) {
            MbTextArea(
                changeReason, { changeReason = it },
                stringResource(if (item.decision == null) R.string.cover_options_late_reason else R.string.cover_options_change_reason),
                maxChars = 280, required = true,
            )
        }

        MbSectionHeader(stringResource(R.string.cover_section_assign), horizontalPadding = 0.dp)
        if (opts.free.isEmpty()) BasicText(stringResource(R.string.cover_options_none_free), style = muted)
        MbSelect(
            options = substituteOptions(opts), selectedId = selected?.staffId, onSelect = { selectedId = it },
            label = stringResource(R.string.changes_field_teacher), placeholder = stringResource(R.string.extra_choose_teacher),
        )
        if (selected?.let(vm::needsOverrideReason) == true) {
            MbTextArea(overrideReason, { overrideReason = it }, stringResource(R.string.cover_options_override_reason), maxChars = 280, required = true)
        }
        if (selected?.hasAccount == false) {
            MbTextField(inviteEmail, { inviteEmail = it }, stringResource(R.string.cover_options_invite_email), kind = MbFieldKind.Ltr)
        }
        MbCheckbox(allowAnnouncements, { allowAnnouncements = it }, stringResource(R.string.cover_options_allow_announcements))
        vm.problem?.let { MbBanner(MbBannerKind.Error, coverProblemText(it)) }
        val decide: (CoverDecisionRequestDto, CandidateDto?) -> Unit = { request, candidate ->
            scope.launch { if (vm.decide(item.session.id, request, candidate)) onDecided() }
        }
        val reason = changeReason.trim().ifEmpty { null }
        MbButton(
            stringResource(R.string.cover_action_assign),
            {
                decide(
                    CoverDecisionRequestDto(
                        absenceId = item.absenceId, expectedDecisionId = item.decision?.id, kind = "assigned",
                        substituteStaffId = selected?.staffId, overrideReason = overrideReason.trim().ifEmpty { null },
                        changeReason = reason, inviteEmail = inviteEmail.trim().ifEmpty { null }, allowAnnouncements = allowAnnouncements,
                    ),
                    selected,
                )
            },
            Modifier.fillMaxWidth(), loading = vm.loading, enabled = selected != null,
        )

        MbSectionHeader(stringResource(R.string.cover_section_uncovered), horizontalPadding = 0.dp)
        BasicText(stringResource(R.string.cover_section_uncovered_hint), style = muted)
        MbTextArea(note, { note = it }, stringResource(R.string.cover_options_uncovered_note), maxChars = 280, required = true)
        MbButton(
            stringResource(R.string.cover_action_uncovered),
            { decide(CoverDecisionRequestDto(item.absenceId, item.decision?.id, "uncovered", note = note.trim(), changeReason = reason), null) },
            Modifier.fillMaxWidth(), MbButtonVariant.Secondary, loading = vm.loading, enabled = note.trim().length >= 3,
        )

        if (opts.canCancel) {
            MbSectionHeader(stringResource(R.string.cover_section_cancel), horizontalPadding = 0.dp)
            BasicText(stringResource(R.string.cover_section_cancel_hint), style = muted)
            MbButton(stringResource(R.string.cover_action_cancel), onCancelSession, Modifier.fillMaxWidth(), MbButtonVariant.Danger)
        }
    }
}

/** Teachers first, those who need a reason with why, then the other employees; whoever is blocked last, greyed (FR-006). */
@Composable
private fun substituteOptions(o: CoverOptionsDto): List<MbOption> {
    val noAccount = stringResource(R.string.cover_options_no_account)
    val words = mapOf(
        "busy" to stringResource(R.string.cover_flag_busy),
        "outside_availability" to stringResource(R.string.cover_flag_outside_availability),
        "absent_themselves" to stringResource(R.string.cover_blocked_absent_themselves),
        "confirmed_absence" to stringResource(R.string.cover_blocked_confirmed_absence),
        "not_active" to stringResource(R.string.cover_blocked_not_active),
    )
    fun options(list: List<CandidateDto>) = list.map { c ->
        val why = (c.overrideFlags + c.blockedReasons).map { words[it] ?: it } + listOfNotNull(noAccount.takeIf { !c.hasAccount })
        MbOption(c.staffId, c.name, why.joinToString(" · ").ifEmpty { null }, enabled = c.blockedReasons.isEmpty())
    }
    val (teachers, others) = (o.free + o.override).partition { it.teaching }
    return options(teachers).grouped(stringResource(R.string.staff_other_employees), options(others))
        .grouped(stringResource(R.string.cover_options_blocked), options(o.blocked))
}

/** A refusal raised here has no title of its own. */
@Composable
private fun coverProblemText(problem: ApiProblem): String = if (problem.title.isNotBlank()) problem.title else when (problem.code) {
    "reason_required" -> stringResource(R.string.problem_reason_required)
    "override_reason_required" -> stringResource(R.string.problem_override_reason_required)
    "substitute_unavailable" -> stringResource(R.string.problem_substitute_unavailable)
    else -> problemText(problem)
}

/** The decisions of one session's cover (004 US2 T079) as the one data view (046). */
@Composable
internal fun CoverHistoryScreen(source: QueueSource, sessionId: String, modifier: Modifier = Modifier) = RowsScreen(
    source, "sessions/$sessionId/cover", "/sessions/$sessionId/cover/print",
    stringResource(R.string.cover_history_title), stringResource(R.string.cover_history_empty), modifier,
)

internal fun coverStateLabel(state: String): Int = when (state) {
    "pending_confirmation" -> R.string.desk_state_pending_confirmation
    "pending" -> R.string.desk_state_pending
    "assigned" -> R.string.desk_state_assigned
    "cancelled" -> R.string.desk_state_cancelled
    "uncovered" -> R.string.desk_state_uncovered
    else -> R.string.status_none
}
