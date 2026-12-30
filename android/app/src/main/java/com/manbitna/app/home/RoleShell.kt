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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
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
import com.manbitna.app.conversations.ConversationsListScreen
import com.manbitna.app.suggestions.SuggestionIdentity
import com.manbitna.app.suggestions.SuggestionsScreen
import com.manbitna.app.family.FamilyAttendanceScreen
import com.manbitna.app.home.family.FamilySubjectBand
import com.manbitna.app.home.family.FamilyTodayCard
import com.manbitna.app.home.family.GuardianHomeScreen
import com.manbitna.app.home.family.StudentHomeScreen
import com.manbitna.app.home.family.rememberFamilyToday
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
internal val shellPages = setOf(
    SchoolPage.Home, SchoolPage.Registers, SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek, SchoolPage.Inbox, SchoolPage.Scan,
    // 032: the Messages segments keep the bar.
    SchoolPage.Conversations, SchoolPage.Suggestions,
)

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
    replace: (SchoolRoute) -> Unit = open,
    /** A bar destination: the stack becomes the home and that page. */
    top: (SchoolRoute) -> Unit = open,
) {
    val mId = context.membershipId
    val page = route.page
    val summary by rememberMessagesSummary(api, clients, mId, session, access, page)
    val openMessages: (String?) -> Unit = { open(SchoolRoute(SchoolPage.Inbox, it)) }
    val openAccount = { open(SchoolRoute(SchoolPage.Account)) }
    var childResult by rememberKept("children", mId, session) { mutableStateOf<Result<List<ChildSummary>>?>(null) }
    if (context.role == "guardian" && page != SchoolPage.Inbox) {
        LoadEffect("children", mId, session, failed = { childResult?.isFailure == true }) {
            val next = try {
                Result.success(api.children(mId))
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (err: Exception) {
                Result.failure(err)
            }
            // A reload that fails keeps the children already shown.
            if (next.isSuccess || childResult?.isSuccess != true) childResult = next
        }
    }
    val children = childResult?.getOrNull().orEmpty()
    val child = children.firstOrNull { it.studentId == selectedChildId } ?: children.firstOrNull()
    val isGuardian = context.role == "guardian"
    val tabs = barPages(access).map { p ->
        val entry = barEntry(p)
        MbNavItem(
            p.name, stringResource(entry.label), entry.icon, badgeCount = summary.total.takeIf { p == messagesRoot(access) } ?: barBadge(access, p, LocalMenuCounts.current),
            emphasized = p == SchoolPage.Scan,
        )
    }
    val plain = Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars)

    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        Box(Modifier.weight(1f)) {
            when (page) {
                SchoolPage.Home -> when (context.role) {
                    "teacher" -> {
                        val registers = requireNotNull(registerVm)
                        val scheduleVm = rememberKept("teacher-home", clients) { ScheduleViewModel(clients.scheduling) }
                        LoadEffect("registers-due", registers, today) { registers.loadMine(today.toString(), today.plusDays(1).toString()) }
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
                            onAddExtra = { open(com.manbitna.app.extrasessions.extraSessionAddRoute()) }
                                .takeIf { access.allows(SchoolPage.ExtraSessionForm) },
                            onOpenSession = { open(sessionRoute(it)) },
                            registersDue = {
                                com.manbitna.app.activities.SupervisionCards(
                                    clients.activities, context.settings.monthNames, { open(SchoolRoute(SchoolPage.Supervision, it)) },
                                    Modifier.padding(horizontal = LocalMbSpacing.current.s4),
                                )
                                MenuNote(Modifier.padding(horizontal = LocalMbSpacing.current.s4))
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
                        onOpenSearch = { open(SchoolRoute(SchoolPage.Search)) },
                        onOpenStatement = { open(SchoolRoute(SchoolPage.Statement)) },
                        onOpenProgress = child?.studentId?.takeIf { access.allows(SchoolPage.StudentProgress) }
                            ?.let { id -> { open(SchoolRoute(SchoolPage.StudentProgress, id)) } },
                        onOpenChildItem = { open(SchoolRoute(SchoolPage.ChildItem, it)) },
                        onOpenSupervision = { open(SchoolRoute(SchoolPage.Supervision, it)) },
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
                        onOpenSearch = { open(SchoolRoute(SchoolPage.Search)) },
                    )
                }
                SchoolPage.Registers -> MyRegistersScreen(
                    vm = requireNotNull(registerVm),
                    source = clients.attendance,
                    from = today.minusDays(6).toString(),
                    to = today.plusDays(1).toString(),
                    onOpenRegister = { open(SchoolRoute(SchoolPage.Register, it)) },
                    monthNames = context.settings.monthNames,
                )
                SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek -> {
                    val routeChild = if (route.id == null) child else children.firstOrNull { it.studentId == route.id }
                    if (isGuardian && routeChild == null) {
                        Box(plain) {
                            when {
                                childResult == null -> MbSkeleton(modifier = Modifier.padding(LocalMbSpacing.current.s4))
                                childResult?.isFailure == true -> MbEmptyState(text = stringResource(R.string.android_school_work_unavailable))
                                else -> MbEmptyState(text = stringResource(R.string.empty_child_chooser))
                            }
                        }
                    } else Column(Modifier.fillMaxSize()) {
                        // As on iOS: a bottom-bar destination with the family band and no top bar.
                        val name = if (isGuardian) requireNotNull(routeChild).name else context.personName
                        FamilySubjectBand(
                            name = name,
                            children = if (isGuardian) children else emptyList(),
                            selectedId = routeChild?.studentId,
                            onSelect = { id -> onSelectChild(id); replace(SchoolRoute(page, id)) },
                        )
                        Box(Modifier.weight(1f)) {
                            if (page == SchoolPage.FamilyAttendance) {
                                val todayLoad = rememberFamilyToday(api, clients, session, context, routeChild?.studentId?.takeIf { isGuardian }, language)
                                val header = @Composable { FamilyTodayCard(todayLoad.data.copy(childName = name), onOpenAttendance = null, Modifier.padding(horizontal = LocalMbSpacing.current.s4)) }
                                FamilyAttendanceScreen(clients.attendance, routeChild?.studentId?.takeIf { isGuardian }, header = header)
                            } else {
                                val vm = rememberKept("family-week", clients) { ScheduleViewModel(clients.scheduling) }
                                val weekDay = com.manbitna.app.home.family.nextSchoolDay(today, context.settings.weekendDays)
                                val from = weekDay.toString()
                                val to = weekDay.plusDays(7).toString()
                                if (isGuardian) {
                                    FamilyWeekScreen(
                                        vm, requireNotNull(routeChild).studentId, from, to, arabicIndic,
                                        today = weekDay, weekendDays = context.settings.weekendDays,
                                        monthNames = context.settings.monthNames,
                                        // 044: a date typed in Spotlight opens its week on that day (FR-013).
                                        selectedDay = route.date?.let { runCatching { java.time.LocalDate.parse(it) }.getOrNull() },
                                    )
                                } else {
                                    LoadForRoute(clients, { clients.attendance.getMyAttendance().student }) { own ->
                                        FamilyWeekScreen(
                                            vm, own.id, from, to, arabicIndic,
                                            today = weekDay, weekendDays = context.settings.weekendDays,
                                            monthNames = context.settings.monthNames,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
                SchoolPage.Inbox -> Column(plain) {
                    if (route.id == null) MessagesSegmentRow(access, summary, page, { open(SchoolRoute(it)) })
                    Box(Modifier.weight(1f)) { InboxScreen(api, context, session, route.id, back, queue = clients.attendance, initialDestination = route.relatedId, initialSelection = com.manbitna.app.inbox.composeSelection(route.prefill)) }
                }
                SchoolPage.Conversations -> Column(plain) {
                    MessagesSegmentRow(access, summary, page, { open(SchoolRoute(it)) })
                    ConversationsListScreen(
                        api = clients.conversations, schoolId = context.school.slug, role = context.role,
                        onOpenConversation = { id -> open(SchoolRoute(SchoolPage.ConversationDetail, id = id)) },
                        onOpenThread = { id, handover -> open(threadRoute(context.role, id, handover)) },
                        modifier = Modifier.weight(1f),
                        onNewNotice = { discussion: Boolean -> open(SchoolRoute(SchoolPage.Inbox, com.manbitna.app.inbox.COMPOSE_ID, com.manbitna.app.inbox.COMPOSE_DISCUSSION.takeIf { discussion })) }
                            .takeIf { context.role in setOf("director", "administrator", "teacher") },
                    )
                }
                SchoolPage.Suggestions -> Column(plain) {
                    MessagesSegmentRow(access, summary, page, { open(SchoolRoute(it)) })
                    SuggestionsScreen(
                        clients.suggestions, clients.attendance,
                        SuggestionIdentity(
                            context.school.nameAr, context.role, context.personName, context.person?.formOfAddress,
                            context.settings.timezone, context.settings.monthNames,
                        ),
                        Modifier.weight(1f),
                    )
                }
                SchoolPage.Scan -> com.manbitna.app.checkin.EntranceScanPage(
                    clients.attendance, mId + session, {}, back, plain,
                    paper = clients.paper.takeIf { access.allows(SchoolPage.Paper) },
                    onSheet = { open(SchoolRoute(SchoolPage.Paper, prefill = mapOf("open" to it))) },
                )
                else -> error("Not a phone shell destination: $page")
            }
        }
        MbBottomBar(items = tabs, selectedId = barOwner(page, access).name, onSelect = { id ->
            val target = SchoolPage.valueOf(id)
            if (target != page) {
                val studentId = if (isGuardian && target in setOf(SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek)) child?.studentId else null
                top(SchoolRoute(target, studentId))
            }
        })
    }
}
