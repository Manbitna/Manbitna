package com.manbitna.app.home.family

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.statusBars
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import com.manbitna.app.ui.components.MbNoStretch
import androidx.compose.ui.semantics.contentDescription
import com.manbitna.app.ui.components.MbButtonSize
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.platform.LocalContext
import androidx.annotation.DrawableRes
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.api.ChildSummary
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.inbox.generated.models.ChildItem
import com.manbitna.app.activities.ACTIVITY_ITEM_TYPE
import com.manbitna.app.inbox.ChildItemCard
import com.manbitna.app.inbox.rememberOpenChildItems
import com.manbitna.api.MembershipContext
import com.manbitna.app.R
import com.manbitna.app.api.FamilyEntryDto
import com.manbitna.app.api.SchoolClients
import com.manbitna.app.api.SessionView
import com.manbitna.app.context.roleLabel
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbAttendanceMark
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandMeta
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbChild
import com.manbitna.app.ui.components.MbChildSwitcher
import com.manbitna.app.ui.components.MbHeaderBand
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.context.SchoolLogo
import com.manbitna.app.ui.components.MbMarkKind
import com.manbitna.app.ui.components.MbMark
import com.manbitna.app.ui.components.MbBandIdentity
import com.manbitna.app.ui.components.MbMarkCounts
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusBarBand
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbWeekDay
import com.manbitna.app.ui.components.MbWeekStrip
import com.manbitna.app.ui.components.attendanceWords
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.components.statusKind
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.timeRange
import com.manbitna.app.ui.weekdayName
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import kotlinx.coroutines.CancellationException

/** The latest notice on a family home (005), reduced to what the card shows. */
data class FamilyNotice(val id: String, val summary: String, val published: LocalDate?, val unread: Boolean)

/** Everything a guardian or student home shows, as plain data (012 data-model `GuardianHome`). */
data class FamilyHomeData(
    val schoolName: String,
    val personName: String,
    val formOfAddress: String?,
    val role: String,
    val children: List<ChildSummary>,
    val selectedChildId: String?,
    val childName: String,
    val today: LocalDate,
    val now: LocalTime,
    val weekDays: List<LocalDate>,
    val entries: List<FamilyEntryDto>,
    val notice: FamilyNotice?,
    val nextSessions: List<SessionView>,
    val schoolPhone: String?,
    val language: String,
    val monthNames: String?,
    /** True when the child's attendance or classes could not be read; never carries error text. */
    val unavailable: Boolean = false,
    /**
     * The child's sessions today; null until they are read. Empty means no class is scheduled
     * (a closure, a rest day, a cancelled class), which is not the same as an unpublished mark.
     */
    val todaySessions: List<SessionView>? = null,
    /** The child's sessions this week, so each day of the strip can say "no class" or "not yet". */
    val weekSessions: List<SessionView> = emptyList(),
)

/**
 * Guardian home (012 US3, FR-023): school, greeting and child switcher in the band; today's mark
 * with the arrival session, the week strip, actions, the latest notice, the next school day.
 * "Message the school" opens a private enquiry for the selected child ([onMessageSchool], 015
 * FR-040); dialling appears only when the school's own number is known.
 */
