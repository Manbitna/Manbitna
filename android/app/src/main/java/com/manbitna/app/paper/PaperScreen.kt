package com.manbitna.app.paper

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.PaperApi
import com.manbitna.app.api.PaperEntry
import com.manbitna.app.api.PaperList
import com.manbitna.app.api.PaperResolved
import com.manbitna.app.api.PaperReview
import com.manbitna.app.api.PaperSheet
import com.manbitna.app.api.ProblemException
import com.manbitna.app.checkin.CameraPreview
import com.manbitna.app.home.printPdf
import com.manbitna.app.reading.AttendancePhotoReviewScreen
import com.manbitna.app.reading.CornerDotsOverlay
import com.manbitna.app.reading.LayoutSpec
import com.manbitna.app.reading.PileQueue
import com.manbitna.app.reading.PileQueueScreen
import com.manbitna.app.reading.PileSentScreen
import com.manbitna.app.reading.Point2D
import com.manbitna.app.reading.QueuedSheetChip
import com.manbitna.app.reading.QueuedSheetReading
import com.manbitna.app.reading.QueuedState
import com.manbitna.app.reading.ReadOutcome
import com.manbitna.app.reading.ReadingRules
import com.manbitna.app.reading.SUPPORTED_MAX_LAYOUT
import com.manbitna.app.reading.SheetReader
import com.manbitna.app.reading.SheetReading
import com.manbitna.app.reading.SteadinessTracker
import com.manbitna.app.schedule.WeekNavigator
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.LocalMbShell
import com.manbitna.app.ui.components.MbAttendanceMark
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRegisterRow
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.components.MbViewTabs
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import java.time.LocalDate
import java.util.UUID

/** A scanned sheet link, as printed on every page (061 FR-045). */
fun isSheetCode(code: String): Boolean = code.contains("/p/")

@Composable
internal fun sheetNumber(number: Int): String = LocalMbDigits.current.format("%04d".format(number))

@Composable
private fun SheetChip(sheet: PaperSheet) {
    val (kind, icon) = when (sheet.chipKind) {
        "missing" -> MbStatusKind.Absent to R.drawable.ic_triangle_alert
        "done" -> MbStatusKind.Present to R.drawable.ic_check
        "with_teacher" -> MbStatusKind.Neutral to R.drawable.ic_printer
        else -> MbStatusKind.Late to R.drawable.ic_clock
    }
    MbStatusChip(kind, sheet.chipLabel, icon = icon)
}

/** What the entrance camera shows when it reads a sheet: its name and one tap to its entry. */
@Composable
fun PaperFoundCard(sheet: PaperSheet, onEnter: () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    MbListCard {
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
            BasicText(stringResource(R.string.paper_sheet) + " " + sheetNumber(sheet.number), style = type.caption.copy(color = colors.fg2))
            BasicText(sheet.name, style = type.bodyStrong.copy(color = colors.fg))
            BasicText("${sheet.teacher} · ${sheet.chipLabel}", style = type.body.copy(color = colors.fg2))
            MbButton(
                sheet.day?.let { stringResource(R.string.paper_enter_day, it) } ?: stringResource(R.string.paper_enter),
                onEnter, Modifier.fillMaxWidth(), size = MbButtonSize.Wide, icon = R.drawable.ic_pencil,
            )
        }
    }
}

/** One call at a time, with the school's refusal shown in its own words. */
internal class Calls(private val scope: CoroutineScope, private val failed: String) {
    var problem by mutableStateOf<String?>(null)
    var busy by mutableStateOf(false)

    fun run(block: suspend () -> Unit) {
        if (busy) return
        busy = true
        scope.launch {
            try {
                problem = null
                block()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (e: ProblemException) {
                problem = e.problem.title.ifBlank { failed }
            } finally {
                busy = false
            }
        }
    }
}

@Composable
internal fun rememberCalls(): Calls {
    val scope = rememberCoroutineScope()
    val failed = stringResource(R.string.paper_error_register)
    return remember { Calls(scope, failed) }
}

/** A title, what scrolls, and the one action held at the foot. */
@Composable
internal fun Page(
    title: String,
    onBack: (() -> Unit)?,
    modifier: Modifier,
    actions: (@Composable () -> Unit)? = null,
    foot: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(title = title, onBack = onBack, actions = actions)
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s3),
            content = content,
        )
        foot?.let { Box(Modifier.fillMaxWidth().background(colors.raised).padding(space.s3)) { it() } }
    }
}

