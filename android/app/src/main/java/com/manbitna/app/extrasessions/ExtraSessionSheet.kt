package com.manbitna.app.extrasessions

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ExtraSession
import com.manbitna.app.api.ExtraSessionDetail
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatMoment
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/**
 * One extra session as a bottom sheet over the direction's list (FR-020, FR-021, FR-035): the facts, the reason or
 * «لم يذكر المعلّم سببًا», the note, the check with names, the history, and «اطّلعت», «تعديل», «إلغاء الحصة», «فتح الحصة».
 */
@Composable
internal fun ExtraSessionSheet(
    api: SchedulingApi,
    sessionId: String,
    timezone: String,
    monthNames: String?,
    onChanged: () -> Unit,
    onEdit: (ExtraSession) -> Unit,
    onOpenSession: (ExtraSession) -> Unit,
    onCancel: (ExtraSession) -> Unit,
    onDismiss: () -> Unit,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var detail by remember(sessionId) { mutableStateOf<ExtraSessionDetail?>(null) }
    var failure by remember(sessionId) { mutableStateOf<Throwable?>(null) }
    var attempt by remember(sessionId) { mutableIntStateOf(0) }
    var busy by remember(sessionId) { mutableStateOf(false) }
    var problem by remember(sessionId) { mutableStateOf<ApiProblem?>(null) }

    LaunchedEffect(api, sessionId, attempt) {
        failure = null
        detail = try {
            api.getExtraSession(sessionId)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
            null
        }
    }

    fun act(call: suspend () -> Unit) {
        scope.launch {
            busy = true
            problem = null
            try {
                call()
                onChanged()
                attempt++
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (refused: ProblemException) {
                problem = refused.problem
            } finally {
                busy = false
            }
        }
    }

    MbBottomSheet(onDismiss = onDismiss, title = detail?.session?.group?.label ?: stringResource(R.string.extra_list_title)) {
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            problem?.let { MbBanner(MbBannerKind.Error, problemText(it), onClose = { problem = null }) }
            val loaded = detail
            when {
                failure != null -> MbEmptyState(text = failureText(failure!!), actionLabel = stringResource(R.string.sync_retry), onAction = { attempt++ })
                loaded == null -> MbSkeleton(rows = 4)
                else -> {
                    ExtraSessionFacts(loaded, timezone, monthNames)
                    val s = loaded.session
                    val editable = s.editable && s.status != "cancelled"
                    val open = stringResource(R.string.extra_open_session)
                    val cancel = stringResource(R.string.extra_cancel_session)
                    MbButtonRow(
                        more = buildList {
                            if (s.seen == false) add(MbDataAction(open, R.drawable.ic_calendar) { onOpenSession(s) })
                            if (editable) add(MbDataAction(cancel, R.drawable.ic_x, danger = true) { onCancel(s) })
                        },
                    ) { button ->
                        if (editable) MbButton(stringResource(R.string.extra_edit), { onEdit(s) }, button, MbButtonVariant.Secondary)
                        if (s.seen == false) {
                            MbButton(stringResource(R.string.extra_seen), { act { api.markExtraSessionSeen(sessionId) } }, button, loading = busy)
                        } else {
                            MbButton(open, { onOpenSession(s) }, button)
                        }
                    }
                }
            }
        }
    }
}

/** What the direction reads about one session; the server already decided what this viewer may see. */
@Composable
internal fun ExtraSessionFacts(detail: ExtraSessionDetail, timezone: String, monthNames: String?) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val s = detail.session
    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
            if (s.status == "cancelled") MbStatusChip(MbStatusKind.Neutral, stringResource(R.string.extra_state_cancelled), showIcon = false)
            else ExtraSessionChip()
            if (s.needsDecision == true) MbStatusChip(MbStatusKind.Late, stringResource(R.string.extra_state_needs_decision), showIcon = false)
        }
        BasicText(extraWhenLine(null, s.date, s.start, s.end, s.room?.name, monthNames), style = type.body.copy(color = colors.fg))
        BasicText(listOf(s.teacher.name, s.type.label).joinToString(" · "), style = type.small.copy(color = colors.fg2))
        BasicText(stringResource(R.string.extra_added_by, s.addedByName), style = type.small.copy(color = colors.fg2))
        if (s.needsDecision == true) BasicText(stringResource(R.string.extra_needs_decision_hint), style = type.small.copy(color = colors.late))

        Section(stringResource(R.string.extra_detail_reason))
        BasicText(
            detail.reason?.takeIf { it.isNotBlank() } ?: stringResource(R.string.extra_no_reason),
            style = type.body.copy(color = if (detail.reason.isNullOrBlank()) colors.fg2 else colors.fg),
        )
        s.note?.takeIf { it.isNotBlank() }?.let {
            Section(stringResource(R.string.extra_detail_note))
            BasicText(it, style = type.body.copy(color = colors.fg))
        }
        detail.check?.let { check ->
            Section(stringResource(R.string.extra_detail_check))
            if (check.findings.isEmpty()) BasicText(stringResource(R.string.extra_check_ok), style = type.small.copy(color = colors.fg2))
            check.findings.forEach { FindingLine(it) }
        }
        if (detail.history.isNotEmpty()) {
            Section(stringResource(R.string.extra_detail_history))
            detail.history.forEach { e ->
                val line = listOfNotNull(
                    extraEventRes(e.kind)?.let { stringResource(it) },
                    e.actor,
                    extraChannelRes(e.channel)?.let { stringResource(it) },
                    runCatching { formatMoment(e.at, timezone, language, monthNames, digits) }.getOrNull(),
                ).joinToString(" · ")
                BasicText(line, style = type.small.copy(color = colors.fg))
                e.reason?.takeIf { it.isNotBlank() }?.let { BasicText(it, style = type.small.copy(color = colors.fg2)) }
            }
        }
    }
}

@Composable
private fun Section(title: String) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    BasicText(title, Modifier.padding(top = LocalMbSpacing.current.s2).semantics { heading() }, style = type.caption.copy(color = colors.fg2))
}

/**
 * «تعديل» on the dated session page of an extra session before it starts (T058, FR-025). Shown only when the server says
 * this reader may still change it (`editable`), so a teacher sees it on the sessions she added and the direction on every
 * one. Cancelling is the page's own action, as for any lesson (038 FR-052).
 */
@Composable
internal fun ExtraSessionActions(api: SchedulingApi, sessionId: String, onEdit: (ExtraSession) -> Unit, modifier: Modifier = Modifier) {
    var session by rememberKept("extra-actions", sessionId) { mutableStateOf<ExtraSession?>(null) }
    LoadEffect("extra-actions", api, sessionId) {
        session = try {
            api.getExtraSession(sessionId).session
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            null // Not one this reader may change (for example added by the direction): no actions.
        }
    }
    val s = session?.takeIf { it.editable && it.status != "cancelled" } ?: return
    MbButton(stringResource(R.string.extra_edit), { onEdit(s) }, modifier.fillMaxWidth(), MbButtonVariant.Secondary)
}
