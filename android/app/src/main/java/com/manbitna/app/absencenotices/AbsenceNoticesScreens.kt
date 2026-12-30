package com.manbitna.app.absencenotices

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ABSENCE_CATEGORIES
import com.manbitna.app.api.AbsenceNotice
import com.manbitna.app.api.AbsenceNoticesApi
import com.manbitna.app.api.AbsenceVersion
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import com.manbitna.app.ui.LocalInviter
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.launch

private const val REASON_MAX = 280

@Composable
internal fun rememberAbsenceNotices(api: AbsenceNoticesApi, studentId: String, office: Boolean = false): AbsenceNoticesModel {
    val model = rememberKept("absence-notices", api, studentId, office) { AbsenceNoticesModel(api, studentId, office) }
    LoadEffect("absence-notices", api, studentId, office, failed = { model.failure != null }) { model.load() }
    return model
}

/** «إبلاغ عن غياب» of one child, and its sheet: nothing until the school says this guardian may report (FR-012). */
@Composable
internal fun ReportAbsenceButton(
    api: AbsenceNoticesApi,
    studentId: String,
    modifier: Modifier = Modifier,
    /** Named in the sheet when the guardian has several children. */
    childName: String? = null,
) = ReportAbsenceButton(rememberAbsenceNotices(api, studentId), modifier, childName)

@Composable
internal fun ReportAbsenceButton(model: AbsenceNoticesModel, modifier: Modifier = Modifier, childName: String? = null) {
    if (model.list?.canReport == true) {
        MbButton(
            stringResource(if (model.office) R.string.absence_notice_office_record else R.string.absence_notice_action), model::report,
            modifier.fillMaxWidth(), variant = com.manbitna.app.ui.components.MbButtonVariant.Tinted, icon = R.drawable.ic_calendar, size = MbButtonSize.Wide,
        )
    }
    AbsenceSheet(model, childName)
}

/** The child's page: the reports not over yet, the button, and the way to all of them. */
@Composable
internal fun ChildAbsencesSection(api: AbsenceNoticesApi, studentId: String, onOpenAll: () -> Unit) {
    val model = rememberAbsenceNotices(api, studentId)
    val list = model.list ?: return
    if (!list.canReport && list.items.isEmpty()) return
    val space = LocalMbSpacing.current
    Column(verticalArrangement = Arrangement.spacedBy(space.s3)) {
        MbSectionHeader(
            stringResource(R.string.absence_notice_title),
            actionLabel = stringResource(R.string.absence_notice_history).takeIf { list.items.isNotEmpty() }, onAction = onOpenAll,
        )
        list.items.filter { it.state == "active" }.forEach { AbsenceCard(it, model, Modifier.padding(horizontal = space.s4)) }
        ReportAbsenceButton(model, Modifier.padding(horizontal = space.s4))
    }
}

/** Every report of a pupil, for a verified guardian or the office. The reason is shown here and nowhere else (FR-013). */
@Composable
internal fun AbsenceNoticesPage(
    api: AbsenceNoticesApi,
    studentId: String,
    office: Boolean,
    /** A link says which pupil by id only, so the page asks for the name. */
    loadName: suspend () -> String?,
    modifier: Modifier = Modifier,
    start: String? = null,
) {
    val model = rememberAbsenceNotices(api, studentId, office)
    var name by rememberKept("absence-notices-name", studentId) { mutableStateOf<String?>(null) }
    LoadEffect("absence-notices-name", studentId, failed = { name == null }) { name = loadName() }
    LaunchedEffect(model, model.list != null) { model.begin(start) }
    AbsenceNoticesContent(model, name, modifier)
}

@Composable
internal fun AbsenceNoticesContent(model: AbsenceNoticesModel, name: String?, modifier: Modifier = Modifier) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    Column(modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            name?.let { BasicText(it, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg)) }
            model.failure?.let { error ->
                MbBanner(MbBannerKind.Error, failureText(error), actionLabel = stringResource(R.string.sync_retry), onAction = { scope.launch { model.load() } })
            }
            val list = model.list
            when {
                list == null -> if (model.failure == null) MbSkeleton()
                list.items.isEmpty() -> MbEmptyState(stringResource(R.string.absence_notice_empty), icon = R.drawable.ic_calendar)
                else -> list.items.forEach { AbsenceCard(it, model, history = true) }
            }
        }
        ReportAbsenceButton(model, Modifier.padding(space.s4))
    }
}

