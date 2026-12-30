package com.manbitna.app.attendance

import com.manbitna.app.ui.timeRange
import com.manbitna.app.followup.LocalRows
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataPhase
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.checkin.ScanContext
import com.manbitna.app.checkin.lateScan
import com.manbitna.app.checkin.lateContext
import java.time.ZonedDateTime
import com.manbitna.app.checkin.CheckInScreen
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.behaviour.BehaviourComposeCache
import com.manbitna.app.behaviour.BehaviourComposeSheet
import com.manbitna.app.behaviour.ComposePupil
import com.manbitna.app.behaviour.NoteDelivery
import com.manbitna.app.behaviour.behaviourProblemText
import com.manbitna.app.behaviour.problem
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.components.MbAttendanceMark
import com.manbitna.app.ui.components.MbAttendanceWords
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandChip
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbBandTitle
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbHeaderBand
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbRegisterProgress
import com.manbitna.app.ui.components.MbRegisterRow
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTaskScaffold
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.attendanceWords
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.components.pullUp
import com.manbitna.app.ui.components.statusKind
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.joinNamesWithAnd
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.OffsetDateTime
import java.time.ZoneId

/** How far the progress card rides up into the header band (reference: 34 px). */
private val PROGRESS_OVERLAP = 34.dp

/** Teacher "My registers" tab (feature 004 US3 T109; restyled for 012 T034/T049). */
@Composable
internal fun MyRegistersScreen(
    vm: RegisterViewModel,
    source: QueueSource,
    /** The school's date and time. */
    now: () -> LocalDateTime,
    onOpenRegister: (String) -> Unit,
    modifier: Modifier = Modifier,
    monthNames: String? = null,
    onBack: (() -> Unit)? = null,
) {
    var attempt by rememberKept("my-registers-attempt") { mutableStateOf(0) }
    val today = now().toLocalDate()
    var loaded by rememberKept("my-registers", vm, today) { mutableStateOf<Boolean?>(null) }
    val answered by SyncEngine.answered.collectAsState()
    LoadEffect("my-registers", vm, today, attempt, answered, failed = { loaded == false }) { loaded = vm.loadMine(now()) }
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    // The local model, so the list also works offline (004): the views and rows are drawn from it, as on the web.
    // What to do and what is coming, the oldest first; what is over, the newest first.
    val shown = remember(vm.myRegisters) {
        val byTime = vm.myRegisters.sortedBy { it.session.sessionDate + it.session.startTime }.groupBy { it.listView }
        listOf("todo", "upcoming", "closed", "sent").associateWith { view ->
            byTime[view].orEmpty().let { if (view == "closed" || view == "sent") it.reversed() else it }
        }
    }
    val closedNote = stringResource(R.string.register_closed_short)
    val title = stringResource(R.string.register_my_title)
    // No answer yet, and nothing kept on this phone: no counts (028 FR-039).
    val known = loaded == true || vm.myRegisters.isNotEmpty()
    Column(modifier.background(LocalMbColors.current.bg)) {
        MbTopBar(title = title, onBack = onBack)
        LocalRows(
            source, "/registers/mine/print", title, stringResource(R.string.register_empty),
            rows = shown.getValue(state.view?.takeIf { it in shown } ?: "todo").map { item ->
                val day = runCatching { LocalDate.parse(item.session.sessionDate) }.getOrNull()
                MbDataRow(
                    id = item.session.id,
                    title = item.session.group.label,
                    second = listOfNotNull(
                        closedNote.takeIf { item.listView == "closed" },
                        timeRange(item.session.startTime, item.session.endTime, digits),
                        stringResource(R.string.cover_badge).takeIf { item.cover },
                        // Where the marks stand when they wait on this phone.
                        vm.localStates[item.session.id]?.let { registerSyncLabel(it, submitted = false, receivedAt = null, hasReceipt = false) },
                    ).joinToString(" · "),
                    chip = if (item.listView == "closed") null else MbDataChip(registerStatusKind(item.status), registerStatusLabel(item.status)),
                    day = day?.let { formatDayDate(it, language, monthNames, digits) } ?: stringResource(R.string.android_register_date_unavailable),
                )
            },
            modifier = Modifier.weight(1f),
            phase = when (loaded) {
                null -> MbDataPhase.Loading
                false -> MbDataPhase.Failed
                true -> MbDataPhase.Ready
            },
            onRetry = { attempt++ },
            views = listOf(
                "todo" to R.string.register_view_todo,
                "upcoming" to R.string.register_view_upcoming,
                "closed" to R.string.register_view_closed,
                "sent" to R.string.register_view_sent,
            ).map { (key, label) -> MbViewTab(key, stringResource(label), shown.getValue(key).size.takeIf { known }) },
            state = state,
            onState = { state = it },
            onOpen = onOpenRegister,
        )
    }
}

