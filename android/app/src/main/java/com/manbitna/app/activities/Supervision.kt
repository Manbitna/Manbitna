package com.manbitna.app.activities

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ActivitiesApi
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.Supervision
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.dayText
import com.manbitna.app.home.rememberKept
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import java.util.UUID
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.launch

@Composable
private fun dutyChip(s: Supervision): Pair<MbStatusKind, String> = when {
    s.state == "cancelled" -> MbStatusKind.Absent to stringResource(R.string.activities_state_cancelled)
    s.reply == "accepted" -> MbStatusKind.Present to stringResource(R.string.activities_duty_accepted)
    s.reply == "declined" -> MbStatusKind.Absent to stringResource(R.string.activities_duty_declined)
    else -> MbStatusKind.Unmarked to stringResource(R.string.activities_duty_waiting)
}

@Composable
private fun whenText(s: Supervision, monthNames: String?): String {
    val digits = LocalMbDigits.current
    return "${dayText(s.day, uiLanguage(), monthNames, digits)} · ${isolate(digits.format("${s.starts}–${s.ends}"))}"
}

/** The reply buttons the standing reply leaves, and why one could not be saved. */
@Composable
private fun ReplyButtons(api: ActivitiesApi, s: Supervision, onDone: () -> Unit) {
    val scope = rememberCoroutineScope()
    var sending by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    val other = stringResource(R.string.activities_error_check)

    fun say(accepted: Boolean) {
        sending = true; failure = null
        scope.launch {
            try {
                api.reply(s.activityId, UUID.randomUUID().toString(), accepted)
                onDone()
            } catch (c: CancellationException) {
                throw c
            } catch (e: Exception) {
                val problem = (e as? ProblemException)?.problem
                failure = problem?.errors?.values?.firstOrNull() ?: problem?.title?.ifEmpty { null } ?: other
            }
            sending = false
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s2)) {
        failure?.let { MbBanner(MbBannerKind.Error, it) }
        if (s.reply != "accepted") {
            MbButton(stringResource(R.string.activities_duty_accept), { say(true) }, Modifier.fillMaxWidth(), enabled = !sending)
        }
        if (s.reply != "declined") {
            MbButton(stringResource(R.string.activities_duty_decline), { say(false) }, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary, enabled = !sending)
        }
    }
}

/** Home (047 US4): one card per supervision until the day ends; a failed read leaves what was there. */
@Composable
internal fun SupervisionCards(api: ActivitiesApi, monthNames: String?, onOpen: (String) -> Unit, modifier: Modifier = Modifier) {
    val space = LocalMbSpacing.current
    var version by remember { mutableIntStateOf(0) }
    var items by rememberKept("supervisions") { mutableStateOf<List<Supervision>>(emptyList()) }
    LoadEffect("supervisions", version) {
        try {
            items = api.supervisions()
        } catch (c: CancellationException) {
            throw c
        } catch (_: Exception) {
            markFailed()
        }
    }
    if (items.isEmpty()) return
    Column(modifier, verticalArrangement = Arrangement.spacedBy(space.s3)) {
        items.forEach { s ->
            MbListCard {
                val (kind, label) = dutyChip(s)
                MbListRow(
                    primary = stringResource(R.string.activities_duty_title, s.name),
                    secondary = listOf(whenText(s, monthNames), s.place).joinToString(" · "),
                    chevron = true,
                    showDivider = false,
                    onClick = { onOpen(s.activityId) },
                )
                Column(Modifier.padding(start = space.s4, end = space.s4, bottom = space.s3), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    MbStatusChip(kind, label)
                    if (s.canReply && s.reply == "none") ReplyButtons(api, s) { version++ }
                }
            }
        }
    }
}

/** One supervision: the activity, the reply, and the pupils once accepted. */
@Composable
internal fun SupervisionPage(api: ActivitiesApi, id: String, monthNames: String?, modifier: Modifier, back: () -> Unit) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    var version by remember { mutableIntStateOf(0) }
    var found by rememberKept("supervision", id) { mutableStateOf<Supervision?>(null) }
    var failed by rememberKept("supervision-failed", id) { mutableStateOf(false) }
    var saved by rememberSaveable(id) { mutableStateOf(false) }
    LoadEffect("supervision", id, version) {
        try {
            found = api.supervision(id)
            failed = false
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            // Gone (removed, past): what was shown must not stay.
            if ((e as? ProblemException)?.problem?.status == 404) found = null
            failed = true
            markFailed()
        }
    }
    val s = found
    Column(modifier.fillMaxSize()) {
        MbTopBar(title = s?.name ?: stringResource(R.string.activities_title), onBack = back)
        if (s == null) {
            if (failed) MbEmptyState(stringResource(R.string.inbox_no_longer_available)) else MbSkeleton(rows = 3, modifier = Modifier.padding(space.s4))
            return@Column
        }
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            if (saved) item { MbBanner(MbBannerKind.Success, stringResource(R.string.activities_duty_replied)) }
            item {
                MbDetails(
                    listOfNotNull(
                        MbDetailRow(stringResource(R.string.activities_day), dayText(s.day, uiLanguage(), monthNames, digits)),
                        MbDetailRow(stringResource(R.string.activities_time), digits.format("${s.starts}–${s.ends}"), ltrValue = true),
                        MbDetailRow(stringResource(R.string.activities_place), s.place),
                        s.description?.let { MbDetailRow(stringResource(R.string.activities_description), it) },
                        s.bring?.let { MbDetailRow(stringResource(R.string.activities_bring), it) },
                    ),
                )
            }
            s.cancelReason?.let { item { MbBanner(MbBannerKind.Warning, stringResource(R.string.activities_cancelled_banner, it)) } }
            item { dutyChip(s).let { (kind, label) -> MbStatusChip(kind, label) } }
            if (s.canReply) item { ReplyButtons(api, s) { saved = true; version++ } }
            val pupils = s.students
            if (pupils != null) {
                item { MbSectionHeader(text = stringResource(R.string.activities_tab_students)) }
                if (pupils.isEmpty()) item { MbEmptyState(stringResource(R.string.activities_no_students)) }
                items(pupils) { p ->
                    MbListRow(
                        primary = p.name,
                        secondary = listOfNotNull(p.group.ifEmpty { null }, p.note).joinToString(" · "),
                        trailing = {
                            val (kind, label) = when (p.answer) {
                                "agree" -> MbStatusKind.Present to R.string.activities_answer_agreed
                                "decline" -> MbStatusKind.Absent to R.string.activities_answer_declined
                                "none" -> MbStatusKind.Unmarked to R.string.activities_answer_none
                                else -> MbStatusKind.Neutral to R.string.activities_not_asked
                            }
                            MbStatusChip(kind, stringResource(label))
                        },
                        dataRow = true,
                    )
                }
            } else if (s.canReply) {
                item { BasicText(stringResource(R.string.activities_duty_after), style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2)) }
            }
        }
    }
}
