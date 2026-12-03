package com.manbitna.app.attendance

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.ui.components.MbAttendanceMark
import com.manbitna.app.ui.components.MbAttendanceWords
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandChip
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbBandMeta
import com.manbitna.app.ui.components.MbBandTitle
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbHeaderBand
import com.manbitna.app.ui.components.MbRegisterProgress
import com.manbitna.app.ui.components.MbRegisterRow
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTaskScaffold
import com.manbitna.app.ui.components.attendanceWords
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.components.pullUp
import com.manbitna.app.ui.components.statusKind
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.launch
import java.time.LocalDate

/** How far the progress card rides up into the header band (reference: 34 px). */
private val PROGRESS_OVERLAP = 34.dp

/** Teacher "My registers" tab (feature 004 US3 T109; restyled for 012 T034/T049). */
@Composable
fun MyRegistersScreen(
    vm: RegisterViewModel,
    from: String,
    to: String,
    onOpenRegister: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    LaunchedEffect(from, to) { vm.loadMine(from, to) }
    MyRegistersContent(vm.myRegisters, onOpenRegister, modifier)
}

@Composable
fun MyRegistersContent(
    registers: List<MyRegisterItemDto>,
    onOpenRegister: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    LazyColumn(modifier.fillMaxSize().background(colors.bg)) {
        item(key = "band") {
            MbHeaderBand { MbBandTitle(stringResource(R.string.register_my_title), Modifier.padding(top = space.s4)) }
        }
        if (registers.isEmpty()) {
            item(key = "empty") { MbEmptyState(text = stringResource(R.string.register_empty)) }
        }
        items(registers, key = { it.session.id }) { item ->
            RegisterDueCard(item, onOpen = { onOpenRegister(item.session.id) }, Modifier.padding(start = space.s4, end = space.s4, top = space.s3))
        }
    }
}

/** One register waiting for the teacher: group, time, state chip; opens the register. */
@Composable
fun RegisterDueCard(item: MyRegisterItemDto, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val scopeWord = stringResource(if (item.scope == "day") R.string.register_scope_day else R.string.register_scope_session)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .mbCard()
            .clickable(role = Role.Button, onClick = onOpen)
            .defaultMinSize(minHeight = 64.dp)
            .padding(horizontal = space.s4, vertical = space.s3),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        Column(Modifier.weight(1f)) {
            BasicText(item.session.group.label, style = type.bodyStrong.copy(color = colors.fg), maxLines = 1, overflow = TextOverflow.Ellipsis)
            BasicText(
                "$scopeWord · ${isolate("${item.session.startTime}–${item.session.endTime}")}",
                style = type.small.copy(color = colors.fg2),
            )
        }
        if (item.cover) MbStatusChip(kind = MbStatusKind.Excused, label = stringResource(R.string.cover_badge))
        MbStatusChip(kind = registerStatusKind(item.status), label = registerStatusLabel(item.status))
    }
}

private fun registerStatusKind(status: String): MbStatusKind = when (status) {
    "submitted" -> MbStatusKind.Present
    "untouched" -> MbStatusKind.Unmarked
    else -> MbStatusKind.Neutral
}

@Composable
private fun registerStatusLabel(status: String): String = when (status) {
    "submitted" -> stringResource(R.string.register_status_submitted)
    "untouched" -> stringResource(R.string.register_status_untouched)
    else -> stringResource(R.string.register_status_in_progress)
}

/**
 * Attendance register (004 T109/T150, restyled for 012 US2): focused task frame, progress card,
 * unmarked pupils first, four one-tap marks per pupil, sticky send. Marks, undo, sync and
 * submit go through [RegisterViewModel] unchanged (FR-030).
 */