/** One register waiting for the teacher: group, time, state chip; opens the register. */
@Composable
fun RegisterDueCard(
    item: MyRegisterItemDto,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
    dateLabel: String? = null,
    /** Where its marks stand on this phone, when some wait there. */
    state: SyncIndicatorState? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val scopeWord = stringResource(if (item.scope == "day") R.string.register_scope_daily else R.string.register_scope_session)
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
            BasicText(item.session.group.label, style = type.bodyStrong.copy(color = colors.fg))
            dateLabel?.let { BasicText(it, style = type.small.copy(color = colors.fg2)) }
            BasicText(
                // A dated row already says which day it is: "daily register" is only said when no date is shown (022 FR-011).
                (if (dateLabel != null && item.scope == "day") "" else "$scopeWord · ") +
                    timeRange(item.session.startTime, item.session.endTime, LocalMbDigits.current),
                style = type.small.copy(color = colors.fg2),
            )
            state?.let { registerSyncLabel(it, submitted = false, receivedAt = null, hasReceipt = false) }?.let {
                BasicText(it, style = type.small.copy(color = colors.fg2))
            }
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
 *
 * 015 FR-024/FR-025: the three delivery states (saved on this phone, received as a draft, submitted)
 * read differently, and every refusal has its own recovery text: the pupils still to mark by name,
 * an expired sign-in, a role that ended, a register submitted elsewhere, a lost connection.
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
    timezone: String? = null,
    /** Describes a lesson of a later day, which has no register to open yet (028 M04). */
    loadUpcoming: (suspend () -> UpcomingLesson?)? = null,
    onOpenStudent: ((String) -> Unit)? = null,
    /** `/me/scan-capabilities` allows scanning inside a register (028 T028). */
    scanAllowed: Boolean = true,
    /** 038 FR-052: cancel the lesson, or call the guardians and restore it once cancelled. */
    sessionActions: (@Composable (String) -> Unit)? = null,
    /** 038 FR-052: the same behind the «⋮» of an open register's header. */
    sessionMenu: (@Composable (String) -> Unit)? = null,
    /** 039: the edit action of an extra session that has not started (T058). */
    extraActions: (@Composable (com.manbitna.app.api.SessionView) -> Unit)? = null,
    // 040 behaviour notes: the «ملاحظة» button on each row; null for roles that do not write notes.
    behaviour: BehaviourNotesApi? = null,
    /** 044: the pupil Spotlight opened this register for, shown with "absent" suggested; nothing is recorded on open (FR-014). */
    highlight: String? = null,
    /** 046: the office's print of the register; set for the office, which reads a sent register as a list. */
    officePrint: (suspend (org.json.JSONObject) -> ByteArray)? = null,
    onHistory: ((String) -> Unit)? = null,
) {
    val scope = rememberCoroutineScope()
    val digits = LocalMbDigits.current
    // Opened again only after a change sent from the app (a correction, say), not when a child page closes (028 FR-036).
    LoadEffect("register", vm, sessionId) { if (!vm.open(sessionId)) markFailed() }
    // The background job may have delivered this register, or been refused, while it is on screen.
    val answered by SyncEngine.answered.collectAsState()
    LaunchedEffect(vm, answered) { vm.onAnswered() }
    val reg = vm.register?.takeIf { it.session.id == sessionId }
    var upcoming by rememberKept("upcoming", sessionId) { mutableStateOf<UpcomingLesson?>(null) }
    var upcomingFailed by rememberKept("upcoming-failed", sessionId) { mutableStateOf(false) }
    val early = reg == null && vm.problem?.code == "session_in_future"
    LoadEffect("upcoming", sessionId, early, failed = { upcomingFailed }) {
        if (early) {
            upcoming = try {
                loadUpcoming?.invoke()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                null
            }
            upcomingFailed = upcoming == null
        }
    }
    // A lesson not started yet is not an error: keep the skeleton while its pupils load, and show the refusal only if they cannot.
    val waitingForUpcoming = early && loadUpcoming != null && !upcomingFailed
    if (reg == null) {
        upcoming?.takeIf { early }?.let {
            UpcomingLessonContent(it, language, monthNames, onBack, modifier, onOpenStudent, sessionActions, extraActions)
            return
        }
        RegisterLoading(
            problem = vm.problem?.takeUnless { waitingForUpcoming }?.let { problemText(it) },
            onRetry = { scope.launch { vm.open(sessionId) } },
            onBack = onBack,
            modifier = modifier,
            // The school refused this register and marks made on this phone cannot be sent any more.
            unsendable = vm.syncState == SyncIndicatorState.NEEDS_DISCARD_CONFIRM && vm.unsentMarks > 0,
            onDiscard = { scope.launch { vm.discardUnsent() } },
            actions = sessionActions?.takeIf { vm.problem?.code == "session_cancelled" }?.let { { it(sessionId) } },
        )
        return
    }
    // Keep rows steady while marking. Rebuild both sections when the school makes the roster read-only.
    val rosterIds = remember(reg.roster) { reg.roster.map { it.studentId } }
    val (order, unmarkedAtOpen) = remember(reg.session.id, rosterIds, reg.can.write) {
        val marks = if (reg.can.write) vm.marks else reg.roster.associate { it.studentId to it.mark }
        val ordered = registerOrder(reg.roster, marks).map { it.studentId }
        ordered to ordered.count { marks[it] == null }
    }
    val date = runCatching { LocalDate.parse(reg.session.sessionDate) }.getOrNull()
    val names = remember(reg.roster) { reg.roster.associate { it.studentId to it.name } }
    val receivedAt = vm.lastReceivedAt?.let { clockOf(it, timezone, digits) }

    var showScanner by rememberSaveable(sessionId) { mutableStateOf(false) }
    val canScanCards = scanAllowed && reg.canScanCards && reg.can.write && vm.savedCopyAtMs == null
    if (showScanner && canScanCards) {
        val scanner = remember(vm, sessionId) { vm.cardScanner(sessionId) }
        val zone = remember(timezone) { timezone?.let { runCatching { ZoneId.of(it) }.getOrNull() } ?: ZoneId.systemDefault() }
        val late = lateScan(reg.session.sessionDate, reg.session.endTime, reg.arrivalAlertUntil, ZonedDateTime.now(zone), zone)
        CheckInScreen(
            scanner,
            onBack = { showScanner = false; scope.launch { vm.open(sessionId) } },
            modifier = modifier,
            context = ScanContext(
                group = reg.session.group.label,
                whenText = listOfNotNull(
                    date?.let { formatDayDate(it, language, monthNames, digits) },
                    timeRange(reg.session.startTime, reg.session.endTime, digits),
                ).joinToString(" · "),
                room = reg.session.room?.name,
                late = if (late.late) lateContext(reg.session.endTime, late.noAlert) else null,
            ),
        )
        return
    }

    if (officePrint != null && !reg.can.write) {
        val banners = registerBanners(vm, reg, names, onRetry = { scope.launch { vm.retrySend() } }, onDiscard = { scope.launch { vm.discardUnsent() } }, onCorrect = { onCorrectPupil(it, null) })
        RegisterOfficeList(
            reg = reg,
            title = listOfNotNull(reg.session.group.label, date?.let { formatDayDate(it, language, monthNames, digits) }).joinToString(" · "),
            onBack = onBack,
            print = officePrint,
            modifier = modifier,
            onCorrect = onCorrectPupil.takeIf { reg.can.correct },
            onOpenStudent = onOpenStudent,
            onHistory = onHistory,
            banner = if (banners.isEmpty()) null else ({
                banners.forEach { RegisterBannerView(it, Modifier.padding(top = LocalMbSpacing.current.s2)) }
            }),
        )
        return
    }

    // 040 behaviour notes: the compose sheet over the register; closing it keeps the register as it was (FR-002, FR-003).
    var notePupil by rememberSaveable(sessionId) { mutableStateOf<String?>(null) }
    val noteApi = behaviour?.takeIf { reg.can.write }
    val androidContext = androidx.compose.ui.platform.LocalContext.current
    // The school's count per pupil for this lesson (FR-002), read again whenever a note leaves this phone;
    // offline, the phone's own count of what it sent and holds.
    var schoolCounts by remember(sessionId) { mutableStateOf<Map<String, Int>?>(null) }
    val waitingNotes = vm.queuedNotes.filter { it.state != com.manbitna.app.attendance.local.BatchState.BLOCKED }
    val noteCount: (String) -> Int = { id -> schoolCounts?.let { (it[id] ?: 0) + waitingNotes.count { n -> n.studentId == id } } ?: vm.noteCount(id) }
    var countsVersion by remember(sessionId) { mutableStateOf(0) }
    if (noteApi != null) {
        LaunchedEffect(noteApi, reg.session.id, vm.savedCopyAtMs == null) {
            if (vm.savedCopyAtMs == null) BehaviourComposeCache.prefetch(noteApi, reg.roster.map { it.studentId })
        }
        LaunchedEffect(noteApi, reg.session.id, waitingNotes.size, countsVersion) {
            schoolCounts = try {
                noteApi.lessonCounts(reg.session.id)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                null // no answer: the phone's own count stands in
            }
        }
        notePupil?.let { id ->
            val sentText = stringResource(R.string.behaviour_compose_sent)
            val queuedText = stringResource(R.string.behaviour_compose_queued)
            BehaviourComposeSheet(
                api = noteApi,
                pupils = listOf(ComposePupil(id, names[id].orEmpty())),
                onDismiss = { notePupil = null },
                send = { notes -> vm.sendBehaviourNotes(notes) { noteApi.send(it) } },
                onDone = { result ->
                    notePupil = null
                    countsVersion++
                    when (result) {
                        NoteDelivery.Sent -> android.widget.Toast.makeText(androidContext, sentText, android.widget.Toast.LENGTH_SHORT).show()
                        NoteDelivery.Queued -> android.widget.Toast.makeText(androidContext, queuedText, android.widget.Toast.LENGTH_LONG).show()
                        else -> Unit // a kept refusal shows as a banner on the register
                    }
                },
                groupId = reg.session.group.id,
                sessionRef = reg.session.id,
                timezone = timezone,
            )
        }
    }
    val noteBanners = vm.queuedNotes.filter { it.state == com.manbitna.app.attendance.local.BatchState.BLOCKED }.map { note ->
        RegisterBanner(
            MbBannerKind.Warning,
            "${names[note.studentId].orEmpty()} · " + stringResource(R.string.behaviour_compose_refused, behaviourProblemText(note.problem())),
            stringResource(R.string.offline_ended_role_discard),
            { scope.launch { vm.discardBehaviourNote(note.clientNoteId) } },
        )
    }

    RegisterContent(
        onNote = if (noteApi != null) ({ notePupil = it }) else null, // 040 behaviour notes
        noteCount = noteCount,
        bandActions = {
            if (canScanCards) MbBandButton(R.drawable.ic_camera, stringResource(R.string.check_in_scan), { showScanner = true })
            if (vm.savedCopyAtMs == null) sessionMenu?.invoke(sessionId)
        },
        reg = reg,
        marks = vm.marks,
        order = order,
        unmarkedAtOpen = unmarkedAtOpen,
        dateLabel = date?.let { formatDayDate(it, language, monthNames, digits) } ?: reg.session.sessionDate,
        // Nothing sent yet: the bar shows progress instead of a sync state.
        syncLabel = registerSyncLabel(vm.syncState, reg.status == "submitted", receivedAt, vm.lastReceivedAt != null),
        problem = null,
        canUndo = vm.undoIds.isNotEmpty(),
        onBack = onBack,
        onMark = { id, code -> scope.launch { vm.setMark(id, code) } },
        onMarkRest = { scope.launch { vm.markRemainingPresent() } },
        onUndo = { scope.launch { vm.undoMarkRemaining() } },
        // A sent register comes back from the server read-only, with its corrections window.
        onSubmit = { scope.launch { if (vm.submit()) vm.open(sessionId) } },
        onCorrect = onCorrectPupil,
        modifier = modifier,
        banners = registerBanners(vm, reg, names, onRetry = { scope.launch { vm.retrySend() } }, onDiscard = { scope.launch { vm.discardUnsent() } }, onCorrect = { onCorrectPupil(it, null) }) + noteBanners,
        needsMark = vm.missingStudentIds.toSet(),
        highlight = highlight?.takeIf { it in names },
        suggestion = spotlightSuggestion(reg, vm.marks, highlight),
    )
}

