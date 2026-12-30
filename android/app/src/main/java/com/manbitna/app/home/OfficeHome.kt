package com.manbitna.app.home

import android.content.Intent
import android.net.Uri
import com.manbitna.app.api.OutstandingItemDto
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.border
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.consumeWindowInsets
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandIdentity
import com.manbitna.app.ui.components.MbNoStretch
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.manbitna.api.MembershipContext
import com.manbitna.app.R
import com.manbitna.app.api.AbsentPupilItemDto
import com.manbitna.app.api.AnnouncedAbsences
import com.manbitna.app.api.AttentionCard
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.Decision
import com.manbitna.app.api.GroupTiles
import com.manbitna.app.api.HomeSummary
import com.manbitna.app.api.InfoLine
import com.manbitna.app.api.OfficeApi
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.Target
import com.manbitna.app.followup.overdueWindow
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.*
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.timeRange
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay

/**
 * Where a server-named [Target] opens in the app, or null when the app has no such screen (the caller
 * then opens the page on the web, as the contract allows).
 */
internal fun routeFor(target: Target): SchoolRoute? = when (target.screen) {
    "cover_desk" -> SchoolRoute(SchoolPage.CoverDesk)
    "outstanding_registers" -> SchoolRoute(SchoolPage.Outstanding)
    // The home names the status, a link the view: both open that view of the list (FR-029).
    "students" -> SchoolRoute(SchoolPage.Students, prefill = (target.query["view"] ?: target.query["status"])?.let { mapOf("view" to it) }.orEmpty())
    "guardians" -> SchoolRoute(SchoolPage.Guardians)
    "notice" -> target.id?.let { SchoolRoute(SchoolPage.Inbox, it) }
    "notice_recipients" -> target.id?.let { SchoolRoute(SchoolPage.Inbox, com.manbitna.app.inbox.STATUS_PREFIX + it) }
    "inbox_drafts" -> SchoolRoute(SchoolPage.Inbox, com.manbitna.app.inbox.COMPOSE_ID)
    "staff_directory" -> SchoolRoute(SchoolPage.Staff)
    "office_today" -> SchoolRoute(SchoolPage.Today)
    "absent_today" -> SchoolRoute(SchoolPage.AbsentPupils, prefill = target.query.filterKeys { it == "view" })
    "groups" -> SchoolRoute(SchoolPage.Groups)
    "group" -> target.id?.let { SchoolRoute(SchoolPage.GroupDetail, it) }
    "enrol_student" -> SchoolRoute(SchoolPage.Enrol)
    "tuition_follow_up" -> SchoolRoute(SchoolPage.Tuition)
    "payer" -> target.id?.let { SchoolRoute(SchoolPage.TuitionPayer, it) }
    "student" -> target.id?.let { SchoolRoute(SchoolPage.StudentRecord, it) }
    "guardian" -> target.id?.let { SchoolRoute(SchoolPage.GuardianRecord, it) }
    // 008 FR-011: the steps of the setup checklist.
    "school_settings" -> SchoolRoute(SchoolPage.Settings)
    "academic_years" -> SchoolRoute(SchoolPage.Calendar, relatedId = "years")
    "programmes" -> SchoolRoute(SchoolPage.Calendar, relatedId = "programmes")
    "rooms" -> SchoolRoute(SchoolPage.Calendar, relatedId = "rooms")
    "new_staff" -> SchoolRoute(SchoolPage.Staff, relatedId = NEW_STAFF)
    "timetables" -> SchoolRoute(SchoolPage.Timetables)
    "staff_member" -> target.id?.let { SchoolRoute(SchoolPage.StaffDetail, it) }
    else -> null
}

/** The staff page with its add form open. */
internal const val NEW_STAFF = "new"

/** Today's registers: submitted out of expected. */
internal data class RegisterCount(val done: Int, val expected: Int)