@Composable
fun RegisterScreen(
    vm: RegisterViewModel,
    sessionId: String,
    onCorrectPupil: (String, String?) -> Unit = { _, _ -> },
    onBack: () -> Unit = {},
    language: String = "ar",
    monthNames: String? = null,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    // Reopening the register the view model already holds keeps the marks made on this phone:
    // they reach the server only when the register is sent (004).
    LaunchedEffect(sessionId) { if (vm.register?.session?.id != sessionId) vm.open(sessionId) }
    val reg = vm.register?.takeIf { it.session.id == sessionId }
    if (reg == null) {
        RegisterLoading(problem = vm.problem?.let { it.title.ifBlank { it.code } }, onBack = onBack, modifier = modifier)
        return
    }
    // Order is fixed when the register opens so rows never move under the teacher's finger.
    val order = remember(reg.session.id, reg.revision) { registerOrder(reg.roster, vm.marks).map { it.studentId } }
    val unmarkedAtOpen = remember(order) { order.count { vm.marks[it] == null } }
    val date = runCatching { LocalDate.parse(reg.session.sessionDate) }.getOrNull()

    RegisterContent(
        reg = reg,
        marks = vm.marks,
        order = order,
        unmarkedAtOpen = unmarkedAtOpen,
        dateLabel = date?.let { formatDayDate(it, language, monthNames) } ?: reg.session.sessionDate,
        // Nothing sent yet: the bar shows progress instead of a sync state.
        syncLabel = if (vm.syncState == SyncIndicatorState.SENT && vm.lastReceivedAt == null && reg.status != "submitted") null
        else syncIndicatorLabel(vm.syncState),
        problem = vm.problem?.let { p -> if (p.code == "roster_incomplete") stringResource(R.string.problem_roster_incomplete) else p.title.ifBlank { p.code } },
        canUndo = vm.undoIds.isNotEmpty(),
        onBack = onBack,
        onMark = { id, code -> scope.launch { vm.setMark(id, code) } },
        onMarkRest = { scope.launch { vm.markRemainingPresent() } },
        onUndo = { scope.launch { vm.undoMarkRemaining() } },
        // A sent register comes back from the server read-only, with its corrections window.
        onSubmit = { scope.launch { if (vm.submit()) vm.open(sessionId) } },
        onCorrect = onCorrectPupil,
        modifier = modifier,
    )
}

/** Task frame while the register loads, or with the reason it could not open. */
@Composable
private fun RegisterLoading(problem: String?, onBack: () -> Unit, modifier: Modifier = Modifier) {
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbHeaderBand {
            Row(verticalAlignment = Alignment.CenterVertically) {
                MbBandButton(R.drawable.ic_arrow_left, stringResource(R.string.action_back), onClick = onBack)
                MbBandTitle(stringResource(R.string.register_scope_session), Modifier.padding(horizontal = space.s3))
            }
        }
        if (problem != null) {
            MbBanner(kind = MbBannerKind.Error, text = problem, modifier = Modifier.padding(space.s4))
        } else {
            MbSkeleton(rows = 4, modifier = Modifier.padding(space.s4))
        }
    }
}

