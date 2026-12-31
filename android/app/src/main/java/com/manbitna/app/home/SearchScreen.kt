package com.manbitna.app.home

import com.manbitna.app.behaviour.NoteDelivery
import androidx.activity.compose.BackHandler
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.rememberScrollableState
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.OfficeApi
import com.manbitna.app.api.SpotlightAnswer
import com.manbitna.app.api.SpotlightRow
import com.manbitna.app.api.Target
import com.manbitna.app.behaviour.BehaviourComposeSheet
import com.manbitna.app.behaviour.ComposePupil
import com.manbitna.app.behaviour.onlineSend
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import com.manbitna.app.conversations.openFor
import kotlinx.coroutines.ensureActive
import java.time.Instant
import java.time.OffsetDateTime

/** The characters before records are asked for; tasks and pages answer from the first one (044 FR-004). */
private const val MIN_CHARS = 2
private const val RECORD_DEBOUNCE_MS = 300L
private const val TASK_DEBOUNCE_MS = 80L

/** The screen a Spotlight target opens, or null when this app has none. */
internal fun spotlightRoute(target: Target): SchoolRoute? {
    val id = target.id
    val date = target.query["date"]
    return when (target.screen) {
        "page" -> pageRoute(target.query["page"])
        // Stage 2: the pupil to highlight and the suggested mark ride along; nothing is marked on open (FR-014).
        "register" -> id?.let { SchoolRoute(SchoolPage.Register, it, prefill = target.query) }
        "student_attendance" -> id?.let { SchoolRoute(SchoolPage.PupilAttendance, it) }
        "student_guardians" -> id?.let { SchoolRoute(SchoolPage.StudentRecord, it) }
        "family_progress", "student_progress" -> id?.let { SchoolRoute(SchoolPage.StudentProgress, it) }
        "family_attendance" -> SchoolRoute(SchoolPage.FamilyAttendance, id)
        "family_week" -> SchoolRoute(SchoolPage.FamilyWeek, id, date = date)
        "student_timetable" -> id?.let { SchoolRoute(SchoolPage.SubjectWeek, it, "student", date) }
        // A teacher's timetable on a typed date: the week holding it, that day selected (FR-013).
        "staff_member" -> if (date != null) id?.let { SchoolRoute(SchoolPage.SubjectWeek, it, "teacher", date) } else routeFor(target)
        "session_change" -> id?.let { SchoolRoute(SchoolPage.Changes, it, date = date) }
        "session_cancellation" -> id?.let { SchoolRoute(SchoolPage.SessionCancellation, it, date = date) }
        "cover_options" -> id?.let { session -> target.query["absence"]?.let { SchoolRoute(SchoolPage.CoverOptions, session, it, date) } }
        "report_absence" -> target.query["staff"]?.let { SchoolRoute(SchoolPage.ReportTeacherAbsence, it, date = date, prefill = target.query) }
        "payment_new" -> id?.let { SchoolRoute(SchoolPage.RecordPayment, it, prefill = target.query) }
        "compose" -> SchoolRoute(SchoolPage.Inbox, com.manbitna.app.inbox.COMPOSE_ID, prefill = target.query)
        "child" -> id?.let { SchoolRoute(SchoolPage.ChildProfile, it) }
        "presence_compose" -> id?.let { SchoolRoute(SchoolPage.PresenceCompose, it) }
        "presence_group" -> id?.let { SchoolRoute(SchoolPage.PresenceGroup, it) }
        // 064: the office's day, on the group or teacher named; a new lesson also opens its form.
        "new_lesson", "office_week" -> SchoolRoute(SchoolPage.Week, date = date, prefill = target.query)
        "extra_session_form" -> SchoolRoute(SchoolPage.ExtraSessionForm, relatedId = id)
        "payers" -> SchoolRoute(SchoolPage.Tuition)
        "statement" -> SchoolRoute(SchoolPage.Statement)
        "enquiry" -> SchoolRoute(SchoolPage.Enquiry, id)
        "paper_print" -> SchoolRoute(SchoolPage.Paper, prefill = mapOf("print" to "1"))
        "paper_sheets" -> SchoolRoute(SchoolPage.Paper)
        else -> routeFor(target)
    }
}