/** The registers past their due time: how many, the oldest, and the last end time once every one of their sessions, all today's, has ended. */
internal data class LateRegisters(val count: Int, val endedAt: String?, val oldest: OutstandingItemDto?)

internal fun lateRegisters(items: List<OutstandingItemDto>, now: LocalDateTime): LateRegisters {
    val late = items.filter { it.overdue }
    val today = now.toLocalDate().toString()
    // A daily register is late after the school's cutoff, while its session may still be running.
    val time = now.toLocalTime().toString().take(5)
    return LateRegisters(
        late.size,
        late.takeIf { all -> all.isNotEmpty() && all.all { it.session.sessionDate == today && it.session.endTime.take(5) <= time } }?.maxOf { it.session.endTime.take(5) },
        late.minByOrNull { it.session.sessionDate + it.session.startTime },
    )
}

/** Outstanding registers come back one page at a time; a fuller page means the count would be wrong. */
internal const val OUTSTANDING_PAGE = 100

/**
 * The office home (028 M02, FR-025; 012 FR-044 to FR-051): the school and the account, the greeting card,
 * what needs attention, the classes running now, the day's completion and the links and actions. A block the viewer
 * may not see is not in the payload or not asked for, so it is not drawn. The page asks again every
 * `refreshSeconds` while it is on screen, and when the app comes back.
 */