private enum class Step { List, CheckIn, Choices }

/** A page under the list: its header carries no section tabs. */
@Composable
private fun Inner(content: @Composable () -> Unit) =
    CompositionLocalProvider(LocalMbShell provides LocalMbShell.current.copy(tabs = null), content = content)

/**
 * Teachers on paper for the office (061), as the approved mockups draw them: the sheets, the week's print, the
 * pile checked in with the camera, and one day entered. [scanned] is a link the phone's camera read and
 * [opened] a sheet the entrance scanner found; both land on the entry.
 */
@Composable
fun PaperScreen(
    api: PaperApi,
    today: LocalDate,
    modifier: Modifier = Modifier,
    onBack: (() -> Unit)? = null,
    scanned: String? = null,
    opened: String? = null,
    printNow: Boolean = false,
    printTeacher: String? = null,
) {
    var step by rememberSaveable { mutableStateOf(Step.List) }
    var openId by rememberSaveable { mutableStateOf(opened) }
    var view by rememberSaveable { mutableStateOf("waiting") }
    var query by rememberSaveable { mutableStateOf("") }
    var list by remember { mutableStateOf<PaperList?>(null) }
    var printing by rememberSaveable { mutableStateOf(printNow) }
    var reload by remember { mutableIntStateOf(0) }
    val calls = rememberCalls()

    LaunchedEffect(api, scanned) { if (scanned != null) calls.run { openId = api.resolve(scanned).sheet?.id } }
    LaunchedEffect(api, view, reload) { calls.run { list = api.list(view) } }

    openId?.let { id ->
        val close = { openId = null; reload++; Unit }
        BackHandler(onBack = close)
        // A sheet the list has not named yet (scanned) is asked what it is.
        var kind by remember(id) { mutableStateOf(list?.sheets?.firstOrNull { it.id == id }?.kind) }
        LaunchedEffect(id) { if (kind == null) calls.run { kind = api.memo(id).sheet.kind } }
        Inner {
            when (kind) {
                "recitation", "start" -> PaperMemoScreen(api, id, modifier, close)
                "exercises", "term", "availability" -> PaperExtrasScreen(api, id, modifier, close)
                null -> Page(stringResource(R.string.paper_title), close, modifier) { calls.problem?.let { MbBanner(MbBannerKind.Error, it) } }
                else -> PaperEntryScreen(api, id, modifier, close)
            }
        }
        return
    }
    if (step == Step.Choices) {
        val done = { step = Step.List; Unit }
        BackHandler(onBack = done)
        Inner { PaperChoicesScreen(api, modifier, done) }
        return
    }
    if (step == Step.CheckIn) {
        val done = { step = Step.List; reload++; Unit }
        BackHandler(onBack = done)
        Inner { PaperCheckInScreen(api, modifier, done) }
        return
    }

    Page(
        stringResource(R.string.paper_title), onBack, modifier,
        actions = {
            Row {
                MbIconButton(R.drawable.ic_settings, stringResource(R.string.paper_choices_title), { step = Step.Choices })
                MbIconButton(R.drawable.ic_circle_check, stringResource(R.string.paper_check_in), { view = "waiting"; step = Step.CheckIn })
                MbIconButton(R.drawable.ic_printer, stringResource(R.string.paper_print_title), { printing = true })
            }
        },
    ) {
        calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
        val loaded = list ?: return@Page
        val space = LocalMbSpacing.current
        MbListCard {
            MbViewTabs(
                listOf(
                    MbViewTab("waiting", stringResource(R.string.paper_views_waiting), loaded.counts["waiting"]),
                    MbViewTab("not_returned", stringResource(R.string.paper_state_not_returned), loaded.counts["not_returned"]),
                    MbViewTab("unprinted", stringResource(R.string.paper_views_unprinted), loaded.counts["unprinted"]),
                    MbViewTab("entered", stringResource(R.string.paper_state_entered), loaded.counts["entered"]),
                ),
                view,
            ) { view = it }
            Box(Modifier.padding(horizontal = space.s3, vertical = space.s2)) {
                MbSearchField(query, { query = it }, stringResource(R.string.paper_search), showsLabel = false)
            }
            val wanted = query.trim()
            val shown = loaded.sheets.filter { wanted.isEmpty() || it.teacher.contains(wanted) || "%04d".format(it.number).contains(wanted) }
            if (shown.isEmpty()) MbEmptyState(stringResource(R.string.paper_sheets_empty))
            shown.forEachIndexed { i, sheet ->
                MbListRow(
                    sheet.name, secondary = "${sheet.teacher} · ${sheet.whenText}", dataRow = true,
                    showDivider = i < shown.lastIndex, trailing = { SheetChip(sheet) }, onClick = { openId = sheet.id },
                )
            }
        }
    }
    if (printing) list?.let { PaperPrintSheet(api, today, it, only = printTeacher, onDismiss = { printing = false }, onPrinted = { printing = false; reload++ }) }
}