/**
 * 044 FR-014: what the register says under the pupil Spotlight named. An open register asks for the mark and says
 * that nothing is recorded yet; a pupil already absent is said so; a submitted register points to the correction.
 * Once another mark is chosen the suggestion is gone.
 */
@Composable
internal fun spotlightSuggestion(reg: RegisterViewDto, marks: Map<String, String?>, highlight: String?): String? {
    val pupil = reg.roster.firstOrNull { it.studentId == highlight } ?: return null
    val mark = if (reg.can.write) marks[pupil.studentId] else pupil.mark
    val name = isolate(pupil.name)
    return when {
        !reg.can.write -> stringResource(R.string.spotlight_register_submitted).takeIf { reg.status == "submitted" }
        mark == null -> stringResource(R.string.spotlight_register_suggest, name) + " " + stringResource(R.string.spotlight_register_suggest_hint)
        mark == MbAttendanceMark.Absent.code -> stringResource(R.string.spotlight_register_already, name)
        else -> null
    }
}

/**
 * The [LazyColumn] index of a pupil's row in [RegisterContent]: the band and the progress card, then the optional
 * problem, the banners, and each section with its heading. Null when the pupil is not listed.
 */
internal fun registerRowIndex(
    studentId: String,
    firstSection: List<String>,
    secondSection: List<String>,
    problem: Boolean,
    banners: Int,
): Int? {
    val top = 2 + (if (problem) 1 else 0) + banners
    val first = firstSection.indexOf(studentId)
    if (first >= 0) return top + 1 + first
    val second = secondSection.indexOf(studentId)
    if (second < 0) return null
    return top + (if (firstSection.isEmpty()) 0 else 1 + firstSection.size) + 1 + second
}