@Composable
internal fun OfficeHomeScreen(
    office: OfficeApi,
    scheduling: SchedulingApi,
    attendance: AttendanceApi,
    context: MembershipContext,
    logo: @Composable () -> Unit,
    onSwitch: (() -> Unit)?,
    onOpen: (SchoolRoute) -> Unit,
    allows: (SchoolPage) -> Boolean,
    modifier: Modifier = Modifier,
    duties: @Composable (Modifier) -> Unit = {},
) {
    val androidContext = LocalContext.current
    var summary by rememberKept("home-summary", context.membershipId) { mutableStateOf<HomeSummary?>(null) }
    var sessions by rememberKept("home-sessions", context.membershipId) { mutableStateOf<List<SessionView>?>(null) }
    var registers by rememberKept("home-registers", context.membershipId) { mutableStateOf<RegisterCount?>(null) }
    var late by rememberKept("home-late", context.membershipId) { mutableStateOf<LateRegisters?>(null) }
    var failure by rememberKept("home-failure", context.membershipId) { mutableStateOf<Throwable?>(null) }
    var attempt by rememberKept("home-attempt", context.membershipId) { mutableIntStateOf(0) }
    // When the home last loaded and from what: back from a page, it waits for its next refresh (028 FR-036).
    val last = rememberKept("home-last", context.membershipId) { arrayOfNulls<Any>(2) }
    val kept = LocalKept.current?.store
    var account by rememberSaveable { mutableStateOf(false) }
    var absentees by rememberSaveable { mutableStateOf(false) }
    var attentionSheet by remember { mutableStateOf<Pair<AttentionDestination.Sheet, AttentionCard>?>(null) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle

    suspend fun loadHome() {
        try {
            val next = office.homeSummary()
            summary = next
            if (allows(SchoolPage.Today)) {
                sessions = scheduling.getOfficeToday(next.date).groups.flatMap { it.sessions }
            }
            if (allows(SchoolPage.Outstanding)) {
                val tomorrow = LocalDate.parse(next.date).plusDays(1).toString()
                val page = attendance.listOutstandingRegisters(next.date, tomorrow)
                registers = RegisterCount(page.totals.expected - page.items.size, page.totals.expected)
                    .takeIf { page.items.size < OUTSTANDING_PAGE }
                // The same range the missing-registers page loads, so the row and the page agree.
                val (from, to) = overdueWindow(LocalDate.parse(next.date))
                late = lateRegisters(attendance.listOutstandingRegisters(from, to).items, LocalDateTime.now(ZoneId.of(context.settings.timezone)))
            }
            failure = null
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }

    LaunchedEffect(context.membershipId, attempt, lifecycle, kept?.epoch) {
        val stamp = listOf(context.membershipId, attempt, kept?.epoch, com.manbitna.api.DataRevision.value)
        var entering = true
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            // Only the page reappearing waits; the app coming back asks at once (012 FR-047).
            if (entering) {
                entering = false
                val at = last[1] as Long?
                val wait = if (last[0] == stamp && at != null) at + (summary?.refreshSeconds ?: 300) * 1000L - System.currentTimeMillis() else 0L
                if (wait > 0) delay(wait)
            }
            while (true) {
                val started = System.currentTimeMillis()
                if (kept != null) kept.track { loadHome() } else loadHome()
                if (failure == null) { last[0] = stamp; last[1] = started }
                delay((summary?.refreshSeconds ?: 300) * 1000L)
            }
        }
    }

    val open: (Target) -> Unit = { target ->
        val route = routeFor(target)
        if (route != null && allows(route.page)) onOpen(route)
        else if (target.webPath.isNotEmpty()) {
            val base = Uri.parse(context.officeWebUrl)
            val uri = Uri.Builder().scheme(base.scheme).encodedAuthority(base.encodedAuthority).encodedPath(target.webPath).build()
            runCatching { androidContext.startActivity(Intent(Intent.ACTION_VIEW, uri)) }
        }
    }

    OfficeHomeContent(
        context = context,
        summary = summary,
        sessions = sessions,
        registers = registers,
        late = late,
        failure = failure,
        logo = logo,
        allows = allows,
        onRetry = { attempt++ },
        onAccount = { account = true },
        onSearch = { onOpen(SchoolRoute(SchoolPage.Search)) },
        onAbsentees = { absentees = true },
        onOpen = onOpen,
        onTarget = open,
        onAttention = { card -> openAttention(card, attentionRoutes, allows, onOpen) { attentionSheet = it to card } },
        duties = duties,
        modifier = modifier,
    )
    attentionSheet?.let { (destination, card) ->
        MbBottomSheet(onDismiss = { attentionSheet = null }, title = card.title) {
            destination.content(card.action.id) { attentionSheet = null }
        }
    }

    if (account) {
        MbBottomSheet(onDismiss = { account = false }, title = context.personName) {
            MbListCard(Modifier.padding(LocalMbSpacing.current.s4)) {
                MbListRow(
                    primary = stringResource(R.string.nav_account),
                    secondary = "${context.school.nameAr} · ${roleLabelFor(context)}",
                    icon = R.drawable.ic_user,
                    chevron = true,
                    showDivider = onSwitch != null,
                    onClick = { account = false; onOpen(SchoolRoute(SchoolPage.Account)) },
                )
                onSwitch?.let { switch ->
                    MbListRow(
                        primary = stringResource(R.string.nav_switch_context),
                        icon = R.drawable.ic_refresh_cw,
                        chevron = true,
                        showDivider = false,
                        onClick = { account = false; switch() },
                    )
                }
            }
        }
    }
    val date = summary?.date
    if (absentees && date != null) {
        AbsentTodaySheet(
            attendance = attendance,
            date = date,
            onFollowUp = { absentees = false; onOpen(SchoolRoute(SchoolPage.AbsentPupils)) },
            onOpenSession = { absentees = false; onOpen(SchoolRoute(SchoolPage.Register, it)) },
            onDismiss = { absentees = false },
        )
    }
}

/** M02's الغائبون اليوم: today's absent pupils from the submitted registers, each opening its class. */
@Composable
private fun AbsentTodaySheet(
    attendance: AttendanceApi,
    date: String,
    onFollowUp: () -> Unit,
    onOpenSession: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val space = LocalMbSpacing.current
    var result by remember(date) { mutableStateOf<Result<List<AbsentPupilItemDto>>?>(null) }
    LaunchedEffect(date) {
        result = try {
            Result.success(attendance.listAbsentPupils(date, null))
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            Result.failure(error)
        }
    }
    MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.absent_today_title)) {
        val items = result?.getOrNull()
        when {
            result == null -> MbSkeleton(rows = 3, modifier = Modifier.padding(space.s4))
            items == null -> MbBanner(MbBannerKind.Error, failureText(result!!.exceptionOrNull()!!), Modifier.padding(space.s4))
            items.isEmpty() -> MbEmptyState(stringResource(R.string.contact_absent_empty), icon = R.drawable.ic_clipboard_check)
            else -> MbListCard(Modifier.padding(space.s4)) {
                items.forEachIndexed { i, item ->
                    MbListRow(
                        primary = item.student.name,
                        secondary = item.group.label,
                        icon = R.drawable.ic_user,
                        trailing = {
                            MbStatusChip(
                                if (item.mark == "excused") MbStatusKind.Excused else MbStatusKind.Absent,
                                stringResource(if (item.mark == "excused") R.string.mark_excused_short else R.string.mark_absent),
                                showIcon = false,
                            )
                        },
                        chevron = true,
                        showDivider = i < items.lastIndex,
                        onClick = { onOpenSession(item.session.id) },
                    )
                }
            }
        }
        if (!items.isNullOrEmpty()) {
            MbButton(
                stringResource(R.string.home_marks_absent_list), onFollowUp,
                Modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s2), MbButtonVariant.Secondary,
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun OfficeHomeContent(
    context: MembershipContext,
    summary: HomeSummary?,
    sessions: List<SessionView>?,
    registers: RegisterCount?,
    failure: Throwable?,
    logo: @Composable () -> Unit,
    allows: (SchoolPage) -> Boolean,
    onRetry: () -> Unit,
    onAccount: () -> Unit,
    onSearch: (() -> Unit)? = null,
    onAbsentees: () -> Unit,
    onOpen: (SchoolRoute) -> Unit,
    onTarget: (Target) -> Unit,
    modifier: Modifier = Modifier,
    late: LateRegisters? = null,
    onAttention: (AttentionCard) -> Unit = {},
    /** 047: the activities this person supervises, above what the school asks of the office. */
    duties: @Composable (Modifier) -> Unit = {},
    attentionRoutes: Map<String, AttentionDestination> = com.manbitna.app.home.attentionRoutes,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val date = summary?.date?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    val padded = Modifier.padding(horizontal = space.s4)
    val day = sessions?.let { daySessions(it, summary?.now.orEmpty()) }

    Column(modifier.fillMaxSize().background(colors.bg)) {
        // 028 M02 app bar: the green runs under the status bar and stays there when the page scrolls; the band
        // below draws the school and the role (001 FR-014, constitution III).
        MbStatusBarBand()
        MbNoStretch { LazyColumn(
            Modifier.weight(1f).consumeWindowInsets(WindowInsets.statusBars),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            item(key = "hero") {
                Column {
                MbHeaderBand(bottomPadding = space.s5) {
                    MbBandIdentity(
                        schoolName = context.school.nameAr,
                        // No role line: the greeting below names the person, and the account sheet shows the role.
                        roleAndPerson = "",
                        onClick = onAccount,
                        logo = logo,
                        modifier = Modifier.padding(bottom = space.s4),
                        search = onSearch,
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        date?.let {
                            MbBandMeta(formatDayDate(it, language, context.settings.monthNames, digits), Modifier.weight(1f), maxLines = 1)
                        }
                        summary?.now?.let { MbBandMeta(isolate(digits.format(it.take(5))), maxLines = 1) }
                    }
                    val hour = summary?.now?.take(2)?.toIntOrNull()
                        ?: java.time.LocalTime.now(ZoneId.of(context.settings.timezone)).hour
                    MbBandTitle(homeGreeting(hour, context.personName))
                    Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.Bottom) {
                        Column(Modifier.weight(1f)) { day?.let { HeroStatus(it) } }
                        if (allows(SchoolPage.Scan)) {
                            MbBandButton(R.drawable.ic_camera, stringResource(R.string.nav_scan), { onOpen(SchoolRoute(SchoolPage.Scan)) })
                        }
                        summary?.notificationUnreadBadge?.let { badge ->
                            MbBandButton(
                                R.drawable.ic_bell, stringResource(R.string.notification_center_title),
                                { onOpen(SchoolRoute(SchoolPage.NotificationCenter)) }, count = badge,
                            )
                        }
                    }
                }
                duties(padded.padding(top = space.s3))
                }
            }
            failure?.let { error ->
                item(key = "error") {
                    MbBanner(MbBannerKind.Error, failureText(error), padded, actionLabel = stringResource(R.string.sync_retry), onAction = onRetry)
                }
            }
            if (summary == null && failure == null) {
                item(key = "loading") { MbSkeleton(rows = 4, modifier = padded) }
            }
            if (summary != null) {
                if (summary.setup.isNotEmpty()) item(key = "setup") { SetupChecklist(summary.setup, onTarget, padded) }
                // 027 FR-028, 033 FR-020: first, above the late registers and the classes running now.
                if (summary.attention.isNotEmpty()) {
                    item(key = "attention") { MbAttentionBlock(summary.attention, attentionRoutes, onAttention) }
                }
                summary.decisions?.let { all ->
                    item(key = "decisions") {
                        // With the register list at hand, the overdue row below replaces the server's registers line and
                        // keeps its count, which the menu shows too: the list stops at one page.
                        val listed = late?.takeIf { it.count > 0 }
                        val overdue = listed?.copy(count = all.firstOrNull { it.id == "registers" }?.count ?: listed.count)
                        val rest = all.filter { it.count > 0 && (overdue == null || it.id != "registers") }
                        MbDecisionList(
                            rest, onTarget, padded, overdue, calm = summary.attention.isEmpty() && summary.setup.isEmpty(),
                            absent = summary.absentToContact, onAbsent = { onOpen(SchoolRoute(SchoolPage.AbsentPupils)) },
                        ) { onOpen(SchoolRoute(SchoolPage.Outstanding)) }
                    }
                }
                day?.let { item(key = "now") { MbTimeline(it, onOpen) } }
                val absent = allows(SchoolPage.AbsentPupils)
                // 012 FR-025: the finance officer, who has no day to show, starts with recording a payment and the figures.
                val fees = summary.fees?.takeIf { summary.timeline == null }
                if (fees != null) {
                    item(key = "fees") {
                        Column(padded, verticalArrangement = Arrangement.spacedBy(space.s3)) {
                            // The apps choose the payer in the fee follow-up, which has the search.
                            if (fees.canRecord) MbButton(
                                stringResource(R.string.tuition_record_payment), { onOpen(SchoolRoute(SchoolPage.Tuition)) },
                                Modifier.fillMaxWidth(), variant = com.manbitna.app.ui.components.MbButtonVariant.Tinted, icon = R.drawable.ic_plus,
                            )
                            MbFeesBlock(fees, context.settings.currency, onTarget)
                        }
                    }
                }
                if (fees == null) item(key = "summary") {
                    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                        if (registers != null || absent) {
                            MbSectionHeader(
                                stringResource(R.string.today_summary),
                                actionLabel = if (absent) stringResource(R.string.absent_today_title) else null,
                                onAction = if (absent) onAbsentees else null,
                            )
                        }
                        registers?.let { MbCompletionMeter(it, padded) { onOpen(SchoolRoute(SchoolPage.Today)) } }
                        val links = listOf(
                            Triple(SchoolPage.Groups, R.string.groups_title, R.drawable.ic_users),
                            Triple(SchoolPage.Students, R.string.students_directory_title, R.drawable.ic_graduation_cap),
                        ).filter { allows(it.first) }
                        MbButtonRow(padded) { button ->
                            links.forEach { (page, label, icon) ->
                                MbButton(stringResource(label), { onOpen(SchoolRoute(page)) }, button, MbButtonVariant.Secondary, icon = icon)
                            }
                        }
                        MbButtonRow(padded) { button ->
                            summary.quickActions.forEach { action ->
                                MbButton(
                                    stringResource(if (action.id == "enrol_student") R.string.home_action_enrol else R.string.home_action_new_notice),
                                    { onTarget(action.target) },
                                    button,
                                    MbButtonVariant.Secondary,
                                )
                            }
                        }
                    }
                }
                // What the design lacks but the school sends follows it (iPhone does the same).
                summary.announcedAbsences?.let { item(key = "announced") { AnnouncedAbsencesLine(it, onTarget, padded) } }
                if (summary.info.isNotEmpty()) item(key = "info") { MbInfoLine(summary.info, onTarget, padded) }
            }
            item(key = "end") { Box(Modifier.padding(bottom = space.s4)) }
        } }
    }
}