/** The app page behind a navigation id of the server (`nav.rs`). */
private fun pageRoute(id: String?): SchoolRoute? =
    // 051: a section of the calendar is named by the page id.
    calendarSection(id)?.let { SchoolRoute(SchoolPage.Calendar, relatedId = it) } ?: when (id) {
    "inbox" -> SchoolPage.Inbox
    "profile" -> SchoolPage.OwnStudentProfile
    "today" -> SchoolPage.Today
    "timetable", "group-week" -> SchoolPage.Timetables
    "groups", "my-groups" -> SchoolPage.Groups
    "notification-center" -> SchoolPage.NotificationCenter
    "conversations" -> SchoolPage.Conversations
    "suggestions" -> SchoolPage.Suggestions
    "behaviour-notes" -> SchoolPage.BehaviourNotes
    "my-behaviour-notes" -> SchoolPage.MyBehaviourNotes
    "calendar" -> SchoolPage.Calendar
    "late-registers" -> SchoolPage.Outstanding
    "children-timetable" -> SchoolPage.FamilyWeek
    "students" -> SchoolPage.Students
    "staff" -> SchoolPage.Staff
    "my-record" -> SchoolPage.OwnStaff
    "people" -> SchoolPage.PeopleAdmin
    "employees" -> SchoolPage.Employees
    "inventory" -> SchoolPage.Inventory
    "activities" -> SchoolPage.Activities
    "tuition" -> SchoolPage.Tuition
    "pay" -> SchoolPage.Statement
    "settings" -> SchoolPage.Settings
    "admin" -> SchoolPage.Admin
    "changes" -> SchoolPage.Timetables
    "guardians" -> SchoolPage.Guardians
    "absent" -> SchoolPage.AbsentPupils
    "cover" -> SchoolPage.CoverDesk
    "release" -> SchoolPage.ReleaseQueue
    "sheets" -> SchoolPage.Paper
    "registers" -> SchoolPage.Registers
    "my-absences" -> SchoolPage.MyAbsences
    "my-week" -> SchoolPage.Week
    "campuses" -> SchoolPage.Campuses
    "grants" -> SchoolPage.Grants
    "support" -> SchoolPage.Support
    "audit" -> SchoolPage.Audit
    "attendance-settings" -> SchoolPage.AttendanceSettings
    "attendance" -> SchoolPage.FamilyAttendance
    "inbox-settings" -> SchoolPage.Inbox
    else -> null
}?.let { SchoolRoute(it, relatedId = com.manbitna.app.inbox.INBOX_SETTINGS.takeIf { _ -> id == "inbox-settings" }) }

private fun calendarSection(id: String?): String? = when (id) {
    "years", "programmes", "rooms" -> id
    "closures" -> "exceptions"
    else -> null
}

/** `my-week` is the teacher's and the family's week; `sessions` the office's lesson search. */
private fun pageRoute(target: Target, role: String): SchoolRoute? = when (target.query["page"]) {
    "my-week" -> SchoolRoute(if (role == "teacher") SchoolPage.Week else SchoolPage.FamilyWeek)
    "sessions" -> SchoolRoute(SchoolPage.Today)
    else -> spotlightRoute(target)
}

