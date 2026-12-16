package com.manbitna.app.home

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.widthIn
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
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.Decision
import com.manbitna.app.api.GroupTiles
import com.manbitna.app.api.HomeSummary
import com.manbitna.app.api.InfoLine
import com.manbitna.app.api.OfficeApi
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.Target
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.*
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay

/**
 * Where a server-named [Target] opens in the app, or null when the app has no such screen (the caller
 * then opens the page on the web, as the contract allows).
 */
internal fun routeFor(target: Target): SchoolRoute? = when (target.screen) {
    "cover_desk" -> SchoolRoute(SchoolPage.CoverDesk)
    "outstanding_registers" -> SchoolRoute(SchoolPage.Outstanding)
    "students" -> SchoolRoute(SchoolPage.Students)
    "guardians" -> SchoolRoute(SchoolPage.Guardians)
    "notice" -> target.id?.let { SchoolRoute(SchoolPage.Inbox, it) }
    "notice_recipients" -> target.id?.let { SchoolRoute(SchoolPage.Inbox, com.manbitna.app.inbox.STATUS_PREFIX + it) }
    "inbox_drafts" -> SchoolRoute(SchoolPage.Inbox)
    "staff_directory" -> SchoolRoute(SchoolPage.Staff)
    "office_today" -> SchoolRoute(SchoolPage.Today)
    "absent_today" -> SchoolRoute(SchoolPage.AbsentPupils)
    "groups" -> SchoolRoute(SchoolPage.Groups)
    "group" -> target.id?.let { SchoolRoute(SchoolPage.GroupDetail, it) }
    "enrol_student" -> SchoolRoute(SchoolPage.Enrol)
    "tuition_follow_up" -> SchoolRoute(SchoolPage.Tuition)
    "payer" -> target.id?.let { SchoolRoute(SchoolPage.TuitionPayer, it) }
    "student" -> target.id?.let { SchoolRoute(SchoolPage.StudentRecord, it) }
    "guardian" -> target.id?.let { SchoolRoute(SchoolPage.GuardianRecord, it) }
    "staff_member" -> target.id?.let { SchoolRoute(SchoolPage.StaffDetail, it) }
    else -> null
}

/** Today's registers: submitted out of expected. */
internal data class RegisterCount(val done: Int, val expected: Int)

/** Outstanding registers come back one page at a time; a fuller page means the count would be wrong. */
private const val OUTSTANDING_PAGE = 100