/** "14:30" for a server timestamp, in the school's time zone (the phone's when none is given). */
internal fun clockOf(timestamp: String, timezone: String?, digits: MbDigits): String? {
    val zone = timezone?.let { runCatching { ZoneId.of(it) }.getOrNull() } ?: ZoneId.systemDefault()
    val moment = runCatching { OffsetDateTime.parse(timestamp).atZoneSameInstant(zone) }.getOrNull() ?: return null
    return digits.format("%02d:%02d".format(moment.hour, moment.minute))
}

/** A message above the pupils, with an optional action that resolves it. */
data class RegisterBanner(
    val kind: MbBannerKind,
    val text: String,
    val actionLabel: String? = null,
    val onAction: (() -> Unit)? = null,
    /** Lines under the text: what differs, each with what opens it when the person may (004 FR-030). */
    val lines: List<Pair<String, (() -> Unit)?>> = emptyList(),
)

/** One banner; with [RegisterBanner.lines], one card that holds them, so many differences are still one notice. */
@Composable
internal fun RegisterBannerView(banner: RegisterBanner, modifier: Modifier = Modifier) {
    if (banner.lines.isEmpty()) {
        MbBanner(kind = banner.kind, text = banner.text, actionLabel = banner.actionLabel, onAction = banner.onAction, modifier = modifier)
        return
    }
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxWidth().mbCard().padding(vertical = space.s3)) {
        BasicText(banner.text, Modifier.padding(horizontal = space.s4), style = type.small.copy(color = colors.fg))
        Column(Modifier.heightIn(max = 240.dp).verticalScroll(rememberScrollState())) {
            banner.lines.forEach { (text, open) ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .then(if (open != null) Modifier.clickable(role = Role.Button, onClickLabel = stringResource(R.string.register_correct_action), onClick = open) else Modifier)
                        .defaultMinSize(minHeight = space.touchTarget)
                        .padding(horizontal = space.s4, vertical = space.s2),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    BasicText(text, Modifier.weight(1f), style = type.body.copy(color = colors.fg))
                    if (open != null) Icon(painterResource(R.drawable.ic_chevron_right), contentDescription = null, tint = colors.fg2, modifier = Modifier.size(MbTokens.Size.iconSm))
                }
            }
        }
        banner.onAction?.let { MbButton(banner.actionLabel.orEmpty(), it, Modifier.padding(horizontal = space.s2), variant = MbButtonVariant.Quiet) }
    }
}

/**
 * The banners for the view model's delivery and refusal states (015 FR-024, FR-025). Each state
 * has its own text and, where there is one, its own recovery: named pupils to mark, sign in again,
 * discard what can no longer be sent, try again after a lost connection. Raw codes never show.
 */