/** M02's current rows (012 FR-021's timeline): the classes running now, else the next ones, and the way to all of today's. */
@Composable
internal fun MbTimeline(day: DaySessions, onOpen: (SchoolRoute) -> Unit) {
    val padded = Modifier.padding(horizontal = LocalMbSpacing.current.s4)
    val digits = LocalMbDigits.current
    val running = day.current.isNotEmpty()
    val rows = day.current.ifEmpty { day.next }
    // The interval the rows share, said once in the heading.
    val shared = rows.map { it.startTime.take(5) to it.endTime.take(5) }.distinct().singleOrNull()
    Column {
        val heading = stringResource(
            when {
                running -> R.string.home_running_tag
                rows.isNotEmpty() -> R.string.section_next_session
                else -> R.string.today_sessions_title
            },
        )
        MbSectionHeader(
            shared?.let { "$heading · ${timeRange(it.first, it.second, digits)}" } ?: heading,
            actionLabel = stringResource(R.string.home_open_today),
            onAction = { onOpen(SchoolRoute(SchoolPage.Today)) },
        )
        if (rows.isEmpty()) {
            BasicText(
                stringResource(R.string.home_timeline_empty),
                padded,
                style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2),
            )
        } else {
            MbListCard(padded) {
                rows.forEachIndexed { i, s ->
                    MbListRow(
                        primary = s.group.label,
                        secondary = listOfNotNull((s.cover ?: s.teacher)?.name, s.room?.name).joinToString(" · ").ifEmpty { null },
                        // A running class says how many pupils are marked (028 FR-025); without the count the row stays untagged.
                        trailing = if (running && s.marked != null && s.total != null) ({
                            MbStatusChip(
                                if (s.total > 0 && s.marked >= s.total) MbStatusKind.Present else MbStatusKind.Neutral,
                                stringResource(R.string.register_progress_marked, isolate(digits.format(s.marked)), isolate(digits.format(s.total))),
                                showIcon = false,
                            )
                        }) else if (running && shared != null) null else ({
                            MbStatusChip(MbStatusKind.Neutral, isolate(digits.format(s.startTime.take(5))), showIcon = false)
                        }),
                        chevron = true,
                        showDivider = i < rows.lastIndex,
                        onClick = { onOpen(sessionRoute(s)) },
                    )
                }
            }
        }
    }
}