@DrawableRes
private fun rowIcon(name: String): Int = when (name) {
    "user-plus" -> R.drawable.ic_user_plus
    "clipboard-check" -> R.drawable.ic_clipboard_check
    "pencil" -> R.drawable.ic_pencil
    "wallet" -> R.drawable.ic_wallet
    "receipt" -> R.drawable.ic_receipt
    "book-open" -> R.drawable.ic_book_open
    "calendar" -> R.drawable.ic_calendar
    "calendar-days" -> R.drawable.ic_calendar_days
    "bell" -> R.drawable.ic_bell
    "phone" -> R.drawable.ic_phone
    "users" -> R.drawable.ic_users
    "user" -> R.drawable.ic_user
    "graduation-cap" -> R.drawable.ic_graduation_cap
    "clock" -> R.drawable.ic_clock
    "file-text" -> R.drawable.ic_file_text
    "printer" -> R.drawable.ic_printer
    "sun" -> R.drawable.ic_sun
    "inbox" -> R.drawable.ic_inbox
    else -> R.drawable.ic_search
}

/** An answer read before the school's midnight it names is asked again before a row opens (FR-013). */
internal fun spotlightStale(validUntil: String?, now: Instant = Instant.now()): Boolean =
    validUntil?.let { runCatching { OffsetDateTime.parse(it).toInstant() }.getOrNull() }?.let { !now.isBefore(it) } ?: false

/** What is being looked at: typed words, a task waiting for its target, or one record's tasks. */
private data class Step(val q: String = "", val task: String? = null, val record: String? = null, val all: Boolean = false, val acting: String? = null)

/** A row of another role, opened once the app has switched to it (FR-023). */
internal data class SpotlightHandoff(val membershipId: String, val target: Target)

/** The screen a row's target opens for [role], if the role may open it. */
internal fun spotlightOpen(target: Target, role: String, allows: (SchoolPage) -> Boolean): SchoolRoute? =
    pageRoute(target, role)?.takeIf { allows(it.page) }

/**
 * The answer without the rows that lead nowhere here (044 FR-053): a page this app has no screen for, or one
 * [role] may not open. A row of another role is judged by that role's app shell, so it only needs a screen.
 */
internal fun SpotlightAnswer.openable(role: String, allows: (SchoolPage) -> Boolean): SpotlightAnswer {
    val kept = rows.filter { row ->
        val target = row.target
        target?.screen != "page" || (if (row.membershipId != null) spotlightRoute(target) else spotlightOpen(target, role, allows)) != null
    }
    return copy(rows = kept, total = total - (rows.size - kept.size))
}

/** Up to three of the best hit's own actions, drawn under it (FR-011). */
internal fun quickActions(best: SpotlightRow?, rows: List<SpotlightRow>): List<SpotlightRow> {
    val subject = best?.takeIf { it.task == null }?.subject ?: return emptyList()
    return rows.filter { it.id != best.id && it.task != null && it.subject == subject && it.membershipId == best.membershipId }.take(3)
}

private val PULL_TO_CLOSE = 90.dp

