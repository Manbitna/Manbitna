package com.manbitna.app.family

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen

/** Published attendance (004 US5 T132; FR-022) under [header], the today card, as the one data view (046). A null [studentId] is the student's own. */
@Composable
internal fun FamilyAttendanceScreen(source: QueueSource, studentId: String?, modifier: Modifier = Modifier, header: @Composable () -> Unit = {}) = RowsScreen(
    source,
    path = studentId?.let { "children/$it/attendance" } ?: "my-attendance",
    printPath = studentId?.let { "/children/$it/attendance/print" } ?: "/me/attendance/print",
    title = stringResource(R.string.sessions_title),
    emptyText = stringResource(R.string.family_attendance_empty),
    modifier = modifier,
    header = header,
)
