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
import com.manbitna.app.R
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.AttendanceTodayDto
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind

/** Director `uncovered_sessions` and administrator/coordinator `cover_desk` home tiles (T061, T079). */
@Composable
fun CoverDeskHomeTile(
    api: AttendanceApi,
    isDirector: Boolean,
    onOpenCoverDesk: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var today by remember { mutableStateOf<AttendanceTodayDto?>(null) }
    LaunchedEffect(Unit) { today = runCatching { api.getAttendanceToday() }.getOrNull() }
    val count = today?.pending ?: 0

    Column(modifier = modifier.fillMaxWidth()) {
        MbSectionHeader(
            text = stringResource(if (isDirector) R.string.section_uncovered_sessions else R.string.section_cover_desk),
            count = count.takeIf { it > 0 }?.toString(),
            actionLabel = stringResource(R.string.home_open_cover_desk),
            onAction = onOpenCoverDesk,
        )
        val preview = today?.deskPreview.orEmpty()
        if (preview.isEmpty()) {
            MbEmptyState(text = stringResource(if (isDirector) R.string.empty_uncovered_sessions else R.string.empty_cover_desk))
        } else {
            preview.forEach { item ->
                MbListRow(
                    primary = "${item.session.group.label} · ${item.absentTeacher.name}",
                    secondary = "\u2066${item.session.startTime}-${item.session.endTime}\u2069",
                    trailing = { MbStatusChip(kind = MbStatusKind.Late, label = item.state) },
                    onClick = onOpenCoverDesk,
                )
            }
        }
    }
}

/** Office `registers_due` / `missing_registers` home tile (T121). */
@Composable
fun OfficeRegistersDueTile(
    api: AttendanceApi,
    onOpenOutstanding: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var today by remember { mutableStateOf<AttendanceTodayDto?>(null) }
    LaunchedEffect(Unit) { today = runCatching { api.getAttendanceToday() }.getOrNull() }
    val outstanding = today?.registersOutstanding ?: 0

    Column(modifier = modifier.fillMaxWidth()) {
        MbSectionHeader(
            text = stringResource(R.string.section_missing_registers),
            count = outstanding.takeIf { it > 0 }?.toString(),
            actionLabel = stringResource(R.string.action_open),
            onAction = onOpenOutstanding,
        )
        if (outstanding == 0) {
            MbEmptyState(text = stringResource(R.string.empty_missing_registers))
        }
    }
}

/** Teacher `registers_due` home tile with cover badge for substitutes (T079, T109). */
@Composable
fun TeacherRegistersDueTile(
    registers: List<MyRegisterItemDto>,
    onOpenRegister: (String) -> Unit,
    onOpenAll: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier = modifier.fillMaxWidth()) {
        MbSectionHeader(
            text = stringResource(R.string.section_registers_due),
            count = registers.count { it.status != "submitted" }.takeIf { it > 0 }?.toString(),
            actionLabel = stringResource(R.string.action_open),
            onAction = onOpenAll,
        )
        if (registers.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.empty_registers_due))
        } else {
            registers.forEach { r ->
                MbListRow(
                    primary = r.session.group.label,
                    secondary = "\u2066${r.session.startTime}-${r.session.endTime}\u2069",
                    trailing = {
                        MbStatusChip(
                            kind = if (r.cover) MbStatusKind.Excused else MbStatusKind.Neutral,
                            label = if (r.cover) "cover" else r.status,
                        )
                    },
                    onClick = { onOpenRegister(r.session.id) },
                )
            }
        }
    }
}