/**
 * Spotlight (044): one field over records, tasks and pages. The server matches, ranks and checks access;
 * a row only opens a page or a form, it never saves or sends (FR-014).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SearchScreen(
    office: OfficeApi,
    role: String,
    allows: (SchoolPage) -> Boolean,
    onOpen: (SchoolRoute) -> Unit,
    modifier: Modifier = Modifier,
    behaviour: BehaviourNotesApi? = null,
    timezone: String? = null,
    onClose: () -> Unit = {},
    onOpenAs: (SpotlightHandoff) -> Unit = {},
    /** The note form a switch of role was made for. */
    resume: Target? = null,
    onResumed: () -> Unit = {},
) {
    val space = LocalMbSpacing.current
    var query by rememberSaveable { mutableStateOf("") }
    var task by rememberSaveable { mutableStateOf<String?>(null) }
    var record by rememberSaveable { mutableStateOf<String?>(null) }
    var all by rememberSaveable { mutableStateOf(false) }
    var attempt by remember { mutableStateOf(0) }
    var kept by rememberKept("spotlight") { mutableStateOf<Pair<Step, SpotlightAnswer>?>(null) }
    var failure by rememberKept("spotlight-failure") { mutableStateOf<Throwable?>(null) }
    var loading by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<ComposePupil?>(null) }
    var stale by remember { mutableStateOf(false) }
    var acting by rememberSaveable { mutableStateOf<String?>(null) }
    // The task or record chosen, shown as a removable choice by the field (FR-011).
    var choice by rememberSaveable { mutableStateOf<String?>(null) }
    val step = Step(query.trim(), task, record, all, acting)
    // Opening search is explicit, so the field takes the keyboard (FR-002).
    val field = remember { FocusRequester() }
    LaunchedEffect(Unit) { field.requestFocus() }

    LoadEffect("spotlight", step, attempt, failed = { failure != null }) {
        if (step.q.isNotEmpty()) delay(if (step.q.length >= MIN_CHARS) RECORD_DEBOUNCE_MS else TASK_DEBOUNCE_MS)
        loading = true
        try {
            val answer = office.spotlight(step.q, step.task, step.record, step.all, step.acting)
            currentCoroutineContext().ensureActive()
            kept = step to answer
            failure = null
            stale = false
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
        loading = false
    }

    // Back and the chosen chip unwind one step at a time: all results, the record or task chosen, then the words (FR-002).
    fun unwind() {
        when {
            all -> all = false
            task != null || record != null -> {
                if (task != null) task = null else record = null
                choice = null
                acting = null
            }
            query.isNotEmpty() -> query = ""
            else -> onClose()
        }
    }
    BackHandler(all || task != null || record != null || query.isNotEmpty()) { unwind() }

    fun compose(target: Target, name: String): Boolean {
        val id = target.id
        if (target.screen != "behaviour_compose" || behaviour == null || id == null) return false
        note = ComposePupil(id, name)
        return true
    }
    LaunchedEffect(resume) {
        if (resume != null && compose(resume, "")) onResumed()
    }

    val writer = com.manbitna.app.conversations.LocalWriter.current
    val writeScope = androidx.compose.runtime.rememberCoroutineScope()

    fun browse(row: SpotlightRow) {
        record = row.record
        choice = row.title
        acting = row.membershipId
        task = null
        query = ""
    }

    fun choose(row: SpotlightRow) {
        if (row.needs != null) {
            task = row.task
            choice = row.title
            acting = row.membershipId
            query = ""
            return
        }
        val target = row.target ?: return
        if (spotlightStale(kept?.second?.validUntil)) {
            stale = true
            attempt++
            return
        }
        val person = target.id
        if (target.screen.startsWith("write_") && writer != null && person != null) {
            writeScope.launch { runCatching { writer.openFor(person, target.screen.removePrefix("write_")) } }
            return
        }
        row.membershipId?.let { return onOpenAs(SpotlightHandoff(it, target)) }
        if (compose(target, row.subtitle.orEmpty().substringBefore(" · "))) return
        spotlightOpen(target, role, allows)?.let(onOpen)
    }

    val focus = LocalFocusManager.current
    // Away when the field lost focus, or when Back hid it and left the field focused.
    var fieldFocused by remember { mutableStateOf(false) }
    val keyboardUp by rememberUpdatedState(fieldFocused && WindowInsets.isImeVisible)
    val threshold = with(LocalDensity.current) { PULL_TO_CLOSE.toPx() }
    // A drag puts the keyboard away once; with it already away, a pull down at the top closes (FR-002, FR-003).
    val drag = remember(focus) {
        object : NestedScrollConnection {
            var mayClose = false
            var pulled = 0f
            var started = false

            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (source == NestedScrollSource.UserInput && !started) {
                    started = true
                    mayClose = !keyboardUp
                    pulled = 0f
                    focus.clearFocus()
                }
                return Offset.Zero
            }

            override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
                if (source == NestedScrollSource.UserInput && available.y > 0) pulled += available.y
                return Offset.Zero
            }

            override suspend fun onPreFling(available: Velocity): Velocity {
                if (mayClose && pulled > threshold) onClose()
                started = false
                return Velocity.Zero
            }
        }
    }

    Column(modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
        // While the next answer loads the last one stays; a settled screen never shows an older one (FR-004).
        val answer = kept?.takeIf { it.first == step || loading }?.second?.openable(role, allows)
        // A tap on empty space closes; rows and buttons keep their own taps (FR-002).
        Column(Modifier.weight(1f).fillMaxWidth().nestedScroll(drag)
            // Consumes nothing; it lets a pull be felt when there is no list (loading, empty, failed).
            .scrollable(rememberScrollableState { 0f }, Orientation.Vertical)
            .pointerInput(Unit) { detectTapGestures { onClose() } }) {
            if (stale) MbBanner(MbBannerKind.Info, stringResource(R.string.spotlight_stale), Modifier.padding(horizontal = space.s4))
            // Recognised values stay visible above the rows, also when a problem withholds them (FR-009).
            answer?.parts?.takeIf { it.isNotEmpty() && failure == null }?.let { parts ->
                SpotlightParts(parts, onQuery = { query = it; all = false }, Modifier.padding(horizontal = space.s4, vertical = space.s2))
            }
            when {
                failure != null -> MbBanner(
                    kind = MbBannerKind.Error,
                    text = failureText(failure!!),
                    modifier = Modifier.padding(space.s4),
                    actionLabel = stringResource(R.string.spotlight_retry),
                    onAction = { failure = null; attempt++ },
                )
                answer == null -> MbSkeleton(rows = 3, modifier = Modifier.padding(space.s4))
                answer.rows.isEmpty() -> Column {
                    // A part's problem already says what is missing; "no results" would contradict it.
                    if (answer.parts.none { it.problem != null }) MbEmptyState(stringResource(R.string.spotlight_none), Modifier.padding(space.s4))
                    answer.suggestion?.let {
                        MbListRow(primary = "${stringResource(R.string.spotlight_did_you_mean)} $it", onClick = { query = it })
                    }
                }
                else -> {
                    val first = task == null && record == null
                    val idle = first && step.q.isEmpty()
                    val best = answer.rows.first().takeIf { first && it.best }
                    val quick = quickActions(best, answer.rows)
                    val tiles = if (idle) answer.rows.take(4) else emptyList()
                    val listed = answer.rows.drop(tiles.size).filter { row -> row.id != best?.id && quick.none { it.id == row.id } }
                    LazyColumn(Modifier.fillMaxSize()) {
                        if (idle) {
                            item { MbSectionHeader(stringResource(R.string.spotlight_suggested)) }
                            items(tiles.chunked(2)) { pair ->
                                Row(
                                    Modifier.padding(horizontal = space.s4, vertical = space.s1).height(IntrinsicSize.Max),
                                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                                ) {
                                    pair.forEach { row -> Tile(row, Modifier.weight(1f).fillMaxHeight()) { choose(row) } }
                                    if (pair.size == 1) Spacer(Modifier.weight(1f))
                                }
                            }
                        }
                        if (best != null) {
                            item { MbSectionHeader(stringResource(R.string.spotlight_best)) }
                            item {
                                Line(best, onClick = { choose(best) }, onBrowse = { browse(best) }.takeIf { quick.isEmpty() && best.record != null }, divider = quick.isEmpty())
                            }
                            if (quick.isNotEmpty()) item {
                                FlowRow(Modifier.padding(horizontal = space.s4), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                                    quick.forEach { row ->
                                        MbButton(row.title, onClick = { choose(row) }, variant = MbButtonVariant.Secondary, icon = rowIcon(row.icon))
                                    }
                                    if (best.record != null) {
                                        MbButton(stringResource(R.string.nav_more), onClick = { browse(best) }, variant = MbButtonVariant.Quiet)
                                    }
                                }
                            }
                            // The divider closes the best hit and its actions together, not the name alone.
                            if (quick.isNotEmpty()) item {
                                HorizontalDivider(Modifier.padding(start = space.s4, end = space.s4, top = space.s3), space.hair, LocalMbColors.current.line)
                            }
                            if (listed.isNotEmpty()) item { MbSectionHeader(stringResource(R.string.spotlight_more)) }
                        }
                        items(listed, key = { it.id }) { row ->
                            Line(row, onClick = { choose(row) }, onBrowse = { browse(row) }.takeIf { row.record != null })
                        }
                        if (!all && answer.total > answer.rows.size) {
                            item { MbListRow(primary = stringResource(R.string.spotlight_all), chevron = true, onClick = { all = true }) }
                        }
                    }
                }
            }
        }
        // Under the results, so it sits above the keyboard; outside the list, so scrolling never takes it away.
        choice?.takeIf { task != null || record != null }?.let {
            MbButton("$it ×", onClick = { unwind() }, variant = MbButtonVariant.Secondary, modifier = Modifier.padding(horizontal = space.s4))
        }
        Row(Modifier.padding(horizontal = space.s4, vertical = space.s2), verticalAlignment = Alignment.CenterVertically) {
            MbSearchField(
                query = query,
                onQueryChange = { query = it; all = false },
                label = stringResource(R.string.spotlight_placeholder),
                modifier = Modifier.weight(1f).focusRequester(field).onFocusChanged { fieldFocused = it.hasFocus },
                loading = loading,
                clearLabel = stringResource(R.string.spotlight_clear),
                showsLabel = false,
            )
            IconButton(onClick = onClose) {
                Icon(painterResource(R.drawable.ic_x), contentDescription = stringResource(R.string.spotlight_close))
            }
        }
    }

    note?.let { pupil ->
        behaviour?.let { api ->
            val inviter = com.manbitna.app.ui.LocalInviter.current
            val sentText = stringResource(R.string.behaviour_compose_sent)
            BehaviourComposeSheet(
                api = api,
                pupils = listOf(pupil),
                onDismiss = { note = null },
                send = { onlineSend(api, it) },
                onDone = { result ->
                    note = null
                    onClose()
                    // Said over the page the person comes back to (FR-047).
                    if (result == NoteDelivery.Sent) inviter?.say(sentText)
                },
                timezone = timezone,
            )
        }
    }
}