@Composable
internal fun registerBanners(
    vm: RegisterViewModel,
    reg: RegisterViewDto,
    names: Map<String, String>,
    onRetry: () -> Unit,
    onDiscard: () -> Unit,
    /** Opens the correction of one pupil, with this phone's mark chosen (004 FR-030). */
    onCorrect: (studentId: String) -> Unit = {},
): List<RegisterBanner> = buildList {
    val problem = vm.problem
    val words = attendanceWords().copy(
        present = reg.labels.present, absent = reg.labels.absent, late = reg.labels.late, excused = reg.labels.excused,
    )
    if (vm.savedCopyAtMs != null) add(RegisterBanner(MbBannerKind.Info, stringResource(R.string.offline_banner)))
    if (vm.missingStudentIds.isNotEmpty()) {
        val missing = joinNamesWithAnd(vm.missingStudentIds.mapNotNull { names[it] })
        add(RegisterBanner(MbBannerKind.Error, stringResource(R.string.android_register_missing, missing)))
    } else if (problem?.code == "roster_incomplete") {
        add(RegisterBanner(MbBannerKind.Error, stringResource(R.string.problem_roster_incomplete)))
    }
    when {
        vm.syncState == SyncIndicatorState.NEEDS_SIGN_IN -> add(RegisterBanner(MbBannerKind.Warning, stringResource(R.string.register_sync_auth)))
        vm.syncState == SyncIndicatorState.NEEDS_DISCARD_CONFIRM -> add(
            RegisterBanner(
                MbBannerKind.Error,
                stringResource(R.string.android_register_role_ended),
                stringResource(R.string.register_discard_pending),
                onDiscard,
            ),
        )
        vm.syncState == SyncIndicatorState.FAILED -> add(
            RegisterBanner(MbBannerKind.Warning, stringResource(R.string.sync_failed), stringResource(R.string.sync_retry), onRetry),
        )
    }
    if (vm.staleUnsent) add(RegisterBanner(MbBannerKind.Warning, stringResource(R.string.register_stale_unsent), stringResource(R.string.register_discard_pending), onDiscard))
    // A register sent elsewhere (FR-030): either nothing differs, or what differs and the ways out.
    if (vm.proposedCorrections.isNotEmpty()) {
        val lead = stringResource(if (reg.can.correct) R.string.register_submitted_elsewhere_banner else R.string.register_proposed_ask_office)
        val lines = vm.proposedCorrections.mapNotNull { p ->
            val school = reg.roster.firstOrNull { it.studentId == p.studentId } ?: return@mapNotNull null
            val text = stringResource(
                R.string.register_differs, isolate(school.name),
                words.labelOf(MbAttendanceMark.fromCode(school.mark)), words.labelOf(MbAttendanceMark.fromCode(p.proposedMark)),
            )
            text to { onCorrect(p.studentId) }.takeIf { reg.can.correct && p.proposedMark != null }
        }
        add(RegisterBanner(MbBannerKind.Info, lead, stringResource(R.string.register_discard_pending), onDiscard, lines))
    } else if (problem?.code == "register_submitted") {
        add(RegisterBanner(MbBannerKind.Success, stringResource(R.string.register_already_matching)))
    }
    if (vm.conflicts.isNotEmpty()) {
        val kept = joinNamesWithAnd(vm.conflicts.mapNotNull { names[it.studentId] }.map { isolate(it) })
        add(RegisterBanner(MbBannerKind.Warning, stringResource(R.string.register_conflict_names, kept)))
    }
    if (reg.closed) add(RegisterBanner(MbBannerKind.Info, stringResource(R.string.register_closed_note)))
    // Any other refusal: the school's own sentence, or the translated transport/service message.
    val handled = setOf("roster_incomplete", "register_submitted", "unauthenticated")
    if (problem != null && problem.code !in handled && vm.syncState != SyncIndicatorState.NEEDS_DISCARD_CONFIRM) {
        add(RegisterBanner(MbBannerKind.Error, problemText(problem)))
    }
}

/**
 * What the sticky bar says about delivery. The three states are told apart (015 FR-024): marks
 * saved on this phone, marks the school received while the register is still open, and a final
 * register the school accepted. "Submitted" is never said for a draft.
 */
@Composable
internal fun registerSyncLabel(state: SyncIndicatorState, submitted: Boolean, receivedAt: String?, hasReceipt: Boolean): String? = when (state) {
    SyncIndicatorState.SAVED_LOCAL -> stringResource(R.string.sync_saved_local)
    SyncIndicatorState.SUBMITTED_LOCAL -> stringResource(R.string.sync_submitted_local)
    SyncIndicatorState.SENDING -> stringResource(R.string.sync_sending)
    SyncIndicatorState.SENT -> when {
        submitted && receivedAt != null -> stringResource(R.string.register_final_received_at, receivedAt)
        submitted -> stringResource(R.string.register_status_submitted)
        hasReceipt && receivedAt != null -> stringResource(R.string.register_draft_received_at, receivedAt)
        hasReceipt -> stringResource(R.string.register_draft_received)
        // Nothing sent yet: the bar shows progress instead of a delivery state.
        else -> null
    }
    SyncIndicatorState.FAILED -> stringResource(R.string.sync_failed)
    SyncIndicatorState.NEEDS_SIGN_IN -> stringResource(R.string.register_sync_auth)
    SyncIndicatorState.NEEDS_DISCARD_CONFIRM -> stringResource(R.string.android_register_role_ended)
}

/**
 * Task frame while the register loads, or with the reason it could not open. When the school
 * refused the register and marks made on this phone can no longer be sent (the role ended), the
 * way out is here too: those marks are shown as unsendable with the action to delete them.
 */