/** Stateless register body, shared by [RegisterScreen] and the screenshot tests. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RegisterContent(
    reg: RegisterViewDto,
    marks: Map<String, String?>,
    order: List<String>,
    unmarkedAtOpen: Int,
    dateLabel: String,
    syncLabel: String?,
    problem: String?,
    canUndo: Boolean,
    onBack: () -> Unit,
    onMark: (studentId: String, code: String) -> Unit,
    onMarkRest: () -> Unit,
    onUndo: () -> Unit,
    onSubmit: () -> Unit,
    onCorrect: (studentId: String, current: String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val words = MbAttendanceWords(
        present = reg.labels.present,
        absent = reg.labels.absent,
        late = reg.labels.late,
        excused = reg.labels.excused,
        unmarked = attendanceWords().unmarked,
    )
    val byId = remember(reg.roster) { reg.roster.associateBy { it.studentId } }
    val counts = registerCounts(reg.roster, marks)
    val remainingLabel = if (counts.unmarked > 0) stringResource(R.string.register_remaining, counts.unmarked) else stringResource(R.string.register_all_marked)
    val markedOfTotal = stringResource(R.string.register_marked_of_total, counts.marked, counts.total)
    val scopeTitle = stringResource(if (reg.scope == "day") R.string.register_scope_day else R.string.register_scope_session)

    MbTaskScaffold(
        title = reg.session.group.label,
        overline = stringResource(R.string.register_overline, dateLabel),
        onBack = onBack,
        backLabel = stringResource(R.string.action_back),
        modifier = modifier,
        bandBottomPadding = PROGRESS_OVERLAP + space.s3,
        bandExtras = {
            FlowRow(
                modifier = Modifier.padding(top = space.s3),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                reg.session.room?.let { MbBandChip(it.name, R.drawable.ic_school) }
                MbBandChip(isolate("${reg.session.startTime}–${reg.session.endTime}"), R.drawable.ic_clock)
                MbBandChip(pluralStringResource(R.plurals.register_pupil_count, reg.roster.size, reg.roster.size, isolate(reg.roster.size.toString())), R.drawable.ic_users)
                if (reg.scope == "day") MbBandChip(scopeTitle, R.drawable.ic_calendar)
            }
        },
        actionBar = {
            Column(Modifier.weight(1f)) {
                BasicText(remainingLabel, style = type.bodyStrong.copy(color = colors.fg), maxLines = 1)
                BasicText(syncLabel ?: markedOfTotal, style = type.caption.copy(color = colors.fg2), maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
            if (reg.can.submit) {
                MbButton(text = stringResource(R.string.register_submit), onClick = onSubmit, icon = R.drawable.ic_send)
            }
        },
    ) {
        item(key = "progress") {
            MbRegisterProgress(
                counts = counts,
                markedOfTotal = markedOfTotal,
                remaining = remainingLabel.takeIf { counts.unmarked > 0 },
                words = words,
                modifier = Modifier.padding(horizontal = space.s4).pullUp(PROGRESS_OVERLAP),
            )
        }
        problem?.let { text ->
            item(key = "problem") {
                MbBanner(kind = MbBannerKind.Error, text = text, modifier = Modifier.padding(start = space.s4, end = space.s4, top = space.s3))
            }
        }
        val firstSection = order.take(unmarkedAtOpen)
        val secondSection = order.drop(unmarkedAtOpen)
        if (firstSection.isNotEmpty()) {
            item(key = "head-unmarked") {
                SectionHead(
                    title = stringResource(R.string.register_section_unmarked),
                    count = counts.unmarked.takeIf { it > 0 },
                ) {
                    when {
                        reg.can.write && counts.unmarked > 0 -> MbButton(
                            text = stringResource(R.string.register_mark_remaining),
                            onClick = onMarkRest,
                            variant = MbButtonVariant.Tinted,
                            icon = R.drawable.ic_check,
                        )
                        reg.can.write && canUndo -> MbButton(
                            text = stringResource(R.string.register_undo),
                            onClick = onUndo,
                            variant = MbButtonVariant.Quiet,
                            icon = R.drawable.ic_undo_2,
                        )
                    }
                }
            }
            items(firstSection, key = { "u-$it" }) { id ->
                PupilRow(byId.getValue(id).name, id, marks[id], reg, words, onMark, onCorrect, last = id == firstSection.last())
            }
        }
        if (secondSection.isNotEmpty()) {
            item(key = "head-marked") {
                SectionHead(title = stringResource(R.string.register_section_marked), count = secondSection.size) {
                    BasicText(stringResource(R.string.register_section_marked_hint), style = type.caption.copy(color = colors.fg2))
                }
            }
            items(secondSection, key = { "m-$it" }) { id ->
                PupilRow(byId.getValue(id).name, id, marks[id], reg, words, onMark, onCorrect, last = id == secondSection.last())
            }
        }
        item(key = "end") { Spacer(Modifier.height(space.s6)) }
    }
}

@Composable
private fun SectionHead(title: String, count: Int?, trailing: @Composable () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = space.s4, end = space.s4, top = space.s5, bottom = space.s1)
            .defaultMinSize(minHeight = space.touchTarget),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        BasicText(title, modifier = Modifier.semantics { heading() }, style = type.heading.copy(color = colors.fg))
        count?.let {
            Box(
                Modifier
                    .clip(RoundedCornerShape(space.radiusPill))
                    .background(colors.line)
                    .padding(horizontal = 9.dp, vertical = 2.dp),
            ) { BasicText(isolate(it.toString()), style = type.caption.copy(color = colors.fg2)) }
        }
        Spacer(Modifier.weight(1f))
        trailing()
    }
}

@Composable
private fun PupilRow(
    name: String,
    studentId: String,
    current: String?,
    reg: RegisterViewDto,
    words: MbAttendanceWords,
    onMark: (String, String) -> Unit,
    onCorrect: (String, String?) -> Unit,
    last: Boolean,
) {
    val space = LocalMbSpacing.current
    val mark = MbAttendanceMark.fromCode(current)
    if (reg.can.write) {
        // A tap on the selected mark keeps it: clearing a mark is not a register action (004).
        MbRegisterRow(
            studentName = name,
            mark = mark,
            onMark = { m -> if (m != null) onMark(studentId, m.code) },
            words = words,
            showDivider = !last,
            modifier = Modifier.padding(horizontal = space.s4),
        )
    } else {
        val colors = LocalMbColors.current
        val type = LocalMbType.current
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = 56.dp)
                .padding(horizontal = space.s4),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            BasicText(name, modifier = Modifier.weight(1f), style = type.bodyStrong.copy(color = colors.fg))
            MbStatusChip(kind = mark.statusKind(), label = words.labelOf(mark))
            if (reg.can.correct) {
                MbButton(
                    text = stringResource(R.string.register_correct_action),
                    onClick = { onCorrect(studentId, current) },
                    variant = MbButtonVariant.Quiet,
                )
            }
        }
    }
}

/** Correction sheet reused by teachers (inside window) and office (any time) (T109, T121). */
@Composable
fun CorrectionSheet(
    vm: RegisterViewModel,
    sessionId: String,
    studentId: String,
    fromMark: String?,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var toMark by remember { mutableStateOf("present") }
    var reason by remember { mutableStateOf("") }
    val words = attendanceWords()

    Column(modifier = modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(stringResource(R.string.register_correct_action))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            MbAttendanceMark.entries.forEach { m ->
                OutlinedButton(onClick = { toMark = m.code }) { Text(words.labelOf(m)) }
            }
        }
        OutlinedTextField(
            value = reason,
            onValueChange = { reason = it },
            label = { Text(stringResource(R.string.register_correct_reason)) },
            modifier = Modifier.fillMaxWidth(),
        )
        Button(
            enabled = reason.trim().length >= 3,
            onClick = {
                scope.launch {
                    if (vm.correct(sessionId, studentId, fromMark, toMark, reason)) onDone()
                }
            },
        ) { Text(stringResource(R.string.register_correct_save)) }
    }
}

@Composable
private fun syncIndicatorLabel(state: SyncIndicatorState): String = when (state) {
    SyncIndicatorState.SAVED_LOCAL -> stringResource(R.string.sync_saved_local)
    SyncIndicatorState.SUBMITTED_LOCAL -> stringResource(R.string.sync_submitted_local)
    SyncIndicatorState.SENDING -> stringResource(R.string.sync_sending)
    SyncIndicatorState.SENT -> stringResource(R.string.register_submitted_toast)
    SyncIndicatorState.FAILED, SyncIndicatorState.NEEDS_SIGN_IN, SyncIndicatorState.NEEDS_DISCARD_CONFIRM -> stringResource(R.string.sync_failed)
}