/** A row's detail, then the role it belongs to when it is not the active one (FR-023). */
private fun detail(row: SpotlightRow): String? = listOfNotNull(row.subtitle, row.roleLabel).joinToString(" · ").ifEmpty { null }

@Composable
private fun Line(row: SpotlightRow, onClick: () -> Unit, onBrowse: (() -> Unit)?, divider: Boolean = true) {
    MbListRow(
        primary = row.title,
        secondary = detail(row),
        icon = rowIcon(row.icon),
        trailing = onBrowse?.let { browse ->
            {
                IconButton(onClick = browse) {
                    Icon(painterResource(R.drawable.ic_chevron_right), contentDescription = "${stringResource(R.string.spotlight_browse)}: ${row.title}")
                }
            }
        },
        showDivider = divider,
        onClick = onClick,
    )
}

/** One of the first four idle entries (FR-011). */
@Composable
private fun Tile(row: SpotlightRow, modifier: Modifier, onClick: () -> Unit) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val shape = RoundedCornerShape(space.radiusControl)
    Row(
        modifier.clip(shape).background(colors.raised).border(space.hair, colors.line, shape).clickable(onClick = onClick).padding(space.s3),
        horizontalArrangement = Arrangement.spacedBy(space.s3),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(painterResource(rowIcon(row.icon)), contentDescription = null, tint = colors.mainText)
        Column {
            Text(row.title, style = type.body, color = colors.fg, maxLines = 2)
            detail(row)?.let { Text(it, style = type.caption, color = colors.fg2, maxLines = 2) }
        }
    }
}