@StringRes
private fun categoryLabel(code: String): Int = when (code) {
    "illness" -> R.string.absence_notice_category_illness
    "appointment" -> R.string.absence_notice_category_appointment
    "family" -> R.string.absence_notice_category_family
    "travel" -> R.string.absence_notice_category_travel
    else -> R.string.absence_notice_category_other
}

@StringRes
private fun stateLabel(code: String): Int = when (code) {
    "active" -> R.string.absence_notice_state_active
    "over" -> R.string.absence_notice_state_over
    else -> R.string.absence_notice_state_cancelled
}

@StringRes
private fun eventLabel(code: String): Int = when (code) {
    "reported" -> R.string.absence_notice_event_reported
    "changed" -> R.string.absence_notice_event_changed
    else -> R.string.absence_notice_event_cancelled
}

@StringRes
private fun byLabel(code: String): Int = when (code) {
    "you" -> R.string.absence_notice_by_you
    "guardian" -> R.string.absence_notice_by_guardian
    else -> R.string.absence_notice_by_office
}

@StringRes
private fun channelLabel(code: String): Int = when (code) {
    "app" -> R.string.absence_notice_channel_app
    "web" -> R.string.absence_notice_channel_web
    "phone" -> R.string.absence_notice_channel_phone
    "desk" -> R.string.absence_notice_channel_desk
    else -> R.string.absence_notice_channel_assistant
}

/** Writes the days of a report: one session day, or «من … إلى …». */
@Composable
internal fun absenceDays(): (first: String, last: String) -> String {
    val dates = schoolDates()
    val range = stringResource(R.string.absence_notice_range)
    return { first, last -> if (first == last) dates.day(first) else range.format(dates.day(first), dates.day(last)) }
}

@Composable
private fun AbsenceCard(notice: AbsenceNotice, model: AbsenceNoticesModel, modifier: Modifier = Modifier, history: Boolean = false) {
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val colors = LocalMbColors.current
    var open by remember(notice.id) { mutableStateOf(false) }
    Column(modifier.mbCard().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
            BasicText(absenceDays()(notice.firstDay, notice.lastDay), Modifier.weight(1f), style = type.bodyStrong.copy(color = colors.fg))
            MbStatusChip(MbStatusKind.Neutral, stringResource(stateLabel(notice.state)), showIcon = false)
        }
        notice.category?.let { BasicText(stringResource(categoryLabel(it)), style = type.body.copy(color = colors.fg)) }
        if (open) notice.history.forEach { BasicText(versionLine(it, notice.history.size > 1), style = type.small.copy(color = colors.fg2)) }
        if (notice.canChange || notice.canCancel) MbButtonRow { button ->
            if (notice.canChange) MbButton(stringResource(R.string.absence_notice_change), { model.change(notice) }, button, MbButtonVariant.Secondary)
            if (notice.canCancel) MbButton(stringResource(R.string.absence_notice_cancel), { model.cancel(notice) }, button, MbButtonVariant.Danger)
        }
        if (history && !open) MbButton(stringResource(R.string.absence_notice_history), { open = true }, Modifier.fillMaxWidth(), MbButtonVariant.Quiet)
    }
}

/** «إبلاغ · أنت · الثلاثاء 29 ديسمبر 08:10»; the office also reads how and why. */
@Composable
private fun versionLine(v: AbsenceVersion, days: Boolean): String = listOfNotNull(
    stringResource(eventLabel(v.event)),
    v.byName ?: stringResource(byLabel(v.by)),
    schoolDates().moment(v.at),
    if (days) absenceDays()(v.firstDay, v.lastDay) else null,
    v.channel?.let { stringResource(channelLabel(it)) },
    v.reason,
).joinToString(" · ")

/** The one sheet of a new report, a change and a cancellation. The save runs in the page's scope, so closing does not cut it. */
@Composable
internal fun AbsenceSheet(model: AbsenceNoticesModel, childName: String? = null) {
    val scope = rememberCoroutineScope()
    val inviter = LocalInviter.current
    val context = LocalContext.current
    val draft = model.draft ?: return
    val cancelling = draft.kind == AbsenceDraft.Kind.Cancel
    MbBottomSheet(
        onDismiss = model::dismiss,
        title = stringResource(
            when {
                cancelling -> R.string.absence_notice_cancel
                draft.kind == AbsenceDraft.Kind.Change -> R.string.absence_notice_change_title
                model.office -> R.string.absence_notice_office_record
                else -> R.string.absence_notice_action
            },
        ),
        footer = {
            val other = draft.problem?.notice != null
            Column(verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s3)) {
                draft.problem?.takeIf { !other }?.let { ProblemBanner(it) }
                MbButtonRow { button ->
                    MbButton(stringResource(if (cancelling) R.string.action_back else R.string.action_cancel), model::dismiss, button, MbButtonVariant.Secondary)
                    if (!other) MbButton(
                        stringResource(
                            when {
                                cancelling -> R.string.absence_notice_cancel
                                draft.kind == AbsenceDraft.Kind.Change -> R.string.absence_notice_save
                                model.office -> R.string.action_save
                                else -> R.string.absence_notice_send
                            },
                        ),
                        { scope.launch { model.send()?.let { inviter?.say(context.getString(it)) } } },
                        button, if (cancelling) MbButtonVariant.DangerFill else MbButtonVariant.Primary, loading = draft.saving,
                    )
                }
            }
        },
    ) { AbsenceSheetContent(model, draft, childName) }
}

