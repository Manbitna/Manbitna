package com.manbitna.app.extrasessions

import org.json.JSONObject
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.schedule.rowChip
import com.manbitna.app.followup.QueueScreen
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

/** `H:MM` for the week summary's total, in the school's digits. */
internal fun extraTotal(minutes: Int): String = "%d:%02d".format(minutes / 60, minutes % 60)

/**
 * «الحصص الإضافية» for the direction (FR-019 to FR-024; 046 T030): the one data view of upcoming, unseen
 * and past sessions, «اطّلعت على الكل», and one session's sheet ([initialSheet] opens it from a card or a push).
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
    preview: JSONObject? = null,
    initialView: String? = null,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var sheet by rememberSaveable { mutableStateOf(initialSheet) }
    var attempt by rememberSaveable { mutableIntStateOf(0) }
    var problem by remember { mutableStateOf<com.manbitna.app.api.ApiProblem?>(null) }
    val seen = stringResource(R.string.extra_seen)
    val open = stringResource(R.string.extra_open_session)

    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(
            title = stringResource(R.string.extra_list_title),
            onBack = onBack,
            actions = {
                MbIconButton(R.drawable.ic_circle_check, stringResource(R.string.extra_seen_all), {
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
                })
                MbIconButton(R.drawable.ic_settings, stringResource(R.string.extra_types_title), onOpenTypes)
                MbIconButton(R.drawable.ic_plus, stringResource(R.string.extra_add_action), onAdd)
            },
        )
        problem?.let { MbBanner(MbBannerKind.Error, problemText(it), Modifier.padding(horizontal = space.s4), onClose = { problem = null }) }
        QueueScreen(
            source = api,
            path = "/extra-sessions",
            views = listOf(
                "upcoming" to stringResource(R.string.extra_view_upcoming),
                "unseen" to stringResource(R.string.extra_filter_unseen),
                "past" to stringResource(R.string.extra_view_past),
            ),
            filters = listOf(
                "date" to stringResource(R.string.ui_col_date),
                "group" to stringResource(R.string.extra_col_group),
                "filter" to stringResource(R.string.extra_filter_by),
            ),
            searchLabel = null,
            emptyText = stringResource(R.string.extra_empty),
            printName = stringResource(R.string.extra_list_title),
            modifier = Modifier.weight(1f),
            preview = preview,
            initialView = initialView,
            refreshKey = attempt,
            onOpen = { sheet = it.getString("session_id") },
            row = { item, _, run ->
                val id = item.getString("session_id")
                val unseen = !item.isNull("seen") && !item.optBoolean("seen")
                MbDataRow(
                    id = id,
                    title = item.getString("title"),
                    second = item.getString("second"),
                    chip = rowChip(item, "state"),
                    button = if (unseen) MbDataAction(seen, R.drawable.ic_circle_check) { run { api.markExtraSessionSeen(id) } } else null,
                    menu = listOf(MbDataAction(open, R.drawable.ic_calendar_days) { sheet = id }),
                )
            },
        )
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