/** The day a print asks for, [weeks] away from [today] (068 FR-010). */
internal fun printDay(today: LocalDate, weeks: Int): String = today.plusWeeks(weeks.toLong()).toString()

/** The week's sheets: which week, whose, what, and how many pages before printing. */
@Composable
private fun PaperPrintSheet(api: PaperApi, today: LocalDate, list: PaperList, only: String?, onDismiss: () -> Unit, onPrinted: () -> Unit) {
    val context = LocalContext.current
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val calls = rememberCalls()
    var week by rememberSaveable { mutableIntStateOf(0) }
    var who by rememberSaveable { mutableStateOf(only.orEmpty()) }
    // The teacher it was opened for is offered even when they work on the app (061 FR-003).
    val onPaper = list.teachers.filter { it.onPaper || it.staffId == only }
    var attendance by rememberSaveable { mutableStateOf(true) }
    var memorise by rememberSaveable { mutableStateOf(false) }
    var exercises by rememberSaveable { mutableStateOf(false) }
    var term by rememberSaveable { mutableStateOf(false) }
    var availability by rememberSaveable { mutableStateOf(false) }
    var pages by remember { mutableStateOf<Int?>(null) }
    var range by remember { mutableStateOf("") }
    val day = printDay(today, week)
    val staff = if (who.isEmpty()) emptyList() else listOf(who)
    val job = stringResource(R.string.paper_title)
    LaunchedEffect(day, who, memorise, exercises, term, availability) {
        pages = null
        calls.run { api.pages(day, staff, memorise, exercises, term, availability).let { pages = it.pages; range = it.range } }
    }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.paper_print_title),
        footer = {
            Row(Modifier.padding(space.s3), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                MbButton(stringResource(R.string.action_cancel), onDismiss, Modifier.weight(1f), MbButtonVariant.Secondary)
                MbButton(
                    pluralStringResource(R.plurals.paper_print_pages, pages ?: 0, pages ?: 0),
                    { calls.run { printPdf(context, job, api.print(day, staff, memorise, exercises, term, availability)); onPrinted() } },
                    Modifier.weight(2f), icon = R.drawable.ic_printer, loading = calls.busy,
                    enabled = attendance && (pages ?: 0) > 0,
                )
            }
        },
    ) {
        Column(Modifier.padding(start = space.s3, end = space.s3, bottom = space.s3), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
            if (onPaper.isEmpty()) MbBanner(MbBannerKind.Info, stringResource(R.string.paper_none_on_paper))
            Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                WeekNavigator(isCurrent = week == 0, onPrevious = { week-- }, onNext = { week++ }, onCurrent = { week = 0 })
                BasicText(range, style = type.small.copy(color = colors.fg2))
            }
            MbSelect(
                listOf(MbOption("", stringResource(R.string.paper_all_teachers, list.teachers.count { it.onPaper }))) + onPaper.map { MbOption(it.staffId, it.name) },
                who, { who = it }, stringResource(R.string.paper_teachers), Modifier.fillMaxWidth(),
            )
            Column {
                MbCheckbox(attendance, { attendance = it }, stringResource(R.string.paper_kind_attendance))
                BasicText(stringResource(R.string.paper_part_attendance_hint), style = type.caption.copy(color = colors.fg2))
                MbCheckbox(memorise, { memorise = it }, stringResource(R.string.paper_print_memorise))
                MbCheckbox(exercises, { exercises = it }, stringResource(R.string.paper_print_exercises))
                MbCheckbox(term, { term = it }, stringResource(R.string.paper_print_term))
                MbCheckbox(availability, { availability = it }, stringResource(R.string.paper_print_availability))
            }
        }
    }
}