/** Submitted registers out of today's expected ones (FR-025). */
@Composable
private fun MbCompletionMeter(registers: RegisterCount, modifier: Modifier, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val label = stringResource(R.string.home_registers_done)
    val count = stringResource(R.string.home_registers_done_count, digits.format(registers.done), digits.format(registers.expected))
    MbListCard(modifier) {
        Column(
            Modifier.clickable(role = Role.Button, onClick = onClick).semantics(mergeDescendants = true) {}.padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                BasicText(label, Modifier.weight(1f), style = LocalMbType.current.bodyStrong.copy(color = colors.fg))
                MbStatusChip(MbStatusKind.Neutral, count, showIcon = false)
            }
            val done = if (registers.expected > 0) registers.done.toFloat() / registers.expected else 0f
            Box(Modifier.fillMaxWidth().height(8.dp).clip(CircleShape).background(colors.line)) {
                Box(Modifier.fillMaxWidth(done.coerceIn(0f, 1f)).fillMaxHeight().background(colors.main))
            }
        }
    }
}

/** Today's live classes, else the next ones. */
internal data class DaySessions(val current: List<SessionView>, val next: List<SessionView>)

/** [now] is the school's HH:MM; cancelled lessons are not classes to show. */
internal fun daySessions(all: List<SessionView>, now: String): DaySessions {
    val held = all.filter { it.status != "cancelled" }.sortedWith(compareBy({ it.startTime }, { it.group.label }))
    val current = held.filter { it.startTime.take(5) <= now && now < it.endTime.take(5) }
    val upcoming = held.filter { it.startTime.take(5) > now }
    return DaySessions(current, upcoming.filter { it.startTime == upcoming.first().startTime })
}