@Composable
fun GuardianHomeScreen(
    api: KtorManbitnaApi,
    clients: SchoolClients,
    session: String,
    context: MembershipContext,
    children: List<ChildSummary>,
    selectedChild: ChildSummary?,
    onSelectChild: (String) -> Unit,
    onOpenAttendance: () -> Unit,
    onOpenMessages: (String?) -> Unit,
    onOpenAccount: () -> Unit,
    onSwitchContext: (() -> Unit)?,
    language: String,
    modifier: Modifier = Modifier,
    onMessageSchool: (childId: String?) -> Unit = onOpenMessages,
    onOpenProfile: (() -> Unit)? = null,
    onOpenStatement: (() -> Unit)? = null,
    onOpenProgress: (() -> Unit)? = null,
    /** 005 FR-033: opens a child-specific notice outside الرسائل. */
    onOpenChildItem: (String) -> Unit = {},
    onOpenSearch: (() -> Unit)? = null,
    /** 047: a guardian who supervises an activity. */
    onOpenSupervision: (String) -> Unit = {},
    /** 066: the child's timetable, from a change card. */
    onOpenWeek: (studentId: String) -> Unit = {},
) {
    val canMessage = com.manbitna.app.home.rememberCanMessageSchool(api, context.membershipId, context.role)
    val childItems = rememberOpenChildItems(api.inbox.withSession(session).forMembership(context.membershipId), context.membershipId)
    val askable = rememberAskable(api, session, context.membershipId)
    val load = rememberFamilyData(
        api = api,
        clients = clients,
        session = session,
        context = context,
        studentId = selectedChild?.studentId,
        language = language,
        loadAttendance = { id, from, to -> clients.attendance.getChildAttendance(id, from, to).entries },
    )
    val data = load.data
    val changes = rememberKept("family-change-cards", context.membershipId) { FamilyChangeCardsModel(clients.scheduling) }
    LoadEffect("family-change-cards", context.membershipId) { if (!changes.load()) markFailed() }
    val dial = rememberSchoolDialer()
    FamilyHomeContent(
        logo = { SchoolLogo(api, context.school) },
        data = data.copy(children = children, selectedChildId = selectedChild?.studentId, childName = selectedChild?.name.orEmpty()),
        onSelectChild = onSelectChild,
        onOpenAttendance = onOpenAttendance,
        onOpenMessages = onOpenMessages,
        onOpenAccount = onOpenAccount,
        onSwitchContext = onSwitchContext,
        onCall = dial,
        onSearch = onOpenSearch,
        onMessageSchool = { onMessageSchool(selectedChild?.studentId) }.takeIf { canMessage },
        onOpenProfile = onOpenProfile,
        onOpenStatement = onOpenStatement,
        onOpenProgress = onOpenProgress,
        onRetry = load.retry,
        childItems = childItems.filterNot { it.itemType == ACTIVITY_ITEM_TYPE },
        onOpenChildItem = onOpenChildItem,
        presence = clients.presence,
        activities = clients.activities,
        onOpenSupervision = onOpenSupervision,
        mayAsk = askable == null || selectedChild?.studentId in askable,
        absences = clients.absenceNotices,
        changes = changes,
        onOpenChangedWeek = onOpenWeek,
        modifier = modifier,
    )
}

/** Student and adult-learner home: the guardian layout for their own record (FR-024). */
@Composable
fun StudentHomeScreen(
    api: KtorManbitnaApi,
    clients: SchoolClients,
    session: String,
    context: MembershipContext,
    onOpenAttendance: () -> Unit,
    onOpenMessages: (String?) -> Unit,
    onOpenAccount: () -> Unit,
    onSwitchContext: (() -> Unit)?,
    language: String,
    modifier: Modifier = Modifier,
    onMessageSchool: (childId: String?) -> Unit = onOpenMessages,
    onOpenProfile: (() -> Unit)? = null,
    onOpenSearch: (() -> Unit)? = null,
    onOpenProgress: ((studentId: String) -> Unit)? = null,
) {
    val canMessage = com.manbitna.app.home.rememberCanMessageSchool(api, context.membershipId, context.role)
    var ownId by rememberKept("own-id", context.membershipId) { mutableStateOf<String?>(null) }
    var showCard by remember(context.membershipId) { mutableStateOf(false) }
    val load = rememberFamilyData(
        api = api,
        clients = clients,
        session = session,
        context = context,
        studentId = OWN_RECORD,
        language = language,
        loadAttendance = { _, from, to -> clients.attendance.getMyAttendance(from, to).also { ownId = it.student.id }.entries },
        ownStudentId = { ownId },
    )
    val data = load.data
    val dial = rememberSchoolDialer()
    FamilyHomeContent(
        logo = { SchoolLogo(api, context.school) },
        data = data.copy(childName = context.personName),
        onSelectChild = {},
        onOpenAttendance = onOpenAttendance,
        onOpenMessages = onOpenMessages,
        onOpenAccount = onOpenAccount,
        onSwitchContext = onSwitchContext,
        onCall = dial,
        onSearch = onOpenSearch,
        onMessageSchool = { onMessageSchool(null) }.takeIf { canMessage },
        onOpenProfile = onOpenProfile,
        // Their pupil id comes with the attendance read; without it there is no tile and the profile leads there (029 FR-031).
        onOpenProgress = ownId?.let { id -> onOpenProgress?.let { open -> { open(id) } } },
        onRetry = load.retry,
        onOpenCard = { showCard = true },
        mayAsk = rememberAskable(api, session, context.membershipId)?.isEmpty() != true,
        modifier = modifier,
    )
    if (showCard) {
        AttendanceCardDialog(clients.attendance, onClose = { showCard = false })
    }
}