private enum class PileStep { Camera, Queue, Review, Sent }

/** «استلام الأوراق»: check in the returned pile, read full pages in one go, and confirm sequentially (060 US5, FR-019, FR-020). */
@Composable
private fun PaperCheckInScreen(api: PaperApi, modifier: Modifier, onDone: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val digits = LocalMbDigits.current
    val calls = rememberCalls()
    var pile by remember { mutableStateOf<List<PaperSheet>>(emptyList()) }
    var last by remember { mutableStateOf<PaperSheet?>(null) }
    var warnings by remember { mutableStateOf<List<String>>(emptyList()) }

    // Strictly in-memory queue and resolved entries; wiped on background/close/done (FR-022, US5.4).
    val pileQueue = remember { PileQueue() }
    val entriesById = remember { mutableMapOf<String, PaperEntry>() }
    val checkedCodes = remember { mutableSetOf<String>() }
    val resolvedByCode = remember { mutableMapOf<String, PaperResolved>() }
    val steadiness = remember { SteadinessTracker() }
    val layoutSpec = remember(context) { runCatching { LayoutSpec.fromAssets(context) }.getOrNull() }
    var queueVersion by remember { mutableIntStateOf(0) }
    var step by remember { mutableStateOf(PileStep.Camera) }
    var activeSheetId by remember { mutableStateOf<String?>(null) }
    var lastSavedSheet by remember { mutableStateOf<PaperSheet?>(null) }
    var rescanSheetId by remember { mutableStateOf<String?>(null) }
    var cornersNorm by remember { mutableStateOf<List<Point2D>>(emptyList()) }
    var lastReadBanner by remember { mutableStateOf<String?>(null) }
    var resolving by remember { mutableStateOf(false) }
    var analyzing by remember { mutableStateOf(false) }
    val pileNextLabel = stringResource(R.string.paper_photo_pile_next)

    fun clearQueue() {
        pileQueue.clear()
        entriesById.clear()
        checkedCodes.clear()
        resolvedByCode.clear()
        steadiness.reset()
        cornersNorm = emptyList()
        lastReadBanner = null
        activeSheetId = null
        lastSavedSheet = null
        rescanSheetId = null
        step = PileStep.Camera
        queueVersion++
    }

    suspend fun load() { pile = api.list().sheets.filter { it.state == "returned" || it.state == "not_returned" } }
    LaunchedEffect(api) { calls.run { load() } }
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) { clearQueue() }

    // Read queueVersion so Compose observes every mutation to the in-memory PileQueue.
    @Suppress("UNUSED_VARIABLE")
    val version = queueVersion

    when (step) {
        PileStep.Queue -> {
            BackHandler { step = PileStep.Camera }
            PileQueueScreen(
                items = pileQueue.queueDisplayItems,
                onSelect = { activeSheetId = it.sheet.id; step = PileStep.Review },
                onStart = { pileQueue.nextUnconfirmed()?.let { activeSheetId = it.sheet.id; step = PileStep.Review } },
                onDone = { clearQueue(); onDone() },
                onBack = { step = PileStep.Camera },
                modifier = modifier,
            )
            return
        }
        PileStep.Review -> {
            val queued = activeSheetId?.let(pileQueue::find)
            val entry = activeSheetId?.let(entriesById::get)
            val reading = queued?.reading
            if (queued != null && entry != null && reading != null) {
                BackHandler { step = PileStep.Queue }
                AttendancePhotoReviewScreen(
                    api = api,
                    entry = entry,
                    reading = reading,
                    onUpdateReading = { updated ->
                        val initialDay = ReadingRules.pickInitialDayIndex(entry.sessions, updated)
                        val pending = ReadingRules.buildDayReview(entry, updated, initialDay, emptyMap())?.remaining ?: 0
                        val handwriting = updated.pages.values.sumOf { it.handwritingCrops.size }
                        pileQueue.updateReading(entry.sheet.id, updated, pending, handwriting)
                        queueVersion++
                    },
                    onRescanUnread = {
                        rescanSheetId = entry.sheet.id
                        step = PileStep.Camera
                        cornersNorm = emptyList()
                        steadiness.reset()
                    },
                    onSaved = {
                        pileQueue.markSaved(entry.sheet.id)
                        entriesById.remove(entry.sheet.id)
                        lastSavedSheet = entry.sheet
                        queueVersion++
                        step = PileStep.Sent
                    },
                    onBack = { step = PileStep.Queue },
                    modifier = modifier,
                )
                return
            }
            step = PileStep.Queue
        }
        PileStep.Sent -> {
            val saved = lastSavedSheet
            if (saved != null) {
                val next = pileQueue.nextUnconfirmed(afterSheetId = saved.id)
                BackHandler { step = PileStep.Queue }
                PileSentScreen(
                    savedSheet = saved,
                    nextItem = next,
                    onNext = {
                        if (next != null) {
                            activeSheetId = next.sheet.id
                            step = PileStep.Review
                        } else {
                            clearQueue()
                            onDone()
                        }
                    },
                    onDone = { clearQueue(); onDone() },
                    modifier = modifier,
                )
                return
            }
            step = PileStep.Queue
        }
        PileStep.Camera -> Unit
    }

    val readableCount = pileQueue.readableItems.size
    Page(
        stringResource(R.string.paper_check_in), { clearQueue(); onDone() }, modifier,
        foot = {
            if (readableCount > 0) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                    MbButton(stringResource(R.string.paper_done), { clearQueue(); onDone() }, Modifier.weight(1f), MbButtonVariant.Secondary, size = MbButtonSize.Wide)
                    MbButton(
                        digits.format(pluralStringResource(R.plurals.paper_photo_pile_confirm_count, readableCount, readableCount)),
                        { step = PileStep.Queue },
                        Modifier.weight(1f),
                        size = MbButtonSize.Wide,
                        icon = R.drawable.ic_clipboard_check,
                    )
                }
            } else {
                MbButton(stringResource(R.string.paper_done), { clearQueue(); onDone() }, Modifier.fillMaxWidth(), size = MbButtonSize.Wide)
            }
        },
    ) {
        calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
        Box(Modifier.fillMaxWidth().height(250.dp).clip(RoundedCornerShape(space.radiusCard)).background(colors.fg)) {
            CameraPreview(
                active = step == PileStep.Camera,
                onCode = { code ->
                    if (isSheetCode(code) && code !in checkedCodes) calls.run {
                        val done = api.checkIn(code = code)
                        checkedCodes.add(code)
                        last = done.sheet
                        warnings = done.warnings
                        lastReadBanner = null
                        if (pileQueue.find(done.sheet.id) == null) {
                            pileQueue.addOrUpdate(QueuedSheetReading(done.sheet, null, 0, 0, QueuedState.Ready))
                            queueVersion++
                        }
                        load()
                    }
                },
                onSheetFrame = if (layoutSpec == null) null else { code, qrCorners, frame ->
                    if (resolving || analyzing || step != PileStep.Camera) return@CameraPreview
                    val cached = resolvedByCode[code]
                    if (cached == null) {
                        resolving = true
                        scope.launch {
                            try {
                                if (code !in checkedCodes) {
                                    val done = runCatching { api.checkIn(code = code) }.getOrNull()
                                    if (done != null) {
                                        checkedCodes.add(code)
                                        last = done.sheet
                                        warnings = done.warnings
                                        lastReadBanner = null
                                        if (pileQueue.find(done.sheet.id) == null) {
                                            pileQueue.addOrUpdate(QueuedSheetReading(done.sheet, null, 0, 0, QueuedState.Ready))
                                            queueVersion++
                                        }
                                        load()
                                    }
                                }
                                val res = runCatching { api.resolve(code, includeEntry = true) }.getOrNull()
                                if (res != null) {
                                    resolvedByCode[code] = res
                                    val s = res.sheet
                                    val e = res.entry
                                    if (s != null && e != null) entriesById[s.id] = e
                                }
                                steadiness.reset()
                            } finally {
                                resolving = false
                            }
                        }
                        return@CameraPreview
                    }
                    val sheet = cached.sheet ?: return@CameraPreview
                    val entry = cached.entry ?: return@CameraPreview
                    if (sheet.kind != "attendance" || sheet.layout > SUPPORTED_MAX_LAYOUT || sheet.state == "replaced") return@CameraPreview
                    val pageNo = cached.page ?: 1
                    val existing = pileQueue.find(sheet.id)?.reading
                    val isRescan = rescanSheetId == sheet.id
                    if (!isRescan && existing?.pages?.containsKey(pageNo) == true) return@CameraPreview

                    analyzing = true
                    val started = System.currentTimeMillis()
                    val pageOffset = (pageNo - 1) * entry.pageSize
                    val totalPrinted = if (entry.printedStudents.isNotEmpty()) entry.printedStudents.size else entry.students.size
                    val pagePupils = (totalPrinted - pageOffset).coerceIn(1, entry.pageSize)
                    val outcome = SheetReader.readAttendance(
                        frame = frame, qrCorners = qrCorners, spec = layoutSpec,
                        dayCount = entry.sessions.size.coerceIn(1, 7),
                        pupilCount = pagePupils,
                        pageNumber = pageNo,
                        printedStudents = entry.printedStudents,
                        sessionIds = entry.sessions.map { it.id },
                    )
                    val elapsed = System.currentTimeMillis() - started
                    ContextCompat.getMainExecutor(context).execute {
                        analyzing = false
                        when (outcome) {
                            is ReadOutcome.Failure -> cornersNorm = emptyList()
                            is ReadOutcome.Success -> {
                                cornersNorm = outcome.cornersNormalized
                                val steady = steadiness.isSteady(outcome.cornersNormalized.map { Point2D(it.x * 640.0, it.y * 640.0) }, elapsed)
                                if (!steady || outcome.page.exceedsDoubtCutoff) return@execute
                                val priorPage = existing?.pages?.get(pageNo)
                                val nextPage = if (isRescan && priorPage != null) ReadingRules.mergeRescan(priorPage, outcome.page) else outcome.page
                                val updatedReading = (existing ?: SheetReading(
                                    sheetId = sheet.id, number = sheet.number, kind = sheet.kind,
                                    layout = sheet.layout, totalPages = sheet.pages, pages = emptyMap(),
                                    createdAtMs = System.currentTimeMillis(),
                                )).let { it.copy(pages = it.pages + (pageNo to nextPage)) }
                                val initialDay = ReadingRules.pickInitialDayIndex(entry.sessions, updatedReading)
                                val pending = ReadingRules.buildDayReview(entry, updatedReading, initialDay, emptyMap())?.remaining ?: 0
                                val handwriting = updatedReading.pages.values.sumOf { it.handwritingCrops.size }
                                pileQueue.addOrUpdate(
                                    QueuedSheetReading(sheet, updatedReading, pending, handwriting, pileQueue.stateFor(pending, handwriting)),
                                )
                                last = sheet
                                lastReadBanner = pileNextLabel
                                queueVersion++
                                if (isRescan) {
                                    rescanSheetId = null
                                    activeSheetId = sheet.id
                                    step = PileStep.Review
                                }
                            }
                        }
                    }
                },
                onProblem = {},
            )
            if (cornersNorm.isNotEmpty()) CornerDotsOverlay(cornersNorm)
            val statusText = lastReadBanner ?: last?.let { stringResource(R.string.paper_scanned_back, it.name) }
            statusText?.let { text ->
                Row(
                    Modifier.align(Alignment.BottomCenter).padding(space.s3),
                    horizontalArrangement = Arrangement.spacedBy(space.s1), verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(painterResource(R.drawable.ic_circle_check), contentDescription = null, tint = colors.onMain, modifier = Modifier.size(18.dp))
                    BasicText(text, style = type.caption.copy(color = colors.onMain))
                }
            }
        }
        warnings.forEach { MbBanner(MbBannerKind.Warning, it) }
        val back = pile.count { it.state == "returned" }
        MbListCard {
            Row(
                Modifier.fillMaxWidth().padding(space.s4),
                horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically,
            ) {
                BasicText(stringResource(R.string.paper_returned_count, back.toString(), pile.size.toString()), style = type.bodyStrong.copy(color = colors.fg))
                last?.let { sheet ->
                    BasicText(
                        stringResource(R.string.paper_undo_last),
                        Modifier.clickable {
                            calls.run {
                                api.undoReturn(sheet.id)
                                pileQueue.remove(sheet.id)
                                entriesById.remove(sheet.id)
                                resolvedByCode.entries.removeAll { it.value.sheet?.id == sheet.id }
                                checkedCodes.clear()
                                last = null
                                lastReadBanner = null
                                warnings = emptyList()
                                queueVersion++
                                load()
                            }
                        },
                        style = type.body.copy(color = colors.mainText),
                    )
                }
            }
            pile.sortedBy { it.state == "returned" }.forEachIndexed { i, sheet ->
                val queued = pileQueue.find(sheet.id)
                MbListRow(
                    sheet.name, secondary = sheet.teacher, dataRow = true, showDivider = i < pile.lastIndex,
                    trailing = {
                        when {
                            queued != null && (queued.reading != null || queued.state == QueuedState.Saved) -> QueuedSheetChip(queued)
                            sheet.state == "returned" -> MbStatusChip(MbStatusKind.Present, stringResource(R.string.paper_chip_back))
                            else -> MbStatusChip(MbStatusKind.Absent, stringResource(R.string.paper_state_not_returned), icon = R.drawable.ic_triangle_alert)
                        }
                    },
                )
            }
        }
    }
}