@Composable
private fun RegisterLoading(
    problem: String?,
    onRetry: () -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    unsendable: Boolean = false,
    onDiscard: () -> Unit = {},
    actions: (@Composable () -> Unit)? = null,
) {
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbHeaderBand {
            Row(verticalAlignment = Alignment.CenterVertically) {
                MbBandButton(R.drawable.ic_arrow_left, stringResource(R.string.action_back), onClick = onBack)
                MbBandTitle(stringResource(R.string.register_scope_session), Modifier.padding(horizontal = space.s3))
            }
        }
        if (unsendable) {
            MbBanner(
                kind = MbBannerKind.Error,
                text = stringResource(R.string.android_register_role_ended),
                actionLabel = stringResource(R.string.register_discard_pending),
                onAction = onDiscard,
                modifier = Modifier.padding(space.s4),
            )
        } else if (problem != null) {
            MbBanner(
                kind = MbBannerKind.Error,
                text = problem,
                actionLabel = stringResource(R.string.sync_retry),
                onAction = onRetry,
                modifier = Modifier.padding(space.s4),
            )
        } else {
            MbSkeleton(rows = 4, modifier = Modifier.padding(space.s4))
        }
        actions?.invoke()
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
    banners: List<RegisterBanner> = emptyList(),
    needsMark: Set<String> = emptySet(),
    /** The header's icon buttons: scan a card, and «⋮». */
    bandActions: @Composable RowScope.() -> Unit = {},
    // 040 behaviour notes: opens the compose sheet for a pupil; null hides the row button.
    onNote: ((String) -> Unit)? = null,
    noteCount: (String) -> Int = { 0 },
    /** 044: the pupil to scroll to and mark, with "absent" suggested and [suggestion] said under the row (FR-014). */
    highlight: String? = null,
    suggestion: String? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val listState = rememberLazyListState()
    val firstSection = order.take(unmarkedAtOpen)
    val secondSection = order.drop(unmarkedAtOpen)
    // Scrolls once per opening: coming back to the register after a rotation keeps the person's own position.
    var scrolled by rememberSaveable(reg.session.id, highlight) { mutableStateOf(false) }
    LaunchedEffect(reg.session.id, highlight) {
        if (highlight == null || scrolled) return@LaunchedEffect
        registerRowIndex(highlight, firstSection, secondSection, problem != null, banners.size)?.let {
            // One item above, so the row is not under the band's edge and the banner stays close.
            listState.scrollToItem((it - 1).coerceAtLeast(0))
        }
        scrolled = true
    }
    // At large text the sticky bar stacks its words over a full-width button, so nothing is squeezed
    // into a letter-per-line column and the action stays reachable (015 FR-034).
    val largeText = LocalDensity.current.fontScale >= LARGE_TEXT
    val words = MbAttendanceWords(
        present = reg.labels.present,
        absent = reg.labels.absent,
        late = reg.labels.late,
        excused = reg.labels.excused,
        unmarked = attendanceWords().unmarked,
    )
    val byId = remember(reg.roster) { reg.roster.associateBy { it.studentId } }
    val counts = registerCounts(reg.roster, marks)
    val remainingLabel = if (counts.unmarked > 0) stringResource(R.string.register_remaining, digits.format(counts.unmarked)) else stringResource(R.string.register_all_marked)
    val markedOfTotal = stringResource(R.string.register_marked_of_total, digits.format(counts.marked), digits.format(counts.total))

    MbTaskScaffold(
        title = reg.session.group.label,
        overline = stringResource(R.string.register_overline, dateLabel),
        onBack = onBack,
        backLabel = stringResource(R.string.action_back),
        modifier = modifier,
        bandBottomPadding = PROGRESS_OVERLAP + space.s3,
        listState = listState,
        bandActions = bandActions,
        bandExtras = {
            FlowRow(
                modifier = Modifier.padding(top = space.s3),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                // 039 FR-017: «حصة إضافية» with its plus, and the type, on the register of an extra session.
                reg.session.extraSession?.let { MbBandChip(listOf(stringResource(R.string.extra_mark), it.type).filter(String::isNotBlank).joinToString(" · "), R.drawable.ic_plus) }
                reg.session.room?.let { MbBandChip(it.name, R.drawable.ic_school) }
                MbBandChip(timeRange(reg.session.startTime, reg.session.endTime, digits), R.drawable.ic_clock)
                if (reg.scope == "day") MbBandChip(stringResource(R.string.register_scope_daily), R.drawable.ic_calendar)
            }
        },
        actionBar = {
            // What is left, how far along, and the one action that moves on (028 FR-026): mark the rest present
            // while any are blank, send once none are. Undo sits beside it.
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                Box(Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(space.radiusPill)).background(colors.line)) {
                    val done = if (counts.total > 0) counts.marked.toFloat() / counts.total else 0f
                    Box(Modifier.fillMaxWidth(done).height(6.dp).background(colors.main))
                }
                Column {
                    BasicText(remainingLabel, style = type.bodyStrong.copy(color = colors.fg), maxLines = if (largeText) 3 else 1)
                    syncLabel?.let { BasicText(it, style = type.caption.copy(color = colors.fg2), maxLines = if (largeText) 6 else 2, overflow = TextOverflow.Ellipsis) }
                }
                // Only announced pupils left: nothing to fill, so sending says who still needs a mark (059 FR-008).
                val markRest = reg.can.write && reg.roster.any { !it.announced && marks[it.studentId] == null }
                val undo = reg.can.write && canUndo
                if (markRest || undo || reg.can.submit) Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                    if (undo) MbButton(stringResource(R.string.register_undo), onUndo, variant = MbButtonVariant.Quiet, icon = R.drawable.ic_undo_2)
                    if (markRest) {
                        MbButton(stringResource(R.string.register_mark_remaining), onMarkRest, Modifier.weight(1f), size = MbButtonSize.Wide, icon = R.drawable.ic_check)
                    } else if (reg.can.submit) {
                        MbButton(stringResource(R.string.register_submit), onSubmit, Modifier.weight(1f), size = MbButtonSize.Wide, icon = R.drawable.ic_send)
                    }
                }
            }
        },
    ) {
        item(key = "progress") {
            MbRegisterProgress(
                counts = counts,
                markedOfTotal = markedOfTotal,
                remaining = null, // said once, above the action (028 FR-026)
                words = words,
                modifier = Modifier.padding(horizontal = space.s4).pullUp(PROGRESS_OVERLAP),
            )
        }
        problem?.let { text ->
            item(key = "problem") {
                MbBanner(kind = MbBannerKind.Error, text = text, modifier = Modifier.padding(start = space.s4, end = space.s4, top = space.s3))
            }
        }
        itemsIndexed(banners, key = { index, banner -> "banner-$index-${banner.text.hashCode()}" }) { _, banner ->
            RegisterBannerView(banner, Modifier.padding(start = space.s4, end = space.s4, top = space.s3))
        }
        if (firstSection.isNotEmpty()) {
            item(key = "head-unmarked") {
                SectionHead(
                    title = stringResource(if (counts.unmarked == firstSection.size) R.string.register_section_unmarked else R.string.students_list_label),
                    count = counts.unmarked.takeIf { it == firstSection.size },
                )
            }
            items(firstSection, key = { "u-$it" }) { id ->
                val pupil = byId.getValue(id)
                PupilRow(
                    pupil.name, id, marks[id], reg, words, onMark, onCorrect,
                    last = id == firstSection.last(), needsMark = id in needsMark,
                    scanned = pupil.source?.startsWith("check_in_") == true && marks[id] == pupil.mark,
                    flags = pupilFlags(pupil),
                    onNote = onNote?.let { { it(id) } }, noteCount = noteCount(id), // 040 behaviour notes
                    highlighted = id == highlight,
                    suggestion = suggestion?.takeIf { id == highlight },
                )
            }
        }
        if (secondSection.isNotEmpty()) {
            item(key = "head-marked") {
                SectionHead(title = stringResource(R.string.register_section_marked), count = secondSection.size) {
                    BasicText(stringResource(R.string.register_section_marked_hint), style = type.caption.copy(color = colors.fg2))
                }
            }
            items(secondSection, key = { "m-$it" }) { id ->
                val pupil = byId.getValue(id)
                PupilRow(
                    pupil.name, id, marks[id], reg, words, onMark, onCorrect,
                    last = id == secondSection.last(), needsMark = id in needsMark, corrected = pupil.corrected,
                    scanned = pupil.source?.startsWith("check_in_") == true && marks[id] == pupil.mark,
                    flags = pupilFlags(pupil),
                    onNote = onNote?.let { { it(id) } }, noteCount = noteCount(id), // 040 behaviour notes
                    highlighted = id == highlight,
                    suggestion = suggestion?.takeIf { id == highlight },
                )
            }
        }
        item(key = "end") { Spacer(Modifier.height(space.s6)) }
    }
}