/** Whom the school takes a private question about; null until it answers: then writing stays offered and its page says so. */
@Composable
private fun rememberAskable(api: KtorManbitnaApi, session: String, membershipId: String): Set<String>? {
    var askable by rememberKept("askable", membershipId) { mutableStateOf<Set<String>?>(null) }
    LoadEffect("askable", membershipId) {
        try {
            askable = api.inbox.withSession(session).forMembership(membershipId).threads("mine").questionChildren.orEmpty().map { it.id }.toSet()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            markFailed()
        }
    }
    return askable
}

/**
 * The data of [FamilyTodayCard] on the attendance tab: the guardian's [childId], or the student's
 * own record when it is null. No notice is read: the tab does not show one.
 */
@Composable
fun rememberFamilyToday(
    api: KtorManbitnaApi,
    clients: SchoolClients,
    session: String,
    context: MembershipContext,
    childId: String?,
    language: String,
): FamilyLoad {
    if (childId != null) {
        return rememberFamilyData(
            api, clients, session, context, childId, language,
            loadAttendance = { id, from, to -> clients.attendance.getChildAttendance(id, from, to).entries },
            withNotice = false,
        )
    }
    var ownId by rememberKept("own-id", context.membershipId) { mutableStateOf<String?>(null) }
    return rememberFamilyData(
        api, clients, session, context, OWN_RECORD, language,
        loadAttendance = { _, from, to -> clients.attendance.getMyAttendance(from, to).also { ownId = it.student.id }.entries },
        ownStudentId = { ownId },
        withNotice = false,
    )
}

/** Marker for "the signed-in student's own record" in [rememberFamilyData]. */
private const val OWN_RECORD = "me"

/** The home's data and the action that reads it again after a failure. */
class FamilyLoad(val data: FamilyHomeData, val retry: () -> Unit)

