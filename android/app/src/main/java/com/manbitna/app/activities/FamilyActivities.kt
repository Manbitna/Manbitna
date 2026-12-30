package com.manbitna.app.activities

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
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
import com.manbitna.app.api.FamilyActivity
import com.manbitna.app.api.ProblemException
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.timeRange
import com.manbitna.app.ui.uiLanguage
import java.util.UUID
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.launch

/** The 005 child-item type of an invitation (047 research R1). */
internal const val ACTIVITY_ITEM_TYPE = "activity_invitation"

@Composable
private fun chip(a: FamilyActivity): Pair<MbStatusKind, String> = when {
    !a.consentRequired -> MbStatusKind.Neutral to stringResource(R.string.activities_family_information)
    a.answer == "agree" -> MbStatusKind.Present to stringResource(R.string.activities_family_agreed)
    a.answer == "decline" -> MbStatusKind.Absent to stringResource(R.string.activities_family_declined)
    else -> MbStatusKind.Unmarked to stringResource(R.string.activities_family_waiting)
}

@Composable
private fun whenText(a: FamilyActivity, monthNames: String?): String {
    val digits = LocalMbDigits.current
    return "${schoolDates().day(a.day)} · ${timeRange(a.starts, a.ends, digits)}"
}

/** The invitations of one child (or all); a failed read leaves what was there. */
@Composable
private fun rememberInvitations(api: ActivitiesApi, name: String, studentId: String?, openOnly: Boolean, version: Int): List<FamilyActivity> {
    var items by rememberKept(name, studentId) { mutableStateOf<List<FamilyActivity>>(emptyList()) }
    LoadEffect(name, studentId, version) {
        try {
            items = api.invitations(studentId, openOnly)
        } catch (c: CancellationException) {
            throw c
        } catch (_: Exception) {
            markFailed()
        }
    }
    return items
}

