package com.manbitna.app.family

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.FamilyAttendanceDto
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind

/** US5 T132: state holder for guardian ChildAttendanceScreen and student MyAttendanceScreen. */
class ChildAttendanceViewModel(private val api: AttendanceApi) {
    var data by mutableStateOf<FamilyAttendanceDto?>(null)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    suspend fun loadChild(studentId: String, from: String? = null, to: String? = null): Boolean = runCatchingProblem {
        data = api.getChildAttendance(studentId, from, to)
    }

    suspend fun loadMine(from: String? = null, to: String? = null): Boolean = runCatchingProblem {
        data = api.getMyAttendance(from, to)
    }

    private suspend fun runCatchingProblem(block: suspend () -> Unit): Boolean {
        problem = null
        return try { block(); true } catch (e: ProblemException) { problem = e.problem; false }
    }
}

/** Guardian's "الحضور" tab on a linked child's page (feature 004 US5 T132; FR-022). */
@Composable
fun ChildAttendanceScreen(
    vm: ChildAttendanceViewModel,
    studentId: String,
    modifier: Modifier = Modifier,
) {
    LaunchedEffect(studentId) { vm.loadChild(studentId) }
    FamilyAttendanceBody(vm.data, vm.problem, modifier)
}

/** Student's own released attendance screen (feature 004 US5 T132; FR-022). */
@Composable
fun MyAttendanceScreen(
    vm: ChildAttendanceViewModel,
    modifier: Modifier = Modifier,
) {
    LaunchedEffect(Unit) { vm.loadMine() }
    FamilyAttendanceBody(vm.data, vm.problem, modifier)
}

@Composable
private fun FamilyAttendanceBody(data: FamilyAttendanceDto?, problem: ApiProblem?, modifier: Modifier) {
    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.family_attendance_title))
        problem?.let { p -> Text(p.title.ifBlank { p.code }) }
        val entries = data?.entries.orEmpty()
        if (entries.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.family_attendance_empty))
        } else {
            entries.forEach { e ->
                val time = if (e.startTime != null && e.endTime != null) " · \u2066${e.startTime}-${e.endTime}\u2069" else ""
                val corr = if (e.corrected) " · ${stringResource(R.string.register_corrected_flag)}" else ""
                MbListRow(
                    primary = e.groupLabel,
                    secondary = "\u2066${e.registerDate}\u2069$time$corr",
                    trailing = { MbStatusChip(kind = MbStatusKind.Neutral, label = e.mark) },
                )
            }
        }
    }
}