@Composable
private fun rememberFamilyData(
    api: KtorManbitnaApi,
    clients: SchoolClients,
    session: String,
    context: MembershipContext,
    studentId: String?,
    language: String,
    loadAttendance: suspend (id: String, from: String, to: String) -> List<FamilyEntryDto>,
    ownStudentId: () -> String? = { studentId },
    withNotice: Boolean = true,
): FamilyLoad {
    val zone = remember(context.settings.timezone) { runCatching { ZoneId.of(context.settings.timezone) }.getOrDefault(ZoneId.systemDefault()) }
    val today = remember(zone) { LocalDate.now(zone) }
    val week = remember(today, context.settings.weekendDays) { fullSchoolWeek(today, context.settings.weekendDays) }
    var entries by rememberKept("family-entries", context.membershipId, studentId) { mutableStateOf<List<FamilyEntryDto>>(emptyList()) }
    var sessions by rememberKept("family-sessions", context.membershipId, studentId) { mutableStateOf<List<SessionView>?>(null) }
    var notice by rememberKept("family-notice", context.membershipId, studentId) { mutableStateOf<FamilyNotice?>(null) }
    var unavailable by rememberKept("family-unavailable", context.membershipId, studentId) { mutableStateOf(false) }
    var attempt by rememberKept("family-attempt", context.membershipId, studentId) { mutableStateOf(0) }

    LoadEffect("family-data", context.membershipId, studentId, attempt, failed = { unavailable }) {
        val id = studentId ?: return@LoadEffect
        unavailable = false
        var failed = false
        // 004 windows are [from, to): the day after the last day closes the week.
        try {
            entries = loadAttendance(id, week.first().toString(), week.last().plusDays(1).toString())
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            failed = true
        }
        val sessionsOf = ownStudentId()
        if (sessionsOf != null) {
            try {
                // The week so far, today and the coming days: today's classes decide what "nothing yet" means.
                sessions = clients.scheduling.getStudentSessions(sessionsOf, week.first().toString(), today.plusDays(8).toString())
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                failed = true
            }
        }
        if (withNotice) try {
            val child = id.takeUnless { it == OWN_RECORD }
            val item = api.inbox.withSession(session).forMembership(context.membershipId).notices("received", child).items.firstOrNull()
            notice = item?.let {
                FamilyNotice(
                    id = it.id,
                    summary = it.summary,
                    published = runCatching { java.time.OffsetDateTime.parse(it.publishedAt).atZoneSameInstant(zone).toLocalDate() }.getOrNull(),
                    unread = it.state.value == "not_opened",
                )
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // The notice card is optional; its absence is not a failure of the child's day.
        }
        unavailable = failed
    }

    val todayText = today.toString()
    val known = sessions
    val active = remember(entries, known) {
        (entries.mapNotNull { runCatching { LocalDate.parse(it.registerDate) }.getOrNull() } +
            known.orEmpty().filter { it.status != "cancelled" }.mapNotNull { runCatching { LocalDate.parse(it.sessionDate) }.getOrNull() }).toSet()
    }
    val data = FamilyHomeData(
        schoolName = context.school.nameAr,
        personName = context.personName,
        formOfAddress = context.person?.formOfAddress,
        role = context.role,
        children = emptyList(),
        selectedChildId = null,
        childName = "",
        today = today,
        now = LocalTime.now(zone),
        weekDays = stripDays(week, context.settings.weekendDays, active),
        entries = entries,
        notice = notice,
        nextSessions = known.orEmpty().filter { it.status != "cancelled" && it.sessionDate > todayText },
        schoolPhone = context.school.contactPhone?.trim()?.takeIf { it.isNotEmpty() },
        language = language,
        monthNames = context.settings.monthNames,
        unavailable = unavailable,
        todaySessions = known?.filter { it.sessionDate == todayText },
        weekSessions = known.orEmpty(),
    )
    return FamilyLoad(data, retry = { attempt++ })
}

/** Stateless family home, shared by both loaders and the screenshot tests. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FamilyHomeContent(
    data: FamilyHomeData,
    onSelectChild: (String) -> Unit,
    onOpenAttendance: () -> Unit,
    onOpenMessages: (String?) -> Unit,
    onOpenAccount: () -> Unit,
    onCall: ((String) -> Unit)?,
    modifier: Modifier = Modifier,
    onSwitchContext: (() -> Unit)? = null,
    /** Null for someone who may not write to the school (005 FR-017). */
    onMessageSchool: (() -> Unit)? = null,
    onOpenProfile: (() -> Unit)? = null,
    onRetry: (() -> Unit)? = null,
    onOpenStatement: (() -> Unit)? = null,
    onOpenCard: (() -> Unit)? = null,
    onOpenProgress: (() -> Unit)? = null,
    logo: @Composable () -> Unit = { MbMark(kind = MbMarkKind.School, size = 36.dp) },
    /** 005 FR-033: the guardian's open child-specific items, in the school's order; only urgent requests sit above the child's day. */
    childItems: List<ChildItem> = emptyList(),
    /** 038: a presence request's Home card shows the guardian's answer (US4 AC1). */
    presence: com.manbitna.app.presence.PresenceApi? = null,
    onOpenChildItem: (String) -> Unit = {},
    onSearch: (() -> Unit)? = null,
    onOpenSupervision: (String) -> Unit = {},
    /** 047 FR-009: the invitations to come, each with its answer. */
    activities: com.manbitna.app.api.ActivitiesApi? = null,
    /** Whether the school takes a question about this child, or from this learner. */
    mayAsk: Boolean = true,
    /** 059: «إبلاغ عن غياب» for the selected child. */
    absences: com.manbitna.app.api.AbsenceNoticesApi? = null,
    /** 066: the changed lessons of the guardian's children. */
    changes: FamilyChangeCardsModel? = null,
    onOpenChangedWeek: (studentId: String) -> Unit = {},
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current

    // The school row opens the account, and the context switch when there is another school or role (as the office home).
    var menu by remember { mutableStateOf(false) }
    if (menu && onSwitchContext != null) {
        MbBottomSheet(onDismiss = { menu = false }, title = data.personName.trim()) {
            MbListCard(Modifier.padding(space.s4)) {
                MbListRow(
                    primary = stringResource(R.string.nav_account),
                    secondary = data.schoolName,
                    icon = R.drawable.ic_user,
                    chevron = true,
                    showDivider = true,
                    onClick = { menu = false; onOpenAccount() },
                )
                MbListRow(
                    primary = stringResource(R.string.nav_switch_context),
                    icon = R.drawable.ic_refresh_cw,
                    chevron = true,
                    showDivider = false,
                    onClick = { menu = false; onSwitchContext() },
                )
            }
        }
    }
    Column(modifier.fillMaxSize().background(colors.bg)) {
    // The green stays under the status bar when the page scrolls, as on the office home.
    MbStatusBarBand()
    MbNoStretch { LazyColumn(
        modifier = Modifier.weight(1f).consumeWindowInsets(WindowInsets.statusBars),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        item(key = "band") { FamilyBand(data, onSelectChild, { if (onSwitchContext == null) onOpenAccount() else menu = true }, logo, onSearch) }
        // 059 SC-001: first under the children, so that it is in reach however many invitations wait.
        val child = data.selectedChildId
        if (absences != null && child != null) item(key = "report-absence-$child") {
            com.manbitna.app.absencenotices.ReportAbsenceButton(
                absences, child, Modifier.padding(horizontal = space.s4), data.childName.takeIf { data.children.size > 1 },
            )
        }
        onOpenCard?.let { openCard ->
            item(key = "attendance-card") {
                MbButton(
                    text = stringResource(R.string.attendance_card_my),
                    onClick = openCard,
                    variant = MbButtonVariant.Tinted,
                    size = MbButtonSize.Wide,
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }
        }
        if (data.unavailable) {
            item(key = "problem") {
                MbBanner(
                    kind = MbBannerKind.Warning,
                    text = stringResource(R.string.android_family_unavailable),
                    actionLabel = stringResource(R.string.sync_retry).takeIf { onRetry != null },
                    onAction = onRetry,
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }
        }
        val card: @Composable (ChildItem, Modifier) -> Unit = { item, modifier ->
            val childName = data.children.firstOrNull { it.studentId == item.studentId }?.name
            if (presence != null) com.manbitna.app.presence.GuardianItemCard(item, childName, presence, { onOpenChildItem(item.noticeId) }, modifier)
            else ChildItemCard(item, childName, { onOpenChildItem(item.noticeId) }, modifier)
        }
        // Only what cannot wait goes above the child's day (005 FR-033).
        val (requests, notes) = childItems.partition { it.itemType == com.manbitna.app.presence.PRESENCE_ITEM_TYPE }
        val (urgent, waiting) = requests.partition { it.urgent }
        items(urgent, key = { "child-item-${it.noticeId}" }) { card(it, Modifier.padding(horizontal = space.s4)) }
        items(changes?.cards.orEmpty(), key = { "change-${it.studentId}" }) {
            FamilyChangeCard(requireNotNull(changes), it, onOpenChangedWeek, Modifier.padding(horizontal = space.s4))
        }
        item(key = "today") { FamilyTodayCard(data, onOpenAttendance, Modifier.padding(horizontal = space.s4)) }
        item(key = "actions") {
            Column(Modifier.padding(horizontal = space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                    verticalArrangement = Arrangement.spacedBy(space.s2),
                    maxItemsInEachRow = 3,
                ) {
                    // Dial only the school's own number, when the school supplied one (015 FR-040).
                    if (dialTarget(data.schoolPhone) != null && onCall != null) {
                        ActionTile(R.drawable.ic_phone, stringResource(R.string.family_action_call), { onCall(requireNotNull(data.schoolPhone)) }, Modifier.weight(1f))
                    }
                    // Straight to a private enquiry for the selected child, not to the inbox list; not where the school takes none.
                    if (mayAsk) onMessageSchool?.let { ActionTile(R.drawable.ic_message_circle, stringResource(R.string.family_action_message), it, Modifier.weight(1f)) }
                    onOpenProfile?.let { open ->
                        val label = stringResource(if (data.role == "guardian") R.string.android_family_records else R.string.android_my_school_record)
                        ActionTile(R.drawable.ic_user, label, open, Modifier.weight(1f))
                    }
                    onOpenStatement?.let { open ->
                        ActionTile(R.drawable.ic_wallet, stringResource(R.string.tuition_statement_title), open, Modifier.weight(1f))
                    }
                    // The selected child's memorization and results, or the learner's own (029 FR-031), as the web's homes link them.
                    onOpenProgress?.let { open ->
                        ActionTile(R.drawable.ic_book_open, stringResource(R.string.progress_open), open, Modifier.weight(1f))
                    }
                }
                // Under the child's day (012 FR-023): the person's own supervisions, what waits for an answer about any
                // child, then the answered invitations, one line each. 173 adds its announced absences here.
                activities?.let { com.manbitna.app.activities.SupervisionCards(it, data.monthNames, onOpenSupervision) }
                waiting.forEach { card(it, Modifier) }
                val others = @Composable { notes.forEach { card(it, Modifier) } }
                if (activities == null) others() else com.manbitna.app.activities.FamilyActivityCards(activities, data.monthNames, onOpenChildItem, others)
            }
        }
        data.notice?.let { n ->
            item(key = "notice") {
                Column(
                    Modifier
                        .padding(horizontal = space.s4)
                        .mbCard()
                        .padding(horizontal = space.s4, vertical = 14.dp),
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        if (n.unread) Box(Modifier.size(8.dp).clip(CircleShape).background(colors.secondUi))
                        BasicText(
                            stringResource(if (n.unread) R.string.family_notice_new else R.string.family_notice_title),
                            modifier = Modifier.weight(1f),
                            style = type.small.copy(color = colors.mainText, fontWeight = FontWeight(600)),
                        )
                        n.published?.let { BasicText(formatShortDate(it, data.language, data.monthNames, digits), style = type.small.copy(color = colors.fg2)) }
                    }
                    BasicText(
                        n.summary,
                        style = type.body.copy(color = colors.fg),
                        maxLines = 4,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                    Row(Modifier.fillMaxWidth().padding(top = 10.dp)) {
                        Spacer(Modifier.weight(1f))
                        MbButton(
                            text = stringResource(R.string.family_notice_open),
                            onClick = { onOpenMessages(n.id) },
                            variant = MbButtonVariant.Tinted,
                        )
                    }
                }
            }
        }
        item(key = "next") {
            val firstDay = data.nextSessions.firstOrNull()?.sessionDate
            val day = firstDay?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
            Column(
                Modifier
                    .padding(horizontal = space.s4)
                    .mbCard()
                    .padding(horizontal = space.s4, vertical = 14.dp),
            ) {
                if (day == null) {
                    BasicText(stringResource(R.string.family_no_next_sessions), style = type.body.copy(color = colors.fg2))
                } else {
                    BasicText(
                        stringResource(R.string.family_next_sessions_title, formatDayDate(day, data.language, data.monthNames, digits)),
                        modifier = Modifier.semantics { heading() },
                        style = type.heading.copy(color = colors.fg),
                    )
                    data.nextSessions.filter { it.sessionDate == firstDay }.forEachIndexed { i, s ->
                        if (i > 0) Box(Modifier.fillMaxWidth().height(space.hair).background(colors.line))
                        Row(
                            Modifier.fillMaxWidth().defaultMinSize(minHeight = 54.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(space.s3),
                        ) {
                            BasicText(
                                timeRange(s.startTime, s.endTime, digits),
                                modifier = Modifier.width(96.dp),
                                style = type.small.copy(color = colors.fg2, fontWeight = FontWeight(600)),
                            )
                            Column(Modifier.weight(1f)) {
                                BasicText(s.group.label, style = type.bodyStrong.copy(color = colors.fg), maxLines = 1, overflow = TextOverflow.Ellipsis)
                                listOfNotNull(s.room?.name, s.teacher?.name).takeIf { it.isNotEmpty() }?.let { places ->
                                    BasicText(places.joinToString(" · "), style = type.small.copy(color = colors.fg2), maxLines = 2)
                                }
                                // 039 FR-017/018: an extra session says so, with its type and the teacher's note to pupils.
                                s.extraSession?.takeIf { s.extra && s.status != "cancelled" }?.let { extra ->
                                    com.manbitna.app.extrasessions.ExtraSessionChip(Modifier.padding(top = 4.dp))
                                    BasicText(listOfNotNull(extra.type, extra.note).joinToString(" · "), style = type.small.copy(color = colors.fg2), maxLines = 3)
                                }
                            }
                        }
                    }
                }
            }
        }
        item(key = "end") { Spacer(Modifier.height(space.s6)) }
    } }
    }
}

/**
 * Today and the week so far for one child (or the student's own record): today's mark with the
 * arrival session, the week's counts and the week strip. The home and the attendance tab share it;
 * [onOpenAttendance] adds the "all attendance" link (the home only).
 */
@Composable
fun FamilyTodayCard(data: FamilyHomeData, onOpenAttendance: (() -> Unit)?, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val words = attendanceWords()
    val digits = LocalMbDigits.current
    val byDay = remember(data.entries) { entriesByDay(data.entries) }
    val sessionDays = remember(data.weekSessions) {
        data.weekSessions.filter { it.status != "cancelled" }.mapNotNull { runCatching { LocalDate.parse(it.sessionDate) }.getOrNull() }.toSet()
    }
    Column(
        modifier
            .mbCard()
            // The band names the child (switcher or greeting); screen readers still hear whose day it is.
            .semantics { contentDescription = data.childName }
            .padding(horizontal = space.s4, vertical = 14.dp),
    ) {
        Overline(stringResource(R.string.family_today_overline, formatDayDate(data.today, data.language, data.monthNames, digits)))
        val todayEntries = byDay[data.today].orEmpty()
        val todayMark = dayMark(todayEntries)
        val status = todayStatus(todayEntries, data.todaySessions, data.unavailable)
        Row(
            Modifier.padding(top = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            when (status) {
                TodayStatus.Marked -> {
                    MbStatusChip(kind = todayMark.statusKind(), label = words.labelOf(todayMark))
                    arrivalEntry(todayEntries)?.let { e ->
                        BasicText(
                            e.startTime?.takeIf { it.isNotBlank() }
                                ?.let { time -> stringResource(R.string.family_today_detail, e.groupLabel, isolate(digits.format(time))) }
                                ?: e.groupLabel,
                            style = type.body.copy(color = colors.fg),
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
                // A scheduled class whose mark is not released: never read as absent or present.
                TodayStatus.NotPublished -> {
                    MbStatusChip(kind = null.statusKind(), label = stringResource(R.string.family_not_published_short))
                    BasicText(stringResource(R.string.family_today_not_published), style = type.body.copy(color = colors.fg2), modifier = Modifier.weight(1f))
                }
                // A closure, a rest day or a cancelled class: nothing was scheduled, so nothing is missing.
                TodayStatus.NoClass -> BasicText(stringResource(R.string.family_today_no_class), style = type.body.copy(color = colors.fg), modifier = Modifier.weight(1f))
                TodayStatus.Loading -> MbSkeleton(rows = 1, modifier = Modifier.weight(1f))
                TodayStatus.Unavailable -> BasicText(stringResource(R.string.android_family_unavailable), style = type.body.copy(color = colors.fg2), modifier = Modifier.weight(1f))
            }
        }
        Rule()
        val weekMarks = data.weekDays.filter { !it.isAfter(data.today) }.map { dayMark(byDay[it].orEmpty()) }
        val counts = MbMarkCounts.of(weekMarks.filterNotNull())
        Row(verticalAlignment = Alignment.CenterVertically) {
            Overline(stringResource(R.string.family_this_week), Modifier.weight(1f))
            BasicText(
                MbAttendanceMark.entries.filter { counts.of(it) > 0 }
                    .joinToString(" · ") { "${isolate(digits.format(counts.of(it)))} ${words.labelOf(it)}" },
                style = type.small.copy(color = colors.fg2),
            )
        }
        val sessionsKnown = data.todaySessions != null
        MbWeekStrip(
            days = data.weekDays.map { day ->
                val mark = dayMark(byDay[day].orEmpty())
                MbWeekDay(
                    label = if (day == data.today) stringResource(R.string.family_today_short) else weekdayName(day, data.language),
                    mark = mark,
                    word = when {
                        mark != null -> words.labelOf(mark)
                        day.isAfter(data.today) -> "–"
                        sessionsKnown && day !in sessionDays -> stringResource(R.string.android_family_no_class_short)
                        else -> stringResource(R.string.family_not_published_short)
                    },
                    isToday = day == data.today,
                )
            },
            modifier = Modifier.padding(top = 10.dp),
        )
        onOpenAttendance?.let { openAll ->
            MbButton(
                text = stringResource(R.string.family_all_attendance),
                onClick = openAll,
                variant = MbButtonVariant.Quiet,
                modifier = Modifier.padding(top = space.s2),
            )
        }
    }
}

/**
 * The band of the attendance and week tabs: the guardian's children as a switcher when there are
 * several, otherwise the one name it is about, whole (015 FR-035; iOS `FamilyBand`).
 */
@Composable
fun FamilySubjectBand(name: String, children: List<ChildSummary>, selectedId: String?, onSelect: (String) -> Unit) {
    val colors = LocalMbColors.current
    MbHeaderBand(bottomPadding = LocalMbSpacing.current.s4) {
        if (children.size > 1) {
            MbBandMeta(stringResource(R.string.section_child_chooser))
            MbChildSwitcher(
                children = children.map { MbChild(it.studentId, it.name.trim()) },
                selectedId = selectedId,
                onSelect = onSelect,
                modifier = Modifier.padding(top = LocalMbSpacing.current.s2),
            )
        } else {
            BasicText(name.trim(), modifier = Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = colors.onMain))
        }
    }
}

@Composable
private fun FamilyBand(data: FamilyHomeData, onSelectChild: (String) -> Unit, onOpenAccount: () -> Unit, logo: @Composable () -> Unit, onSearch: (() -> Unit)? = null) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    MbHeaderBand {
        // The school row of the green band, as on the office home (028 M02); no role line, the greeting names the person.
        MbBandIdentity(
            schoolName = data.schoolName,
            roleAndPerson = "",
            onClick = onOpenAccount,
            logo = logo,
            modifier = Modifier.padding(top = space.s1, bottom = space.s2),
            search = onSearch,
        )
        // The stored names, whole: the first word of «عبد الرحمن» and «عبد الله» is the same (015 FR-035).
        val fullName = data.personName.trim()
        Row(Modifier.padding(top = space.s2), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s3)) {
            BasicText(
                stringResource(if (data.now.hour < 12) R.string.greeting_morning else R.string.greeting_evening, fullName),
                modifier = Modifier.weight(1f).semantics { heading() },
                style = type.title.copy(color = colors.onMain),
            )
            // The account under the person's picture (051 FR-006): the same as the school row above.
            MbBandButton(icon = R.drawable.ic_user, contentDescription = stringResource(R.string.nav_account), onClick = onOpenAccount)
        }
        MbBandMeta(
            if (data.role == "guardian" && data.children.isNotEmpty()) {
                // Generated gendered strings keep the selector as argument 1 (i18n-export).
                stringResource(
                    if (data.formOfAddress == "f") R.string.family_guardian_of_female else R.string.family_guardian_of_male,
                    data.formOfAddress.orEmpty(),
                    joinNames(data.children.map { it.name.trim() }),
                )
            } else {
                roleLabel(data.role, data.formOfAddress)
            },
            maxLines = Int.MAX_VALUE,
        )
        if (data.children.size > 1) {
            MbChildSwitcher(
                children = data.children.map { MbChild(it.studentId, it.name.trim()) },
                selectedId = data.selectedChildId,
                onSelect = onSelectChild,
                modifier = Modifier.padding(top = 14.dp),
            )
        }
    }
}

/** "إلياس وسعاد", "A and B and C" in the app language. */
@Composable
private fun joinNames(names: List<String>): String {
    var joined = names.firstOrNull().orEmpty()
    names.drop(1).forEach { joined = stringResource(R.string.list_pair, joined, it) }
    return joined
}

@Composable
private fun Overline(text: String, modifier: Modifier = Modifier) {
    BasicText(text, modifier = modifier, style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2, fontWeight = FontWeight(500)))
}

@Composable
private fun Rule() {
    val colors = LocalMbColors.current
    Box(Modifier.fillMaxWidth().padding(vertical = 9.dp).height(LocalMbSpacing.current.hair).background(colors.line))
}

@Composable
private fun ActionTile(@DrawableRes icon: Int, label: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Column(
        modifier = modifier
            .mbCard()
            .clickable(role = Role.Button, onClick = onClick)
            .defaultMinSize(minHeight = 88.dp)
            .padding(horizontal = 2.dp, vertical = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(7.dp),
    ) {
        Box(
            Modifier.size(38.dp).clip(RoundedCornerShape(12.dp)).background(colors.mainTint),
            contentAlignment = Alignment.Center,
        ) {
            Icon(painterResource(icon), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(20.dp))
        }
        BasicText(label, style = type.bodyStrong.copy(color = colors.fg, textAlign = TextAlign.Center))
    }
}