/** The two answers, and why one could not be saved. A card sends the note already written. */
@Composable
private fun AnswerButtons(api: ActivitiesApi, a: FamilyActivity, note: String, onDone: () -> Unit) {
    val scope = rememberCoroutineScope()
    var sending by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<String?>(null) }
    val other = stringResource(R.string.activities_error_check)

    fun say(agrees: Boolean) {
        sending = true; failure = null
        scope.launch {
            try {
                api.answer(a.noticeId, UUID.randomUUID().toString(), agrees, note)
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
        MbButtonRow { button ->
            MbButton(stringResource(R.string.activities_family_decline), { say(false) }, button, variant = MbButtonVariant.Secondary, enabled = !sending)
            MbButton(stringResource(R.string.activities_family_agree), { say(true) }, button, enabled = !sending)
        }
    }
}

/** Still waits for this guardian's answer. */
private val FamilyActivity.asks: Boolean get() = canAnswer && answer == null

/**
 * Home (FR-009; 012 FR-023), into the caller's column: one card with the two answers per invitation that waits for
 * one, [between], then the others as one line each.
 */
@Composable
internal fun FamilyActivityCards(api: ActivitiesApi, monthNames: String?, onOpen: (String) -> Unit, between: @Composable () -> Unit) {
    val space = LocalMbSpacing.current
    var version by remember { mutableIntStateOf(0) }
    val (asking, answered) = rememberInvitations(api, "family-activities", null, true, version).partition { it.asks }
    asking.forEach { a ->
        MbListCard {
            val (kind, label) = chip(a)
            MbListRow(
                primary = a.title,
                secondary = listOf(a.childName, whenText(a, monthNames), a.place).filter(String::isNotBlank).joinToString(" · "),
                chevron = true,
                showDivider = false,
                onClick = { onOpen(a.noticeId) },
            )
            Column(Modifier.padding(start = space.s4, end = space.s4, bottom = space.s3), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                MbStatusChip(kind, label)
                AnswerButtons(api, a, a.note.orEmpty()) { version++ }
            }
        }
    }
    between()
    if (answered.isNotEmpty()) MbListCard {
        answered.forEachIndexed { i, a ->
            val (kind, label) = chip(a)
            MbListRow(
                primary = a.title,
                secondary = "${a.childName} · ${schoolDates().day(a.day)}",
                // Below the text: beside it the long answers squeeze it.
                below = { MbStatusChip(kind, label) },
                chevron = true,
                showDivider = i < answered.lastIndex,
                onClick = { onOpen(a.noticeId) },
            )
        }
    }
}

/** The child's page «الأنشطة»: every invitation of this child, past ones included. */
@Composable
internal fun ChildActivitiesSection(api: ActivitiesApi, studentId: String, monthNames: String?, onOpen: (String) -> Unit) {
    val items = rememberInvitations(api, "child-activities", studentId, false, 0)
    if (items.isEmpty()) return
    Column {
        MbSectionHeader(text = stringResource(R.string.activities_family_title))
        MbListCard(Modifier.padding(horizontal = LocalMbSpacing.current.s4)) {
            items.forEachIndexed { i, a ->
                val (kind, label) = chip(a)
                MbListRow(
                    primary = a.name,
                    secondary = whenText(a, monthNames),
                    trailing = { MbStatusChip(kind, label) },
                    showDivider = i < items.lastIndex,
                    onClick = { onOpen(a.noticeId) },
                )
            }
        }
    }
}

/** A child item's page: the activity when the notice is an invitation, else [notice]. */
@Composable
internal fun ActivityOrNotice(
    api: ActivitiesApi,
    noticeId: String,
    monthNames: String?,
    modifier: Modifier,
    back: () -> Unit,
    notice: @Composable () -> Unit,
) {
    var found by rememberKept("activity-invitation", noticeId) { mutableStateOf<FamilyActivity?>(null) }
    var probed by rememberKept("activity-probed", noticeId) { mutableStateOf(false) }
    var version by remember { mutableIntStateOf(0) }
    LoadEffect("activity-or-notice", noticeId, version) {
        try {
            found = api.invitations(null, false).firstOrNull { it.noticeId == noticeId }
        } catch (c: CancellationException) {
            throw c
        } catch (_: Exception) {
            // Another kind of item still opens; an invitation shows as its notice until the next load.
            markFailed()
        }
        probed = true
    }
    val activity = found
    when {
        !probed -> MbSkeleton(rows = 3, modifier = modifier.padding(LocalMbSpacing.current.s4))
        activity == null -> notice()
        else -> FamilyActivityPage(api, activity, monthNames, modifier, back) { version++ }
    }
}

@Composable
internal fun FamilyActivityPage(api: ActivitiesApi, a: FamilyActivity, monthNames: String?, modifier: Modifier, back: () -> Unit, onAnswered: () -> Unit) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    var note by rememberSaveable(a.noticeId) { mutableStateOf(a.note.orEmpty()) }
    var saved by rememberSaveable(a.noticeId) { mutableStateOf(false) }
    // FR-032: an answered invitation asks again only when the person wants to change the answer.
    var changing by rememberSaveable(a.noticeId) { mutableStateOf(false) }
    Column(modifier.fillMaxSize()) {
        com.manbitna.app.ui.components.MbTopBar(title = a.name, onBack = back)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            if (saved) MbBanner(MbBannerKind.Success, stringResource(R.string.activities_family_answered))
            MbDetails(
                listOfNotNull(
                    MbDetailRow(stringResource(R.string.activities_family_child), a.childName),
                    MbDetailRow(stringResource(R.string.activities_day), schoolDates().day(a.day)),
                    MbDetailRow(stringResource(R.string.activities_time), timeRange(a.starts, a.ends, digits), ltrValue = true),
                    MbDetailRow(stringResource(R.string.activities_place), a.place),
                    a.description?.let { MbDetailRow(stringResource(R.string.activities_description), it) },
                    a.bring?.let { MbDetailRow(stringResource(R.string.activities_bring), it) },
                ),
            )
            val (kind, label) = chip(a)
            MbStatusChip(kind, label)
            a.cancelReason?.let { MbBanner(MbBannerKind.Warning, stringResource(R.string.activities_cancelled_banner, it)) }
            if (a.consentRequired && a.cancelReason == null) {
                val until = when {
                    !a.canAnswer -> stringResource(R.string.activities_family_closed)
                    a.replyBy != null -> stringResource(R.string.activities_family_deadline, schoolDates().day(a.replyBy))
                    else -> stringResource(R.string.activities_family_open_until)
                }
                BasicText(until, style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2))
            }
            if (a.canAnswer && (a.answer == null || changing)) {
                BasicText(stringResource(R.string.activities_family_question, a.childName), style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg))
                MbTextArea(note, { note = it }, stringResource(R.string.activities_family_note), maxChars = 280)
                AnswerButtons(api, a, note) { saved = true; changing = false; onAnswered() }
            } else {
                a.note?.let { BasicText(it, style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg)) }
                if (a.canAnswer) {
                    MbButton(stringResource(R.string.activities_family_change), { saved = false; changing = true }, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary)
                }
            }
        }
    }
}