/** At or above this font scale the register stacks its actions instead of squeezing them (FR-034). */
private const val LARGE_TEXT = 1.3f

/** A register section's heading with its count and a hint, which wraps below when the two do not fit on one line. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SectionHead(title: String, count: Int?, trailing: @Composable () -> Unit = {}) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    FlowRow(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = space.s4, end = space.s4, top = space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s2),
        horizontalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
            BasicText(title, modifier = Modifier.semantics { heading() }, style = type.heading.copy(color = colors.fg))
            count?.let {
                Box(
                    Modifier
                        .clip(RoundedCornerShape(space.radiusPill))
                        .background(colors.line)
                        .padding(horizontal = 9.dp, vertical = 2.dp),
                ) { BasicText(isolate(digits.format(it)), style = type.caption.copy(color = colors.fg2)) }
            }
        }
        trailing()
    }
}

/** What the school knows beside the mark, none of which marks the pupil: on an activity (047), announced absent (059). */
@Composable
private fun pupilFlags(pupil: RosterEntryDto): List<String> = listOfNotNull(
    if (pupil.activity) stringResource(R.string.activities_register_mark) else null,
    if (pupil.announced) stringResource(R.string.absence_notice_register_mark) else null,
)

@OptIn(ExperimentalLayoutApi::class)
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
    needsMark: Boolean = false,
    corrected: Boolean = false,
    scanned: Boolean = false,
    flags: List<String> = emptyList(), // [pupilFlags]
    onNote: (() -> Unit)? = null, // 040 behaviour notes
    noteCount: Int = 0,
    highlighted: Boolean = false,
    suggestion: String? = null,
) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val mark = MbAttendanceMark.fromCode(current)
    // 044: the row Spotlight opened the register for takes the school tint, as a selected list row does.
    val rowBackground = if (highlighted) Modifier.background(colors.mainTint) else Modifier
    if (reg.can.write) {
        Column(rowBackground) {
            // A tap on the selected mark keeps it: clearing a mark is not a register action (004).
            // Above the name: below the row's divider it would read as the next pupil's.
            if (flags.isNotEmpty()) {
                BasicText(
                    flags.joinToString(" · "),
                    modifier = Modifier.padding(start = space.s4, end = space.s4, top = space.s2),
                    style = type.caption.copy(color = colors.fg2),
                )
            }
            MbRegisterRow(
                studentName = name,
                mark = mark,
                onMark = { m -> if (m != null) onMark(studentId, m.code) },
                words = words,
                showDivider = !last,
                modifier = Modifier.padding(horizontal = space.s4),
                onNote = onNote, // 040 behaviour notes
                noteCount = noteCount,
                suggested = MbAttendanceMark.Absent.takeIf { highlighted },
            )
            if (scanned) {
                BasicText(
                    stringResource(R.string.register_scanned_flag),
                    modifier = Modifier.padding(horizontal = space.s4),
                    style = type.caption.copy(color = colors.fg2),
                )
            }
            // The school still needs this pupil's mark before it takes the register (015 FR-025).
            if (needsMark && mark == null) {
                BasicText(
                    stringResource(R.string.android_register_needs_mark),
                    modifier = Modifier.padding(horizontal = space.s4),
                    style = type.small.copy(color = colors.absent, fontWeight = FontWeight(600)),
                )
            }
            suggestion?.let { SuggestionLine(it) }
        }
    } else Column(rowBackground) {
        FlowRow(
            modifier = Modifier
                .fillMaxWidth()
                // The row itself opens the correction (DESIGN.md «Lists»).
                .then(if (reg.can.correct) Modifier.clickable(role = Role.Button, onClickLabel = stringResource(R.string.register_correct_action)) { onCorrect(studentId, current) } else Modifier)
                .defaultMinSize(minHeight = 56.dp)
                .padding(horizontal = space.s4, vertical = space.s2),
            verticalArrangement = Arrangement.spacedBy(space.s2),
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            BasicText(name, modifier = Modifier.weight(1f).align(Alignment.CenterVertically), style = type.bodyStrong.copy(color = colors.fg))
            MbStatusChip(kind = mark.statusKind(), label = words.labelOf(mark), modifier = Modifier.align(Alignment.CenterVertically))
            flags.forEach { MbStatusChip(kind = MbStatusKind.Neutral, label = it, modifier = Modifier.align(Alignment.CenterVertically)) }
            if (scanned) {
                MbStatusChip(kind = MbStatusKind.Neutral, label = stringResource(R.string.register_scanned_flag))
            }
            if (corrected) {
                MbStatusChip(kind = MbStatusKind.Neutral, label = stringResource(R.string.register_corrected_flag), modifier = Modifier.align(Alignment.CenterVertically))
            }
            if (reg.can.correct) {
                Icon(
                    painterResource(R.drawable.ic_chevron_right), contentDescription = null, tint = colors.fg2,
                    modifier = Modifier.size(MbTokens.Size.iconSm).align(Alignment.CenterVertically),
                )
            }
        }
        suggestion?.let { SuggestionLine(it) }
    }
}

