package com.manbitna.app.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.ChildSummary
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.MembershipContext
import com.manbitna.app.R
import com.manbitna.app.api.SchoolClients
import com.manbitna.app.attendance.MyRegistersScreen
import com.manbitna.app.attendance.RegisterDueCard
import com.manbitna.app.attendance.RegisterViewModel
import com.manbitna.app.context.roleLabel
import com.manbitna.app.family.ChildAttendanceScreen
import com.manbitna.app.family.ChildAttendanceViewModel
import com.manbitna.app.family.MyAttendanceScreen
import com.manbitna.app.home.family.GuardianHomeScreen
import com.manbitna.app.home.family.StudentHomeScreen
import com.manbitna.app.inbox.InboxScreen
import com.manbitna.app.schedule.FamilyWeekScreen
import com.manbitna.app.schedule.ScheduleViewModel
import com.manbitna.app.schedule.TeacherHomeScreen
import com.manbitna.app.ui.components.MbBottomBar
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbNavItem
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import kotlinx.coroutines.CancellationException

internal val SHELL_ROLES = setOf("teacher", "guardian", "student")
internal val shellPages = setOf(SchoolPage.Home, SchoolPage.Registers, SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek, SchoolPage.Inbox, SchoolPage.Scan)

private const val HOME_LIST_LIMIT = 5

