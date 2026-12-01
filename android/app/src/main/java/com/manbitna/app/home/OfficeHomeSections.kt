package com.manbitna.app.home

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentSummary
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind

/**
 * Office home `enrolment_queue` section (002 T067; plan.md "Home sections"):
 * lists applicants and students needing desk attention, with a direct jump to the student record
 * or the full directory.
 */
@Composable
fun EnrolmentQueueSection(
    api: StudentsApi,
    membershipId: String,
    onOpenStudent: (String) -> Unit,
    onOpenDirectory: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var queue by remember(membershipId) { mutableStateOf<List<StudentSummary>>(emptyList()) }

    LaunchedEffect(membershipId) {
        when (val r = api.listStudents(membershipId, statuses = listOf(StudentStatus.Applicant), limit = 20)) {
            is ApiResult.Ok -> queue = r.value.items
            is ApiResult.Err -> queue = emptyList()
        }
    }

    Column(modifier = modifier.fillMaxWidth()) {
        MbSectionHeader(
            text = stringResource(R.string.section_enrolment_queue),
            count = queue.size.takeIf { it > 0 }?.toString(),
            actionLabel = stringResource(R.string.action_open),
            onAction = onOpenDirectory,
        )
        if (queue.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.empty_enrolment_queue))
        } else {
            queue.forEach { s ->
                val attention = s.attention.map { stringResource(StudentLabels.attention(it)) }.joinToString(" · ")
                MbListRow(
                    primary = s.displayName,
                    secondary = listOf("\u2066${s.schoolNumber}\u2069", attention).filter { it.isNotEmpty() }.joinToString(" · "),
                    trailing = {
                        MbStatusChip(kind = MbStatusKind.Neutral, label = stringResource(StudentLabels.status(s.status)))
                    },
                    onClick = { onOpenStudent(s.studentId) },
                )
            }
        }
    }
}