@Composable
private fun HeroStatus(day: DaySessions) {
    val digits = LocalMbDigits.current
    val colors = LocalMbColors.current
    val title: String
    var detail: String? = null
    when {
        day.current.isNotEmpty() -> {
            title = digits.format(pluralStringResource(R.plurals.home_running_count, day.current.size, day.current.size))
            detail = stringResource(R.string.home_running_until, isolate(digits.format(day.current.maxOf { it.endTime.take(5) })))
        }
        day.next.isNotEmpty() -> {
            title = stringResource(R.string.section_next_session)
            detail = isolate(digits.format(day.next.first().startTime.take(5)))
        }
        else -> title = stringResource(R.string.home_timeline_empty)
    }
    Column(Modifier.padding(top = LocalMbSpacing.current.s3)) {
        BasicText(title, style = LocalMbType.current.bodyStrong.copy(color = colors.onMain))
        detail?.let { MbBandMeta(it) }
    }
}

/**
 * What needs the viewer as amber rows (028 FR-025), or the calm sentence, in the order of 012 FR-045: uncovered
 * sessions, late registers, pupils to contact, enrolment.
 */
@Composable
internal fun MbDecisionList(
    decisions: List<Decision>,
    onTarget: (Target) -> Unit,
    modifier: Modifier = Modifier,
    late: LateRegisters? = null,
    /** False while the attention block lists cards: «nothing needs you» would contradict it. */
    calm: Boolean = true,
    /** The pupils whose family is still to contact (012 FR-021). 173 adds its announced absences as a row here. */
    absent: Int? = null,
    onAbsent: () -> Unit = {},
    onLate: () -> Unit = {},
) {
    val digits = LocalMbDigits.current
    val space = LocalMbSpacing.current
    val language = uiLanguage()
    val overdue = late?.takeIf { it.count > 0 }
    Column(modifier, verticalArrangement = Arrangement.spacedBy(space.s2)) {
        if (calm && overdue == null && absent == null && decisions.isEmpty()) {
            BasicText(stringResource(R.string.home_decisions_calm), style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2))
        }
        decisions.filter { it.id == "uncovered" }.forEach { DecisionRow(it, onTarget) }
        overdue?.let {
            val detail = it.endedAt?.let { end -> stringResource(R.string.home_overdue_ended, isolate(digits.format(end))) }
                ?: it.oldest?.let { item ->
                    stringResource(
                        R.string.home_decision_registers_oldest,
                        item.session.group.label,
                        schoolDates().day(item.session.sessionDate),
                        timeRange(item.session.startTime, item.session.endTime, digits),
                    )
                }
            MbNotice(
                R.drawable.ic_clock,
                digits.format(pluralStringResource(R.plurals.home_overdue_count, it.count, it.count)),
                detail,
                stringResource(R.string.home_review),
                onLate,
            )
        }
        decisions.filter { it.id == "registers" }.forEach { DecisionRow(it, onTarget) }
        absent?.let { MbNotice(R.drawable.ic_phone, stringResource(R.string.home_decision_absent), null, digits.format(it), onAbsent) }
        decisions.filterNot { it.id == "uncovered" || it.id == "registers" }.forEach { DecisionRow(it, onTarget) }
    }
}

