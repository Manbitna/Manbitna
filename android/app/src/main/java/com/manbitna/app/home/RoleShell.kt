package com.manbitna.app.home

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.api.ChildSummary
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.MembershipContext
import com.manbitna.app.R
import com.manbitna.app.api.SchoolClients
import com.manbitna.app.attendance.CorrectionSheet
import com.manbitna.app.attendance.MyRegistersScreen
import com.manbitna.app.attendance.RegisterDueCard
import com.manbitna.app.attendance.RegisterScreen
import com.manbitna.app.attendance.RegisterViewModel
import com.manbitna.app.attendance.local.RegisterStorage
import com.manbitna.app.attendance.sync.RoomRegisterStore
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.context.roleLabel
import com.manbitna.app.family.ChildAttendanceScreen
import com.manbitna.app.family.ChildAttendanceViewModel
import com.manbitna.app.family.MyAttendanceScreen
import com.manbitna.app.home.family.GuardianHomeScreen
import com.manbitna.app.home.family.StudentHomeScreen
import com.manbitna.app.home.family.schoolWeek
import com.manbitna.app.inbox.InboxScreen
import com.manbitna.app.schedule.FamilyWeekScreen
import com.manbitna.app.schedule.ScheduleViewModel
import com.manbitna.app.schedule.TeacherHomeScreen
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandTitle
import com.manbitna.app.ui.components.MbBottomBar
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbHeaderBand
import com.manbitna.app.ui.components.MbNavItem
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

/** Roles whose phone app is the 012 shell with a bottom bar (R17); others keep the 001 home. */
val SHELL_ROLES = setOf("teacher", "guardian", "student")

private enum class Tab { Home, Registers, Week, Attendance, Messages }

/** Inline rows on a home list block before "view all" (FR-026). */
private const val HOME_LIST_LIMIT = 5

/**
 * Phone shell for teachers, guardians and students (012 T049, FR-017, FR-018): at most four
 * bottom entries, children never among them; a register opens as a focused task without the bar.
 * Date windows passed to 003/004 are `[from, to)`: `to` is the first day left out.
 */