/** The phone tabs are ordinary entries in the signed-in navigation stack. */
@Composable
internal fun RoleShell(
    api: KtorManbitnaApi,
    clients: SchoolClients,
    context: MembershipContext,
    session: String,
    access: SchoolAccess,
    route: SchoolRoute,
    registerVm: RegisterViewModel?,
    today: LocalDate,
    zone: ZoneId,
    language: String,
    arabicIndic: Boolean,
    selectedChildId: String?,
    onSelectChild: (String) -> Unit,
    open: (SchoolRoute) -> Unit,
    back: () -> Unit,
    onSwitchContext: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val mId = context.membershipId
    val page = route.page
    var unread by remember(mId, session) { mutableStateOf<Int?>(null) }
    LaunchedEffect(mId, session, page) {
        unread = try {
            api.inbox.withSession(session).forMembership(mId).notices("received", null).unreadCount
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            null
        }
    }
    val openMessages: (String?) -> Unit = { open(SchoolRoute(SchoolPage.Inbox, it)) }
    val openAccount = { open(SchoolRoute(SchoolPage.Account)) }
    var childResult by remember(mId, session) { mutableStateOf<Result<List<ChildSummary>>?>(null) }
    if (context.role == "guardian" && page != SchoolPage.Inbox) {
        LaunchedEffect(mId, session) {
            childResult = try {
                Result.success(api.children(mId))
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (err: Exception) {
                Result.failure(err)
            }
        }
    }
    val children = childResult?.getOrNull().orEmpty()
    val child = children.firstOrNull { it.studentId == selectedChildId } ?: children.firstOrNull()
    val isGuardian = context.role == "guardian"
    val items = if (context.role == "teacher") listOf(
        MbNavItem(SchoolPage.Home.name, stringResource(R.string.nav_home), R.drawable.ic_house),
        MbNavItem(SchoolPage.Registers.name, stringResource(R.string.nav_registers), R.drawable.ic_clipboard_check),
    ) + listOfNotNull(
        MbNavItem(SchoolPage.Scan.name, stringResource(R.string.nav_scan), R.drawable.ic_camera).takeIf { access.allows(SchoolPage.Scan) },
    ) + listOf(
        MbNavItem(SchoolPage.Inbox.name, stringResource(R.string.nav_messages), R.drawable.ic_inbox, badgeCount = unread),
    ) else listOf(
        MbNavItem(SchoolPage.Home.name, stringResource(R.string.nav_home), R.drawable.ic_house),
        MbNavItem(SchoolPage.FamilyAttendance.name, stringResource(R.string.nav_attendance), R.drawable.ic_clipboard_check),
        MbNavItem(SchoolPage.FamilyWeek.name, stringResource(R.string.nav_week), R.drawable.ic_calendar_days),
        MbNavItem(SchoolPage.Inbox.name, stringResource(R.string.nav_messages), R.drawable.ic_inbox, badgeCount = unread),
    )
    val tabs = buildList {
        addAll(items)
        // 031: beside the inbox for eligible adult roles (teachers and guardians; never students).
        if (access.allows(SchoolPage.Conversations) && size < 5) {
            add(MbNavItem(SchoolPage.Conversations.name, stringResource(R.string.conversations_nav), R.drawable.ic_message_circle))
        }
        // 030: beside the inbox when the school offers it. It opens as a framed page, not a shell tab.
        if (access.suggestionBox && size < 5) {
            add(MbNavItem(SchoolPage.Suggestions.name, stringResource(R.string.suggestions_title), R.drawable.ic_inbox))
        }
    }
    val plain = Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars)

    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        Box(Modifier.weight(1f)) {
            when (page) {
                SchoolPage.Home -> when (context.role) {
                    "teacher" -> {
                        val registers = requireNotNull(registerVm)
                        val scheduleVm = remember(clients) { ScheduleViewModel(clients.scheduling) }
                        LaunchedEffect(registers, today) { registers.loadMine(today.toString(), today.plusDays(1).toString()) }
                        TeacherHomeScreen(
                            vm = scheduleVm,
                            from = today.toString(),
                            to = today.plusDays(7).toString(),
                            nowDate = today.toString(),
                            nowTime = LocalTime.now(zone).toString().take(5),
                            arabicIndic = arabicIndic,
                            greeting = context.personName,
                            roleTitle = "${context.school.nameAr} · ${roleLabel(context.role, context.person?.formOfAddress)}",
                            onOpenAccount = openAccount,
                            onSwitchContext = onSwitchContext,
                            weekendDays = context.settings.weekendDays,
                            monthNames = context.settings.monthNames,
                            scheduleActions = { TeacherWorkShortcuts(access, open) },
                            registersDue = {
                                val due = registers.myRegisters.filter { it.status != "submitted" }
                                if (due.isNotEmpty()) {
                                    MbSectionHeader(
                                        text = stringResource(R.string.section_registers_due),
                                        count = due.size.toString(),
                                        actionLabel = stringResource(R.string.nav_registers).takeIf { due.size > HOME_LIST_LIMIT },
                                        onAction = { open(SchoolRoute(SchoolPage.Registers)) },
                                    )
                                    due.take(HOME_LIST_LIMIT).forEach { item ->
                                        RegisterDueCard(
                                            item, onOpen = { open(SchoolRoute(SchoolPage.Register, item.session.id)) },
                                            Modifier.padding(horizontal = LocalMbSpacing.current.s4),
                                        )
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
                        children = children,
                        selectedChild = child,
                        onSelectChild = onSelectChild,
                        onOpenAttendance = { open(SchoolRoute(SchoolPage.FamilyAttendance, child?.studentId)) },
                        onOpenMessages = openMessages,
                        onOpenAccount = openAccount,
                        onSwitchContext = onSwitchContext,
                        language = language,
                        onMessageSchool = { id -> open(SchoolRoute(SchoolPage.Enquiry, id)) },
                        onOpenProfile = { open(SchoolRoute(SchoolPage.FamilyProfiles)) },
                        onOpenStatement = { open(SchoolRoute(SchoolPage.Statement)) },
                    )
                    else -> StudentHomeScreen(
                        api = api,
                        clients = clients,
                        session = session,
                        context = context,
                        onOpenAttendance = { open(SchoolRoute(SchoolPage.FamilyAttendance)) },
                        onOpenMessages = openMessages,
                        onOpenAccount = openAccount,
                        onSwitchContext = onSwitchContext,
                        language = language,
                        onMessageSchool = { _ -> open(SchoolRoute(SchoolPage.Enquiry)) },
                        onOpenProfile = { open(SchoolRoute(SchoolPage.OwnStudentProfile)) },
                    )
                }
                SchoolPage.Registers -> MyRegistersScreen(
                    vm = requireNotNull(registerVm),
                    from = today.minusDays(6).toString(),
                    to = today.plusDays(1).toString(),
                    onOpenRegister = { open(SchoolRoute(SchoolPage.Register, it)) },
                    monthNames = context.settings.monthNames,
                )
                SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek -> Box(plain) {
                    val routeChild = if (route.id == null) child else children.firstOrNull { it.studentId == route.id }
                    if (isGuardian && routeChild == null) {
                        when {
                            childResult == null -> MbSkeleton(modifier = Modifier.padding(LocalMbSpacing.current.s4))
                            childResult?.isFailure == true -> MbEmptyState(text = stringResource(R.string.android_school_work_unavailable))
                            else -> MbEmptyState(text = stringResource(R.string.empty_child_chooser))
                        }
                    } else if (page == SchoolPage.FamilyAttendance) {
                        val vm = remember(clients) { ChildAttendanceViewModel(clients.attendance) }
                        if (isGuardian) ChildAttendanceScreen(vm = vm, studentId = requireNotNull(routeChild).studentId)
                        else MyAttendanceScreen(vm = vm)
                    } else {
                        val vm = remember(clients) { ScheduleViewModel(clients.scheduling) }
                        val weekDay = com.manbitna.app.home.family.nextSchoolDay(today, context.settings.weekendDays)
                        val from = weekDay.toString()
                        val to = weekDay.plusDays(7).toString()
                        if (isGuardian) {
                            val linked = requireNotNull(routeChild)
                            FamilyWeekScreen(
                                vm, linked.studentId, linked.name, from, to, arabicIndic,
                                today = weekDay, weekendDays = context.settings.weekendDays,
                                monthNames = context.settings.monthNames,
                            )
                        } else {
                            LoadForRoute(clients, { clients.attendance.getMyAttendance().student }) { own ->
                                FamilyWeekScreen(
                                    vm, own.id, own.name, from, to, arabicIndic,
                                    today = weekDay, weekendDays = context.settings.weekendDays,
                                    monthNames = context.settings.monthNames,
                                )
                            }
                        }
                    }
                }
                SchoolPage.Inbox -> Box(plain) { InboxScreen(api, context, session, route.id, back) }
                SchoolPage.Scan -> com.manbitna.app.checkin.EntranceScanPage(clients.attendance, mId + session, {}, back, plain)
                else -> error("Not a phone shell destination: $page")
            }
        }
        MbBottomBar(items = tabs, selectedId = page.name, onSelect = { id ->
            val target = SchoolPage.valueOf(id)
            if (target != page) {
                val studentId = if (isGuardian && target in setOf(SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek)) child?.studentId else null
                open(SchoolRoute(target, studentId))
            }
        })
    }
}
