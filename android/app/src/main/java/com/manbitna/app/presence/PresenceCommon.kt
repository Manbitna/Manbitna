package com.manbitna.app.presence

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.launch

internal fun reasonLabel(reason: String): Int = when (reason) {
    "teacherAbsent" -> R.string.presence_reason_teacher_absent
    "medicalEmergency" -> R.string.presence_reason_medical_emergency
    else -> R.string.presence_reason_programme_finished
}

internal fun etaLabel(minutes: Int): Int = when (minutes) {
    15 -> R.string.presence_app_eta_15
    30 -> R.string.presence_app_eta_30
    else -> R.string.presence_app_eta_60
}

internal fun policyLabel(policy: String): Int = when (policy) {
    "slotsOrPropose" -> R.string.presence_app_policy_slots_or_propose
    "guardianProposes" -> R.string.presence_app_policy_guardian_proposes
    else -> R.string.presence_app_policy_slots
}

/** The 004 call outcomes (FR-024), in the call sheet's order. */
internal val CALL_OUTCOMES = listOf(
    "reached" to R.string.contact_outcome_reached,
    "no_answer" to R.string.contact_outcome_no_answer,
    "wrong_number" to R.string.contact_outcome_wrong_number,
    "left_message" to R.string.contact_outcome_left_message,
)

/** Local checks get their own sentence; the server's problems keep their translated title. */
@Composable
internal fun presenceProblemText(problem: ApiProblem): String = when (problem.code.takeIf { problem.title.isBlank() }) {
    "presence_eta_required" -> stringResource(R.string.presence_app_err_eta)
    "presence_answer_kind_invalid" -> stringResource(R.string.presence_app_err_answer)
    "presence_slots_invalid" -> stringResource(R.string.presence_app_err_slots)
    "presence_reason_required" -> stringResource(R.string.presence_app_err_reason)
    "presence_fields_required" -> stringResource(R.string.presence_app_err_fields)
    "presence_no_recipient" -> stringResource(R.string.presence_app_err_confirm)
    "presence_note_too_long" -> stringResource(R.string.presence_app_err_note)
    "presence_collector_required" -> stringResource(R.string.presence_app_err_collector)
    "presence_cancel_reason_required" -> stringResource(R.string.presence_app_err_cancel)
    else -> problemText(problem)
}

@Composable
internal fun PresenceProblem(problem: ApiProblem?, modifier: Modifier = Modifier) {
    problem ?: return
    MbBanner(kind = MbBannerKind.Error, text = presenceProblemText(problem), modifier = modifier)
}

/** The first load of a page failed: why, and a way to ask again (028 FR-039). */
@Composable
internal fun PresenceUnloaded(problem: ApiProblem, modifier: Modifier = Modifier, load: suspend () -> Unit) {
    val scope = rememberCoroutineScope()
    PresencePage(modifier) {
        MbBanner(
            kind = MbBannerKind.Error, text = presenceProblemText(problem),
            actionLabel = stringResource(R.string.sync_retry), onAction = { scope.launch { load() } },
        )
    }
}

/** The school's written day and time of an ISO instant. */
@Composable
internal fun presenceTime(iso: String?): String = iso?.takeIf { it.isNotBlank() }?.let { schoolDates().moment(it) }.orEmpty()

/** A scrolling page body with the screens' spacing. */
@Composable
internal fun PresencePage(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val space = LocalMbSpacing.current
    Column(
        modifier.fillMaxSize().background(LocalMbColors.current.bg).verticalScroll(rememberScrollState()).padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
        content = content,
    )
}

@Composable
internal fun PresenceText(text: String, strong: Boolean = false, quiet: Boolean = false, modifier: Modifier = Modifier) {
    val type = LocalMbType.current
    val colors = LocalMbColors.current
    BasicText(
        text,
        modifier,
        style = when {
            strong -> type.bodyStrong.copy(color = colors.fg)
            quiet -> type.small.copy(color = colors.fg2)
            else -> type.body.copy(color = colors.fg)
        },
    )
}