@Composable
fun RoleShell(
    api: KtorManbitnaApi,
    context: MembershipContext,
    session: String,
    apiBaseUrl: String,
    language: String,
    openNotice: String?,
    onOpenAccount: () -> Unit,
    onSwitchContext: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val mId = context.membershipId
    val clients = remember(mId, session) { SchoolClients(apiBaseUrl, mId, session) }
    var tab by remember(mId) { mutableStateOf(Tab.Home) }
    var notice by remember(mId) { mutableStateOf<String?>(null) }
    var openRegister by remember(mId) { mutableStateOf<String?>(null) }
    var correcting by remember(mId) { mutableStateOf<Pair<String, String?>?>(null) }
    var unread by remember(mId) { mutableStateOf<Int?>(null) }
    LaunchedEffect(openNotice) {
        if (openNotice != null) {
            notice = openNotice
            tab = Tab.Messages
        }
    }
    // FR-022: unread notices show on the Messages entry, refreshed whenever the tab changes.
    LaunchedEffect(mId, tab) {
        unread = runCatching { api.inbox.withSession(session).forMembership(mId).notices("received", null).unreadCount }.getOrNull()
    }
    val openMessages: (String?) -> Unit = { id ->
        notice = id
        tab = Tab.Messages
    }

    val zone = remember(context.settings.timezone) { runCatching { ZoneId.of(context.settings.timezone) }.getOrDefault(ZoneId.systemDefault()) }
    // Re-read on every resume: an app left open overnight must move to the new day.
    var today by remember(zone) { mutableStateOf(LocalDate.now(zone)) }
    LifecycleResumeEffect(zone) {
        today = LocalDate.now(zone)
        onPauseOrDispose { }
    }
    val androidContext = LocalContext.current.applicationContext
    val registerVm = remember(mId, session) {
        val dao = RegisterStorage.database(androidContext).registerDao()
        RegisterViewModel(clients.attendance, SyncEngine(RoomRegisterStore(dao), clients.attendance))
    }

    // Guardian: children are loaded once (null while loading); the home's switcher picks the
    // child every tab shows.
    var children by remember(mId) { mutableStateOf<List<ChildSummary>?>(null) }
    var selectedChildId by remember(mId) { mutableStateOf<String?>(null) }
    if (context.role == "guardian") {
        LaunchedEffect(mId) { children = runCatching { api.children(mId) }.getOrDefault(emptyList()) }
    }
    val child = children?.let { list -> list.firstOrNull { it.studentId == selectedChildId } ?: list.firstOrNull() }

    BackHandler(enabled = correcting != null) { correcting = null }
    BackHandler(enabled = correcting == null && openRegister != null) { openRegister = null }
    BackHandler(enabled = openRegister == null && tab != Tab.Home) { tab = Tab.Home }

    val register = openRegister
    val fix = correcting
    if (register != null && fix != null) {
        Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
            MbHeaderBand {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    MbBandButton(R.drawable.ic_arrow_left, stringResource(R.string.action_back), onClick = { correcting = null })
                    MbBandTitle(stringResource(R.string.register_correct_action), Modifier.padding(horizontal = LocalMbSpacing.current.s3))
                }
            }
            CorrectionSheet(vm = registerVm, sessionId = register, studentId = fix.first, fromMark = fix.second, onDone = { correcting = null })
        }
        return
    }
    if (register != null) {
        RegisterScreen(
            vm = registerVm,
            sessionId = register,
            onCorrectPupil = { id, mark -> correcting = id to mark },
            onBack = { openRegister = null },
            language = language,
            monthNames = context.settings.monthNames,
            modifier = modifier,
        )
        return
    }

    val items = when (context.role) {
        "teacher" -> listOf(
            MbNavItem(Tab.Home.name, stringResource(R.string.nav_home), R.drawable.ic_house),
            MbNavItem(Tab.Registers.name, stringResource(R.string.nav_registers), R.drawable.ic_clipboard_check),
            MbNavItem(Tab.Messages.name, stringResource(R.string.nav_messages), R.drawable.ic_inbox, badgeCount = unread),
        )
        else -> listOf(
            MbNavItem(Tab.Home.name, stringResource(R.string.nav_home), R.drawable.ic_house),
            MbNavItem(Tab.Attendance.name, stringResource(R.string.nav_attendance), R.drawable.ic_clipboard_check),
            MbNavItem(Tab.Week.name, stringResource(R.string.nav_week), R.drawable.ic_calendar_days),
            MbNavItem(Tab.Messages.name, stringResource(R.string.nav_messages), R.drawable.ic_inbox, badgeCount = unread),
        )
    }
    // Tabs without a header band keep clear of the status bar themselves.
    val plain = Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars)
    val guardianWithoutChild = context.role == "guardian" && child == null

    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        Box(Modifier.weight(1f)) {
            when {
                guardianWithoutChild && tab != Tab.Messages -> Box(plain) {
                    if (children == null) {
                        MbSkeleton(modifier = Modifier.padding(LocalMbSpacing.current.s4))
                    } else {
                        MbEmptyState(text = stringResource(R.string.empty_child_chooser))
                    }
                }
                tab == Tab.Home -> when (context.role) {
                    "teacher" -> {
                        val scheduleVm = remember(mId, session) { ScheduleViewModel(clients.scheduling) }
                        LaunchedEffect(mId) { registerVm.loadMine(today.toString(), today.plusDays(1).toString()) }
                        TeacherHomeScreen(
                            vm = scheduleVm,
                            from = today.toString(),
                            to = today.plusDays(7).toString(),
                            nowDate = today.toString(),
                            nowTime = LocalTime.now(zone).toString().take(5),
                            greeting = context.personName,
                            roleTitle = "${context.school.nameAr} · ${roleLabel(context.role, context.person?.formOfAddress)}",
                            onOpenAccount = onOpenAccount,
                            onSwitchContext = onSwitchContext,
                            registersDue = {
                                val due = registerVm.myRegisters.filter { it.status != "submitted" }
                                if (due.isNotEmpty()) {
                                    MbSectionHeader(
                                        text = stringResource(R.string.section_registers_due),
                                        count = due.size.toString(),
                                        actionLabel = stringResource(R.string.nav_registers).takeIf { due.size > HOME_LIST_LIMIT },
                                        onAction = { tab = Tab.Registers },
                                    )
                                    due.take(HOME_LIST_LIMIT).forEach { item ->
                                        RegisterDueCard(item, onOpen = { openRegister = item.session.id }, Modifier.padding(horizontal = LocalMbSpacing.current.s4))
                                    }
                                }
                            },
                        )
                    }
                    "guardian" -> GuardianHomeScreen(
                        api = api,
                        clients = clients,
                        session = session,
                        context = context,
                        children = children.orEmpty(),
                        selectedChild = child,
                        onSelectChild = { selectedChildId = it },
                        onOpenAttendance = { tab = Tab.Attendance },
                        onOpenMessages = openMessages,
                        onOpenAccount = onOpenAccount,
                        onSwitchContext = onSwitchContext,
                        language = language,
                    )
                    else -> StudentHomeScreen(
                        api = api,
                        clients = clients,
                        session = session,
                        context = context,
                        onOpenAttendance = { tab = Tab.Attendance },
                        onOpenMessages = openMessages,
                        onOpenAccount = onOpenAccount,
                        onSwitchContext = onSwitchContext,
                        language = language,
                    )
                }
                // 004 allows a 7-day register window: the last six days and today.
                tab == Tab.Registers -> MyRegistersScreen(
                    vm = registerVm,
                    from = today.minusDays(6).toString(),
                    to = today.plusDays(1).toString(),
                    onOpenRegister = { openRegister = it },
                )
                tab == Tab.Attendance -> Box(plain) {
                    val vm = remember(mId, session) { ChildAttendanceViewModel(clients.attendance) }
                    if (child != null) ChildAttendanceScreen(vm = vm, studentId = child.studentId) else MyAttendanceScreen(vm = vm)
                }
                tab == Tab.Week -> Box(plain) {
                    val vm = remember(mId, session) { ScheduleViewModel(clients.scheduling) }
                    val week = remember(today) { schoolWeek(today, context.settings.weekendDays) }
                    val from = week.first().toString()
                    val to = week.last().plusDays(1).toString()
                    if (child != null) {
                        FamilyWeekScreen(vm = vm, studentId = child.studentId, studentName = child.name, from = from, to = to)
                    } else {
                        StudentWeek(clients, vm, context.personName, from, to)
                    }
                }
                else -> Box(plain) { InboxScreen(api, context, session, notice, { tab = Tab.Home }, Modifier.fillMaxWidth()) }
            }
        }
        MbBottomBar(items = items, selectedId = tab.name, onSelect = { id ->
            tab = Tab.valueOf(id)
            if (tab != Tab.Messages) notice = null
        })
    }
}

/** A student's own week: their student id comes from their released attendance (004 `/my/attendance`). */
@Composable
private fun StudentWeek(clients: SchoolClients, vm: ScheduleViewModel, name: String, from: String, to: String) {
    var ownId by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(Unit) { ownId = runCatching { clients.attendance.getMyAttendance().student.id }.getOrNull() }
    ownId?.let { id -> FamilyWeekScreen(vm = vm, studentId = id, studentName = name, from = from, to = to) }
}
