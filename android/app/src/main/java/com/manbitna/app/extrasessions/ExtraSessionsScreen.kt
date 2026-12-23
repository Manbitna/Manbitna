package com.manbitna.app.extrasessions

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ExtraSession
import com.manbitna.app.api.ExtraSessionList
import com.manbitna.app.api.ExtraSessionSummary
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.weekdayName
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/** The list's period, as the contract's `period` query names it. */
internal enum class ExtraPeriod(val wire: String, @StringRes val label: Int) {
    Week("week", R.string.extra_period_week),
    Month("month", R.string.extra_period_month),
    All("all", R.string.extra_period_all),
}

/** The list's state filter, as the contract's `filter` query names it; [All] sends none. */
internal enum class ExtraFilter(val wire: String?, @StringRes val label: Int) {
    All(null, R.string.extra_filter_all),
    Unseen("unseen", R.string.extra_filter_unseen),
    Teachers("teachers", R.string.extra_filter_teachers),
    Office("office", R.string.extra_filter_office),
    Cancelled("cancelled", R.string.extra_filter_cancelled),
}

/** `H:MM` for the week summary's total, in the school's digits. */
internal fun extraTotal(minutes: Int): String = "%d:%02d".format(minutes / 60, minutes % 60)

/** Rows the direction has not seen yet come first («New ones first»); otherwise the school's order is kept. */
internal fun extraRowsOrder(items: List<ExtraSession>): List<ExtraSession> = items.sortedBy { if (it.seen == false) 0 else 1 }

/**
 * «الحصص الإضافية» for the direction (FR-019 to FR-024): period and state chips, the week summary, uniform rows with
 * new ones first, «اطّلعت على الكل», and one session's sheet ([initialSheet] opens it from a card or a push).
 */
@Composable
internal fun ExtraSessionsScreen(
    api: SchedulingApi,
    initialSheet: String?,
    timezone: String,
    monthNames: String?,
    onAdd: () -> Unit,
    onEdit: (ExtraSession) -> Unit,
    onOpenSession: (ExtraSession) -> Unit,
    onCancel: (ExtraSession) -> Unit,
    onOpenTypes: () -> Unit,
    onBack: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val digits = LocalMbDigits.current
    val scope = rememberCoroutineScope()
    var period by rememberScreenDraft("extra-period") { mutableStateOf(ExtraPeriod.Week) }
    var filter by rememberScreenDraft("extra-filter") { mutableStateOf(ExtraFilter.All) }
    var sheet by rememberSaveable { mutableStateOf(initialSheet) }
    var list by rememberKept("extra-list", api, period, filter) { mutableStateOf<ExtraSessionList?>(null) }
    var failure by rememberKept("extra-failure") { mutableStateOf<Throwable?>(null) }
    var attempt by rememberKept("extra-attempt") { mutableIntStateOf(0) }
    var problem by remember { mutableStateOf<com.manbitna.app.api.ApiProblem?>(null) }

    LoadEffect("extra-list", api, period, filter, attempt, failed = { failure != null }) {
        failure = null
        try {
            list = api.listExtraSessions(period.wire, filter = filter.wire)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.extra_list_title),
            onBack = onBack,
            actions = {
                MbIconButton(R.drawable.ic_settings, stringResource(R.string.extra_types_title), onOpenTypes)
                MbIconButton(R.drawable.ic_plus, stringResource(R.string.extra_add_action), onAdd)
            },
        )
        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical = space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            Column(Modifier.padding(horizontal = space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                ExtraChipRow { ExtraPeriod.entries.forEach { p -> ExtraChoiceChip(stringResource(p.label), period == p, { period = p }) } }
                ExtraChipRow { ExtraFilter.entries.forEach { f -> ExtraChoiceChip(stringResource(f.label), filter == f, { filter = f }) } }
            }
            problem?.let { MbBanner(MbBannerKind.Error, problemText(it), Modifier.padding(horizontal = space.s4), onClose = { problem = null }) }
            failure?.let {
                MbBanner(MbBannerKind.Error, failureText(it), Modifier.padding(horizontal = space.s4), actionLabel = stringResource(R.string.sync_retry), onAction = { attempt++ })
            }
            val loaded = list
            if (loaded == null) {
                if (failure == null) MbSkeleton(rows = 4, modifier = Modifier.padding(horizontal = space.s4))
                return@Column
            }
            SummaryLine(loaded.summary, Modifier.padding(horizontal = space.s4))
            if (loaded.items.any { it.seen == false }) {
                MbButton(
                    stringResource(R.string.extra_seen_all),
                    {
                        scope.launch {
                            try {
                                api.markAllExtraSessionsSeen()
                                attempt++
                            } catch (cancelled: CancellationException) {
                                throw cancelled
                            } catch (refused: ProblemException) {
                                problem = refused.problem
                            }
                        }
                    },
                    Modifier.padding(horizontal = space.s4),
                    MbButtonVariant.Tinted,
                )
            }
            if (loaded.items.isEmpty()) {
                MbEmptyState(text = stringResource(R.string.extra_empty))
                return@Column
            }
            val rows = extraRowsOrder(loaded.items)
            MbListCard(Modifier.padding(horizontal = space.s4)) {
                rows.forEachIndexed { i, s ->
                    val date = runCatching { LocalDate.parse(s.date) }.getOrNull()
                    val day = date?.let { "${weekdayName(it, uiLanguage())} ${digits.format(it.dayOfMonth)}" } ?: s.date
                    MbListRow(
                        primary = "${s.group.label} · $day",
                        secondary = listOf(isolate(digits.format("${s.start.take(5)}–${s.end.take(5)}")), s.teacher.name, s.type.label).joinToString(" · "),
                        trailing = {
                            MbStatusChip(
                                when {
                                    s.status == "cancelled" -> MbStatusKind.Neutral
                                    s.needsDecision == true -> MbStatusKind.Late
                                    else -> MbStatusKind.Neutral
                                },
                                stringResource(extraStateRes(s)),
                                showIcon = false,
                            )
                        },
                        chevron = true,
                        showDivider = i < rows.lastIndex,
                        onClick = { sheet = s.sessionId },
                    )
                }
            }
        }
    }
    sheet?.let { id ->
        ExtraSessionSheet(
            api, id, timezone, monthNames,
            onChanged = { attempt++ },
            onEdit = { sheet = null; onEdit(it) },
            onOpenSession = { sheet = null; onOpenSession(it) },
            onCancel = { sheet = null; onCancel(it) },
            onDismiss = { sheet = null },
        )
    }
}

@Composable
private fun SummaryLine(summary: ExtraSessionSummary, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val digits = LocalMbDigits.current
    val parts = buildList {
        add(digits.format(pluralStringResource(R.plurals.extra_summary_count, summary.count, summary.count)))
        if (summary.byTeachers > 0) add(stringResource(R.string.extra_summary_teachers, digits.format(summary.byTeachers)))
        if (summary.minutes > 0) add(stringResource(R.string.extra_summary_time, isolate(digits.format(extraTotal(summary.minutes)))))
    }
    BasicText(parts.joinToString(" · "), modifier, style = type.small.copy(color = colors.fg2))
}