@Composable
private fun DecisionRow(d: Decision, onTarget: (Target) -> Unit) = MbNotice(
    when (d.id) {
        "uncovered" -> R.drawable.ic_users
        "registers" -> R.drawable.ic_clipboard_check
        else -> R.drawable.ic_user_plus
    },
    stringResource(
        when (d.id) {
            "uncovered" -> R.string.home_decision_uncovered
            "registers" -> R.string.home_decision_registers
            else -> R.string.home_decision_enrolment
        },
    ),
    decisionDetail(d).ifEmpty { null },
    LocalMbDigits.current.format(d.count),
    { onTarget(d.action) },
)

/** An amber row: what is waiting, and the way to it. */
@Composable
internal fun MbNotice(@DrawableRes icon: Int, title: String, detail: String?, action: String, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val shape = RoundedCornerShape(space.radiusCard)
    Row(
        Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.raised)
            .background(colors.late.copy(alpha = 0.12f))
            .border(space.hair, colors.late.copy(alpha = 0.3f), shape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) {}
            .defaultMinSize(minHeight = 64.dp)
            .padding(horizontal = space.s4, vertical = space.s3),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        Icon(painterResource(icon), contentDescription = null, tint = colors.late, modifier = Modifier.size(22.dp))
        Column(Modifier.weight(1f)) {
            BasicText(title, style = type.bodyStrong.copy(color = colors.fg))
            detail?.let { BasicText(it, style = type.small.copy(color = colors.fg2)) }
        }
        BasicText(action, style = type.bodyStrong.copy(color = colors.late))
        Icon(painterResource(R.drawable.ic_chevron_right), contentDescription = null, tint = colors.late, modifier = Modifier.size(MbTokens.Size.iconMd))
    }
}

