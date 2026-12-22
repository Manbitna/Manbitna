package com.manbitna.app.family

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.FamilyAttendanceDto
import com.manbitna.app.api.FamilyEntryDto
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbAttendanceMark
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.attendanceWords
import com.manbitna.app.ui.components.statusKind
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate
import kotlinx.coroutines.CancellationException

/** US5 T132: state holder for guardian ChildAttendanceScreen and student MyAttendanceScreen. */
class ChildAttendanceViewModel(private val api: AttendanceApi) {
    var data by mutableStateOf<FamilyAttendanceDto?>(null)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    /** True while a read is under way, so "loading" is never shown as "nothing published" (015 FR-033). */
    var loading by mutableStateOf(false)
        private set

    suspend fun loadChild(studentId: String, from: String? = null, to: String? = null): Boolean = runCatchingProblem {
        data = api.getChildAttendance(studentId, from, to)
    }

    suspend fun loadMine(from: String? = null, to: String? = null): Boolean = runCatchingProblem {
        data = api.getMyAttendance(from, to)
    }

    private suspend fun runCatchingProblem(block: suspend () -> Unit): Boolean {
        problem = null
        loading = true
        return try { block(); true } catch (e: ProblemException) { problem = e.problem; false } finally { loading = false }
    }
}

/** Guardian's "الحضور" tab on a linked child's page (feature 004 US5 T132; FR-022). */
@Composable
fun ChildAttendanceScreen(
    vm: ChildAttendanceViewModel,
    studentId: String,
    modifier: Modifier = Modifier,
    monthNames: String? = null,
    header: @Composable () -> Unit = {},
) {
    var failure by rememberKept("child-attendance-failure", vm, studentId) { mutableStateOf<Throwable?>(null) }
    var attempt by rememberKept("child-attendance-attempt", vm, studentId) { mutableStateOf(0) }
    LoadEffect("child-attendance", vm, studentId, attempt, failed = { failure != null || vm.problem != null }) {
        failure = null
        try {
            vm.loadChild(studentId)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }
    FamilyAttendanceBody(vm.data, vm.problem, failure, vm.loading, monthNames, { attempt++ }, header, modifier)
}

/** Student's own released attendance screen (feature 004 US5 T132; FR-022). */
@Composable
fun MyAttendanceScreen(
    vm: ChildAttendanceViewModel,
    modifier: Modifier = Modifier,
    monthNames: String? = null,
    header: @Composable () -> Unit = {},
) {
    var failure by rememberKept("my-attendance-failure", vm) { mutableStateOf<Throwable?>(null) }
    var attempt by rememberKept("my-attendance-attempt", vm) { mutableStateOf(0) }
    LoadEffect("my-attendance", vm, attempt, failed = { failure != null || vm.problem != null }) {
        failure = null
        try {
            vm.loadMine()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }
    FamilyAttendanceBody(vm.data, vm.problem, failure, vm.loading, monthNames, { attempt++ }, header, modifier)
}

/** Released entries, newest first: the day, then the later session first. */
internal fun historyOrder(entries: List<FamilyEntryDto>): List<FamilyEntryDto> =
    entries.sortedWith(compareByDescending<FamilyEntryDto> { it.registerDate }.thenByDescending { it.startTime.orEmpty() })

/**
 * The child's attendance history (015 FR-033, FR-035) under [header] (the today card). It scrolls
 * to the oldest entry, writes each state and date in the app language and the school's digits, and tells
 * loading, nothing published and unavailable apart: loading never says "no attendance".
 */
@Composable
private fun FamilyAttendanceBody(
    data: FamilyAttendanceDto?,
    problem: ApiProblem?,
    failure: Throwable?,
    loading: Boolean,
    monthNames: String?,
    onRetry: () -> Unit,
    header: @Composable () -> Unit,
    modifier: Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val words = attendanceWords()
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val entries = remember(data) { historyOrder(data?.entries.orEmpty()) }
    val unavailable = problem != null || failure != null

    LazyColumn(
        modifier = modifier.fillMaxSize().background(colors.bg),
        contentPadding = androidx.compose.foundation.layout.PaddingValues(top = space.s3, bottom = space.s6),
        verticalArrangement = Arrangement.spacedBy(space.s1),
    ) {
        if (unavailable) {
            item(key = "problem") {
                MbBanner(
                    kind = MbBannerKind.Error,
                    text = problem?.let { problemText(it) } ?: failureText(requireNotNull(failure)),
                    actionLabel = stringResource(R.string.sync_retry),
                    onAction = onRetry,
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }
        }
        // The band and the tab name the child and the page; today and the week come first, then every session.
        item(key = "today") { header() }
        item(key = "sessions") { MbSectionHeader(text = stringResource(R.string.sessions_title), modifier = Modifier.padding(top = space.s2)) }
        when {
            loading && data == null -> item(key = "loading") { MbSkeleton(rows = 5, modifier = Modifier.padding(horizontal = space.s4)) }
            data != null && entries.isEmpty() -> item(key = "empty") { MbEmptyState(text = stringResource(R.string.family_attendance_empty)) }
            else -> itemsIndexed(entries, key = { index, e -> "$index|${e.registerDate}|${e.groupLabel}|${e.startTime}" }) { _, e ->
                val mark = MbAttendanceMark.fromCode(e.mark)
                val day = runCatching { LocalDate.parse(e.registerDate) }.getOrNull()
                    ?.let { formatDayDate(it, language, monthNames, digits) } ?: e.registerDate
                val time = if (e.startTime != null && e.endTime != null) isolate(digits.format("${e.startTime}–${e.endTime}")) else null
                val corrected = if (e.corrected) stringResource(R.string.register_corrected_flag) else null
                MbListRow(
                    primary = e.groupLabel,
                    secondary = listOfNotNull(day, time, corrected).joinToString(" · "),
                    trailing = { MbStatusChip(kind = mark.statusKind(), label = words.labelOf(mark)) },
                )
            }
        }
    }
}
