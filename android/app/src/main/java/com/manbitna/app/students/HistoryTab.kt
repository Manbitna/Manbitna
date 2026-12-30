package com.manbitna.app.students

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.HistoryEvent
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** Student readable history tab (002 T103; FR-019): status, links, masked numbers, verifications. */
@Composable
fun HistoryTab(
    api: StudentsApi,
    membershipId: String,
    studentId: String,
    modifier: Modifier = Modifier,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var events by rememberKept("history", studentId) { mutableStateOf<List<HistoryEvent>>(emptyList()) }
    var nextCursor by rememberKept("history-next", studentId) { mutableStateOf<String?>(null) }
    var error by rememberKept("history-error", studentId) { mutableStateOf<String?>(null) }
    var loaded by rememberKept("history-loaded", studentId) { mutableStateOf(false) }

    suspend fun load(cursor: String? = null) {
        when (val r = studentRequest { api.getStudentHistory(membershipId, studentId, cursor = cursor, limit = 25) }) {
            is ApiResult.Ok -> {
                events = if (cursor == null) r.value.items else events + r.value.items
                nextCursor = r.value.nextCursor
                error = null
                loaded = true
            }
            is ApiResult.Err -> {
                error = r.problem.title
                loaded = true
            }
        }
    }

    LoadEffect("history", studentId, failed = { error != null }) { load() }

    Column(modifier = modifier.fillMaxWidth().padding(space.s4)) {
        if (error != null) MbBanner(kind = MbBannerKind.Error, text = error!!, modifier = Modifier.padding(bottom = space.s3))
        if (!loaded && error == null) {
            com.manbitna.app.ui.components.MbSkeleton(rows = 3)
            return
        }
        if (events.isEmpty() && loaded && error == null) {
            MbEmptyState(text = stringResource(R.string.history_empty))
            return
        }
        val dates = schoolDates()
        com.manbitna.app.ui.components.MbListCard {
            events.forEachIndexed { index, e ->
                val meta = buildList {
                    e.effectiveOn?.let { add(dates.date(it)) }
                    e.actorName?.let { add(it) }
                    e.reason?.let { add("${stringResource(R.string.history_reason)}: $it") }
                }.joinToString(" · ")
                MbListRow(
                    primary = e.summary,
                    secondary = meta.ifEmpty { dates.moment(e.occurredAt) },
                    showDivider = index < events.lastIndex,
                )
            }
        }
        if (nextCursor != null) {
            MbButton(
                text = stringResource(R.string.history_more),
                variant = MbButtonVariant.Secondary,
                size = MbButtonSize.Wide,
                onClick = { scope.launch { load(nextCursor) } },
                modifier = Modifier.fillMaxWidth().padding(top = space.s3),
            )
        }
    }
}