private val MARKS = mapOf("absent" to MbAttendanceMark.Absent, "late" to MbAttendanceMark.Late, "excused" to MbAttendanceMark.Excused)

/** One day of a sheet: the week's days, the register the app already has, then a review before sending. */
@Composable
private fun PaperEntryScreen(api: PaperApi, sheetId: String, modifier: Modifier, onBack: () -> Unit) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val calls = rememberCalls()
    var entry by remember { mutableStateOf<PaperEntry?>(null) }
    var picked by rememberSaveable { mutableStateOf<String?>(null) }
    var review by remember { mutableStateOf<PaperReview?>(null) }
    var taken by remember { mutableStateOf(false) }
    var reload by remember { mutableIntStateOf(0) }
    val marks = remember { mutableStateMapOf<String, String>() }
    // The same id on a second send, so a lost answer cannot record the day twice.
    var batch by rememberSaveable { mutableStateOf(UUID.randomUUID().toString()) }

    LaunchedEffect(api, sheetId, reload) {
        calls.run {
            val loaded = api.entry(sheetId)
            entry = loaded
            if (picked == null) picked = (loaded.sessions.firstOrNull { it.landing } ?: loaded.sessions.firstOrNull { it.state == "open" })?.id
        }
    }

    val loaded = entry
    val session = loaded?.sessions?.firstOrNull { it.id == picked }
    val open = session?.state == "open"
    Page(
        loaded?.sheet?.name ?: stringResource(R.string.paper_title), onBack, modifier,
        foot = if (!open) null else {
            {
                MbButton(
                    stringResource(R.string.paper_review_send),
                    // The preview writes nothing; the teacher's last row is confirmed on the review itself.
                    { calls.run { taken = false; review = api.attendance(sheetId, batch, session!!.id, taken = true, preview = true, marks = marks.toMap()) } },
                    Modifier.fillMaxWidth(), size = MbButtonSize.Wide, icon = R.drawable.ic_clipboard_check, loading = calls.busy,
                )
            }
        },
    ) {
        calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
        if (loaded == null) return@Page
        Row(horizontalArrangement = Arrangement.spacedBy(space.s1), verticalAlignment = Alignment.CenterVertically) {
            Icon(painterResource(R.drawable.ic_file_text), contentDescription = null, tint = colors.fg2, modifier = Modifier.size(16.dp))
            BasicText(
                stringResource(R.string.paper_sheet) + " ${sheetNumber(loaded.sheet.number)} · ${loaded.sheet.teacher}",
                style = type.caption.copy(color = colors.fg2),
            )
        }
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(space.s1)) {
            loaded.sessions.forEach { s ->
                Row(
                    Modifier
                        .clip(RoundedCornerShape(space.radiusControl))
                        .background(if (s.id == picked) colors.mainTint else colors.bg)
                        .clickable { picked = s.id; marks.clear(); batch = UUID.randomUUID().toString() }
                        .alpha(if (s.state == "upcoming" || s.state == "cancelled") 0.5f else 1f)
                        .padding(horizontal = space.s2, vertical = space.s3),
                    horizontalArrangement = Arrangement.spacedBy(space.s1), verticalAlignment = Alignment.CenterVertically,
                ) {
                    BasicText(s.day, style = type.caption.copy(color = if (s.id == picked) colors.mainText else colors.fg2))
                    if (s.state == "sent") Icon(painterResource(R.drawable.ic_check), contentDescription = null, tint = colors.fg2, modifier = Modifier.size(14.dp))
                }
            }
        }
        when (session?.state) {
            "sent" -> MbBanner(MbBannerKind.Success, stringResource(R.string.paper_day_sent))
            "cancelled" -> MbBanner(MbBannerKind.Info, stringResource(R.string.paper_error_cancelled))
            "upcoming" -> MbBanner(MbBannerKind.Info, stringResource(R.string.paper_error_upcoming))
        }
        if (open) MbListCard {
            val roster = loaded.students.filter { it.id in session!!.students }
            roster.forEachIndexed { i, pupil ->
                MbRegisterRow(
                    pupil.name, MARKS[marks[pupil.id]] ?: MbAttendanceMark.Present,
                    { mark ->
                        val key = MARKS.entries.firstOrNull { it.value == mark }?.key
                        if (key == null) marks.remove(pupil.id) else marks[pupil.id] = key
                    },
                    Modifier.padding(horizontal = space.s4).padding(bottom = space.s3),
                    showDivider = i < roster.lastIndex,
                )
            }
        }
    }
    review?.let { r ->
        MbBottomSheet(
            onDismiss = { review = null },
            title = stringResource(R.string.paper_review),
            footer = {
                Box(Modifier.padding(space.s3)) {
                    MbButton(
                        stringResource(R.string.paper_confirm),
                        {
                            calls.run {
                                api.attendance(sheetId, batch, session!!.id, taken, preview = false, marks = marks.toMap())
                                review = null; marks.clear(); picked = null; batch = UUID.randomUUID().toString(); reload++
                            }
                        },
                        Modifier.fillMaxWidth(), size = MbButtonSize.Wide, enabled = taken, loading = calls.busy,
                    )
                }
            },
        ) {
            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
                BasicText(stringResource(R.string.paper_review_counts, r.present.toString(), r.exceptions.toString()), style = type.bodyStrong.copy(color = colors.fg))
                MbBanner(MbBannerKind.Info, stringResource(if (r.alerts) R.string.paper_review_alerts else R.string.paper_review_quiet))
                MbCheckbox(taken, { taken = it }, stringResource(R.string.paper_taken))
            }
        }
    }
}