/** 044: Spotlight's words under the highlighted row, read out when they change (FR-003, FR-014). */
@Composable
private fun SuggestionLine(text: String) {
    val space = LocalMbSpacing.current
    BasicText(
        text,
        modifier = Modifier
            .padding(start = space.s4, end = space.s4, bottom = space.s2)
            .semantics { liveRegion = LiveRegionMode.Polite },
        style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg),
    )
}

/**
 * Correction of one pupil's mark (004 T109, T121; 015 FR-036). It names the pupil and the mark
 * the school has, starts with no replacement chosen (the pupil is never marked present by
 * opening and confirming), needs a different mark and a reason, and shows a refusal beside the
 * button: a mark someone else changed, a closed window, a lost connection. Success returns to
 * the register, where the pupil's row shows the new mark with its "corrected" flag.
 */
@Composable
fun CorrectionSheet(
    vm: RegisterViewModel,
    sessionId: String,
    studentId: String,
    fromMark: String? = null,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val words = attendanceWords()
    // The reason may name the child or the circumstances: kept for this screen's life, not in the OS bundle.
    var reason by rememberScreenDraft("correction-reason-$sessionId-$studentId") { mutableStateOf("") }
    var toMark by rememberSaveable(sessionId, studentId) { mutableStateOf<String?>(null) }
    var tried by rememberSaveable(sessionId, studentId) { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }

    // After a recreation the register may not be loaded yet; the pupil and mark come from it.
    LaunchedEffect(sessionId) { if (vm.register?.session?.id != sessionId) vm.open(sessionId) }
    val register = vm.register?.takeIf { it.session.id == sessionId }
    val entry = register?.roster?.firstOrNull { it.studentId == studentId }
    if (register == null || entry == null) {
        Column(modifier.fillMaxWidth().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            val problem = vm.problem
            if (problem != null) {
                MbBanner(
                    kind = MbBannerKind.Error,
                    text = problemText(problem),
                    actionLabel = stringResource(R.string.sync_retry),
                    onAction = { scope.launch { vm.open(sessionId) } },
                )
            } else if (register != null) {
                MbBanner(kind = MbBannerKind.Error, text = stringResource(R.string.android_school_work_unavailable))
            } else {
                MbSkeleton(rows = 3)
            }
        }
        return
    }

    val from = fromMark ?: vm.marks[studentId] ?: entry.mark
    val fromWord = words.labelOf(MbAttendanceMark.fromCode(from))
    // Only who may excuse an absence is offered it (FR-029).
    val choices = MbAttendanceMark.entries.filter {
        it.code != from && !(it == MbAttendanceMark.Excused && from == MbAttendanceMark.Absent.code && !register.can.excuse)
    }
    // A mark this phone could not send is chosen already (FR-030); the reason is still asked for.
    val proposed = vm.proposedCorrections.firstOrNull { it.studentId == studentId }?.proposedMark
    val chosen = (toMark ?: proposed)?.takeIf { code -> choices.any { it.code == code } }
    val reasonOk = reason.trim().length >= 3
    val problem = vm.problem
    // A refusal for this correction, in words, beside the action.
    val refusal = problem?.let { correctionProblemText(it, words) }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        // Who and what is being corrected: the pupil's whole name and the mark on record.
        Column(
            Modifier.fillMaxWidth().mbCard().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            BasicText(entry.name, modifier = Modifier.semantics { heading() }, style = type.heading.copy(color = colors.fg))
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                BasicText(stringResource(R.string.register_correct_current), style = type.small.copy(color = colors.fg2))
                MbStatusChip(kind = MbAttendanceMark.fromCode(from).statusKind(), label = fromWord)
            }
        }
        MbRadioGroup(
            options = choices.map { MbOption(it.code, words.labelOf(it)) },
            selectedId = chosen,
            onSelect = { toMark = it },
            legend = stringResource(R.string.register_correct_replacement),
        )
        if (tried && chosen == null) {
            MbFieldMessage(text = stringResource(R.string.register_correct_choose), isError = true)
        }
        MbTextArea(
            value = reason,
            onValueChange = { reason = it },
            label = stringResource(R.string.register_correct_reason),
            required = true,
            error = stringResource(R.string.android_correction_reason_required).takeIf { tried && !reasonOk },
        )
        refusal?.let { MbBanner(kind = MbBannerKind.Error, text = it) }
        MbButton(
            text = stringResource(R.string.register_correct_save),
            size = MbButtonSize.Wide,
            loading = saving,
            onClick = {
                tried = true
                val replacement = chosen
                if (replacement == null || !reasonOk) return@MbButton
                saving = true
                scope.launch {
                    val saved = vm.correct(sessionId, studentId, from, replacement, reason)
                    if (saved && vm.problem == null) {
                        // Read the register back so the row shows the correction the school recorded.
                        vm.open(sessionId)
                        onDone()
                    }
                    saving = false
                }
            },
        )
    }
}

/** The words for a refused correction; the school's `current_mark` is named when it came with the refusal. */
@Composable
internal fun correctionProblemText(problem: ApiProblem, words: MbAttendanceWords): String = when {
    problem.code == "mark_changed" -> {
        val current = problem.errors["current_mark"]?.let { words.labelOf(MbAttendanceMark.fromCode(it)) }
        val base = stringResource(R.string.problem_mark_changed)
        if (current != null) "$base ${stringResource(R.string.register_correct_current)}: $current" else base
    }
    problem.code == "excuse_not_permitted" -> stringResource(R.string.register_excuse_refused, words.absent, words.excused)
    problem.code == "correction_window_closed" || problem.status == 423 -> stringResource(R.string.problem_correction_window_closed)
    problem.code == "register_not_submitted" -> stringResource(R.string.problem_register_not_submitted)
    problem.code == "reason_required" && problem.title.isBlank() -> stringResource(R.string.android_correction_reason_required)
    else -> problemText(problem)
}