/** How many families announced an absence for today, and the way to the list (059 FR-010). */
@Composable
internal fun AnnouncedAbsencesLine(line: AnnouncedAbsences, onTarget: (Target) -> Unit, modifier: Modifier = Modifier) {
    MbListCard(modifier) {
        MbListRow(
            primary = LocalMbDigits.current.format(stringResource(R.string.home_info_announced, line.count)),
            secondary = stringResource(R.string.home_info_announced_action),
            chevron = true,
            showDivider = false,
            onClick = { onTarget(line.target) },
        )
    }
}

/** The quiet lines with their page: who has not read the last notice, the contracts ending (012 FR-049). */
@Composable
internal fun MbInfoLine(lines: List<InfoLine>, onTarget: (Target) -> Unit, modifier: Modifier = Modifier) {
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    MbListCard(modifier) {
        lines.forEachIndexed { i, info ->
            val notice = info.id == "notice"
            val detail = if (notice) {
                stringResource(R.string.home_notice_read, digits.format(info.opened), digits.format(info.families))
            } else {
                val date = info.firstEndsOn?.let { schoolDates().date(it) }.orEmpty()
                stringResource(R.string.home_info_contract, info.firstName.orEmpty(), date)
            }
            MbListRow(
                primary = digits.format(if (notice) info.unread else info.total) + " " +
                    stringResource(if (notice) R.string.home_decision_notice else R.string.home_decision_contracts),
                secondary = detail,
                chevron = true,
                showDivider = i < lines.lastIndex,
                onClick = { onTarget(info.action) },
            )
        }
    }
}

@Composable
private fun roleLabelFor(context: MembershipContext): String =
    com.manbitna.app.context.roleLabel(context.role, context.person?.formOfAddress)