/**
 * The office home (028 M02; 012 FR-044 to FR-051): the school and the account, the greeting card, what
 * needs attention, the classes running now, the day in two lines and the three actions. A block the viewer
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
) {
    val androidContext = LocalContext.current
    var summary by remember(context.membershipId) { mutableStateOf<HomeSummary?>(null) }
    var sessions by remember(context.membershipId) { mutableStateOf<List<SessionView>?>(null) }
    var registers by remember(context.membershipId) { mutableStateOf<RegisterCount?>(null) }
    var failure by remember(context.membershipId) { mutableStateOf<Throwable?>(null) }
    var attempt by remember(context.membershipId) { mutableIntStateOf(0) }
    var account by rememberSaveable { mutableStateOf(false) }
    var absentees by rememberSaveable { mutableStateOf(false) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle

    LaunchedEffect(context.membershipId, attempt, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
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
                    }
                    failure = null
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (error: Exception) {
                    failure = error
                }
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
        failure = failure,
        logo = logo,
        allows = allows,
        onRetry = { attempt++ },
        onAccount = { account = true },
        onAbsentees = { absentees = true },
        onOpen = onOpen,
        onTarget = open,
        modifier = modifier,
    )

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
                                MbStatusKind.Late,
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
    onAbsentees: () -> Unit,
    onOpen: (SchoolRoute) -> Unit,
    onTarget: (Target) -> Unit,
    modifier: Modifier = Modifier,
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
        // The school and the role stay visible (001 FR-014, constitution III).
        CompositionLocalProvider(LocalMbShell provides MbShell()) {
            MbTopBar(
                title = context.school.nameAr,
                subtitle = roleLabelFor(context),
                modifier = Modifier.windowInsetsPadding(WindowInsets.statusBars),
                leading = { Box(Modifier.size(42.dp), contentAlignment = Alignment.Center) { logo() } },
                actions = {
                    val label = stringResource(R.string.nav_account)
                    Row(
                        Modifier
                            .defaultMinSize(minWidth = space.touchTarget, minHeight = space.touchTarget)
                            .clickable(role = Role.Button, onClick = onAccount)
                            .semantics(mergeDescendants = true) { contentDescription = label }
                            .padding(horizontal = space.s2),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(space.s1),
                    ) {
                        BasicText(
                            context.personName,
                            Modifier.widthIn(max = 96.dp),
                            style = type.bodyStrong.copy(color = colors.mainText),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Icon(painterResource(R.drawable.ic_user), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(MbTokens.Size.iconMd))
                    }
                },
            )
        }
        LazyColumn(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            item(key = "hero") {
                MbHeaderBand(Modifier.padding(start = space.s4, end = space.s4, top = space.s4), card = true) {
                    date?.let { MbBandMeta(formatDayDate(it, language, context.settings.monthNames, digits), maxLines = 1) }
                    val hour = summary?.now?.take(2)?.toIntOrNull()
                    val greeting = if (hour != null && hour >= 14) R.string.home_greeting_evening else R.string.home_greeting_morning
                    MbBandTitle(stringResource(greeting, context.personName))
                    day?.let { HeroStatus(it) }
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
                summary.decisions?.let { item(key = "decisions") { MbDecisionList(it, onTarget, padded) } }
                day?.let { item(key = "now") { MbTimeline(it, onOpen) } }
                val groups = summary.groups
                if (registers != null || groups != null) {
                    item(key = "summary") {
                        Column {
                            MbSectionHeader(stringResource(R.string.today_summary))
                            MbListCard(padded) {
                                registers?.let {
                                    MbListRow(
                                        primary = stringResource(R.string.home_registers_done),
                                        secondary = stringResource(R.string.home_registers_done_count, digits.format(it.done), digits.format(it.expected)),
                                        icon = R.drawable.ic_clipboard_check,
                                        chevron = true,
                                        showDivider = groups != null,
                                        onClick = { onOpen(SchoolRoute(SchoolPage.Today)) },
                                    )
                                }
                                groups?.let { MbGroupTiles(it, onTarget) }
                            }
                        }
                    }
                }
                val absent = allows(SchoolPage.AbsentPupils)
                if (absent || summary.quickActions.isNotEmpty()) {
                    item(key = "actions") {
                        FlowRow(
                            padded,
                            horizontalArrangement = Arrangement.spacedBy(space.s2),
                            verticalArrangement = Arrangement.spacedBy(space.s2),
                        ) {
                            val button = Modifier.weight(1f).widthIn(min = 100.dp).fillMaxRowHeight()
                            if (absent) {
                                MbButton(stringResource(R.string.absent_today_title), onAbsentees, button, MbButtonVariant.Secondary)
                            }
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
                if (summary.info.isNotEmpty()) item(key = "info") { MbInfoLine(summary.info, onTarget, padded) }
                summary.fees?.let { item(key = "fees") { MbFeesBlock(it, context.settings.currency, onTarget, padded) } }
            }
            item(key = "end") { Box(Modifier.padding(bottom = space.s4)) }
        }
    }
}

/** M02's current rows (012 FR-021's timeline): the classes running now, else the next ones, and the way to all of today's. */
@Composable
internal fun MbTimeline(day: DaySessions, onOpen: (SchoolRoute) -> Unit) {
    val padded = Modifier.padding(horizontal = LocalMbSpacing.current.s4)
    val digits = LocalMbDigits.current
    val running = day.current.isNotEmpty()
    val rows = day.current.ifEmpty { day.next }
    Column {
        MbSectionHeader(
            stringResource(
                when {
                    running -> R.string.home_running_title
                    rows.isNotEmpty() -> R.string.section_next_session
                    else -> R.string.today_sessions_title
                },
            ),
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
                        trailing = {
                            MbStatusChip(
                                if (running) MbStatusKind.Present else MbStatusKind.Neutral,
                                if (running) stringResource(R.string.home_running_tag) else isolate(digits.format(s.startTime.take(5))),
                                showIcon = false,
                            )
                        },
                        chevron = true,
                        showDivider = i < rows.lastIndex,
                        onClick = { onOpen(SchoolRoute(SchoolPage.Register, s.id)) },
                    )
                }
            }
        }
    }
}

/** M02's groups line (012 FR-026): how many, how full. */
@Composable
internal fun MbGroupTiles(groups: GroupTiles, onTarget: (Target) -> Unit) {
    val digits = LocalMbDigits.current
    MbListRow(
        primary = stringResource(R.string.groups_title),
        secondary = digits.format(stringResource(R.string.home_groups_count, groups.total)) + " · " +
            stringResource(R.string.home_groups_seats, digits.format(groups.seatsTaken), digits.format(groups.groupsFull)),
        icon = R.drawable.ic_users,
        chevron = true,
        showDivider = false,
        onClick = { onTarget(groups.target) },
    )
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

/** What needs the viewer (012 FR-045, FR-048) as the prototype's alert rows, or the calm sentence. */
@Composable
internal fun MbDecisionList(decisions: List<Decision>, onTarget: (Target) -> Unit, modifier: Modifier = Modifier) {
    val digits = LocalMbDigits.current
    val space = LocalMbSpacing.current
    Column(modifier, verticalArrangement = Arrangement.spacedBy(space.s2)) {
        if (decisions.isEmpty()) {
            BasicText(stringResource(R.string.home_decisions_calm), style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2))
        }
        decisions.forEach { d ->
            MbListCard {
                MbListRow(
                    primary = stringResource(
                        when (d.id) {
                            "uncovered" -> R.string.home_decision_uncovered
                            "registers" -> R.string.home_decision_registers
                            else -> R.string.home_decision_enrolment
                        },
                    ),
                    secondary = decisionDetail(d).ifEmpty { null },
                    icon = when (d.id) {
                        "uncovered" -> R.drawable.ic_users
                        "registers" -> R.drawable.ic_clipboard_check
                        else -> R.drawable.ic_user_plus
                    },
                    trailing = {
                        MbStatusChip(if (d.overdue) MbStatusKind.Late else MbStatusKind.Neutral, digits.format(d.count), showIcon = false)
                    },
                    chevron = true,
                    showDivider = false,
                    onClick = { onTarget(d.action) },
                )
            }
        }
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
                val date = info.firstEndsOn?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
                    ?.let { formatShortDate(it, language, null, digits) }.orEmpty()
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