@Composable
internal fun AbsenceSheetContent(model: AbsenceNoticesModel, draft: AbsenceDraft, childName: String?) {
    val space = LocalMbSpacing.current
    Column(Modifier.fillMaxWidth().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        // The report to change instead, or this one as it is now, takes the place of the form, with its two actions.
        draft.problem?.takeIf { it.notice != null }?.let { problem ->
            ProblemBanner(problem)
            AbsenceCard(requireNotNull(problem.notice), model)
            return@Column
        }
        childName?.let { SheetLine(it, strong = true) }
        if (draft.kind == AbsenceDraft.Kind.Cancel) CancelFields(draft) else ReportFields(model, draft)
        if (model.office && draft.kind != AbsenceDraft.Kind.Report) {
            MbTextArea(
                draft.reason, { draft.reason = it.take(REASON_MAX) }, stringResource(R.string.absence_notice_office_reason), maxChars = REASON_MAX,
                help = stringResource(R.string.presence_app_note_hint), error = draft.refused["reason"]?.let { stringResource(it) }, required = true,
            )
        }
        // Written for families.
        if (!model.office && draft.kind != AbsenceDraft.Kind.Cancel) SheetLine(stringResource(R.string.absence_notice_hint))
    }
}

@Composable
private fun ProblemBanner(problem: AbsenceProblem) = MbBanner(
    if (problem.error == null) MbBannerKind.Warning else MbBannerKind.Error,
    problem.text?.let { stringResource(it) } ?: failureText(requireNotNull(problem.error)),
)

@Composable
private fun CancelFields(draft: AbsenceDraft) {
    val notice = requireNotNull(draft.notice)
    SheetLine(absenceDays()(notice.firstDay, notice.lastDay), strong = true)
    // Over already: the office withdraws the whole report.
    val ends = notice.started && notice.state != "over"
    SheetLine(stringResource(if (ends) R.string.absence_notice_cancel_started else R.string.absence_notice_cancel_body))
}

@Composable
private fun ReportFields(model: AbsenceNoticesModel, draft: AbsenceDraft) {
    if (draft.kind == AbsenceDraft.Kind.Report) {
        MbSegmented(
            listOf(
                MbOption("today", stringResource(R.string.absence_notice_today)),
                MbOption("tomorrow", stringResource(R.string.absence_notice_tomorrow)),
                MbOption("other", stringResource(R.string.absence_notice_other_days)),
            ),
            draft.day, { draft.day = it },
        )
    }
    if (draft.day == "other") {
        if (!model.office && draft.notice?.started == true) {
            SheetLine(stringResource(R.string.absence_notice_first_fixed, schoolDates().day(draft.first)))
        } else {
            MbDateField(draft.first, draft::startOn, stringResource(R.string.absence_notice_from))
        }
        MbDateField(draft.last, { draft.last = it }, stringResource(R.string.absence_notice_until))
    }
    draft.refused["days"]?.let { MbFieldMessage(stringResource(it), isError = true) }
    MbRadioGroup(
        ABSENCE_CATEGORIES.map { MbOption(it, stringResource(categoryLabel(it))) },
        draft.category, { draft.category = it }, stringResource(R.string.absence_notice_reason),
    )
    draft.refused["category"]?.let { MbFieldMessage(stringResource(it), isError = true) }
    if (model.office && draft.kind == AbsenceDraft.Kind.Report) {
        MbRadioGroup(
            listOf("phone", "desk").map { MbOption(it, stringResource(channelLabel(it))) },
            draft.channel, { draft.channel = it }, stringResource(R.string.absence_notice_channel),
        )
    }
}

@Composable
private fun SheetLine(text: String, strong: Boolean = false) {
    val type = LocalMbType.current
    val colors = LocalMbColors.current
    BasicText(text, style = if (strong) type.bodyStrong.copy(color = colors.fg) else type.small.copy(color = colors.fg2))
}
