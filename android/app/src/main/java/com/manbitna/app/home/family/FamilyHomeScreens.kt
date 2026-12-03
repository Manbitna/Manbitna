package com.manbitna.app.home.family

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import com.manbitna.api.MembershipContext
import com.manbitna.app.R
import com.manbitna.app.api.FamilyEntryDto
import com.manbitna.app.api.SchoolClients
import com.manbitna.app.api.SessionView
import com.manbitna.app.context.roleLabel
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
import com.manbitna.app.ui.components.MbMarkCounts
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbWeekDay
import com.manbitna.app.ui.components.MbWeekStrip
import com.manbitna.app.ui.components.attendanceWords
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.components.statusKind
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.weekdayName
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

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
    val problem: String? = null,
)

/**
 * Guardian home (012 US3, FR-023): school, greeting and child switcher in the band; today's mark
 * with the arrival session, the week strip, actions, the latest notice, the next school day.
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
) {
    val data = rememberFamilyData(
        api = api,
        clients = clients,
        session = session,
        context = context,
        studentId = selectedChild?.studentId,
        language = language,
        loadAttendance = { id, from, to -> clients.attendance.getChildAttendance(id, from, to).entries },
    )
    FamilyHomeContent(
        data = data.copy(children = children, selectedChildId = selectedChild?.studentId, childName = selectedChild?.name.orEmpty()),
        onSelectChild = onSelectChild,
        onOpenAttendance = onOpenAttendance,
        onOpenMessages = onOpenMessages,
        onOpenAccount = onOpenAccount,
        onSwitchContext = onSwitchContext,
        onCall = null,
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
) {
    var ownId by remember(context.membershipId) { mutableStateOf<String?>(null) }
    val data = rememberFamilyData(
        api = api,
        clients = clients,
        session = session,
        context = context,
        studentId = OWN_RECORD,
        language = language,
        loadAttendance = { _, from, to -> clients.attendance.getMyAttendance(from, to).also { ownId = it.student.id }.entries },
        ownStudentId = { ownId },
    )
    FamilyHomeContent(
        data = data.copy(childName = context.personName),
        onSelectChild = {},
        onOpenAttendance = onOpenAttendance,
        onOpenMessages = onOpenMessages,
        onOpenAccount = onOpenAccount,
        onSwitchContext = onSwitchContext,
        onCall = null,
        modifier = modifier,
    )
}

/** Marker for "the signed-in student's own record" in [rememberFamilyData]. */
private const val OWN_RECORD = "me"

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
): FamilyHomeData {
    val zone = remember(context.settings.timezone) { runCatching { ZoneId.of(context.settings.timezone) }.getOrDefault(ZoneId.systemDefault()) }
    val today = remember(zone) { LocalDate.now(zone) }
    val week = remember(today, context.settings.weekendDays) { schoolWeek(today, context.settings.weekendDays) }
    var entries by remember(context.membershipId, studentId) { mutableStateOf<List<FamilyEntryDto>>(emptyList()) }
    var sessions by remember(context.membershipId, studentId) { mutableStateOf<List<SessionView>>(emptyList()) }
    var notice by remember(context.membershipId, studentId) { mutableStateOf<FamilyNotice?>(null) }
    var problem by remember(context.membershipId, studentId) { mutableStateOf<String?>(null) }

    LaunchedEffect(context.membershipId, studentId) {
        val id = studentId ?: return@LaunchedEffect
        problem = null
        // 004 windows are [from, to): the day after the last school day closes the week.
        runCatching { loadAttendance(id, week.first().toString(), week.last().plusDays(1).toString()) }
            .onSuccess { entries = it }
            .onFailure { problem = it.message }
        val sessionsOf = ownStudentId()
        if (sessionsOf != null) {
            runCatching {
                clients.scheduling.getStudentSessions(sessionsOf, today.plusDays(1).toString(), today.plusDays(8).toString())
            }.onSuccess { list -> sessions = list.filter { it.status != "cancelled" } }
        }
        runCatching {
            val child = id.takeUnless { it == OWN_RECORD }
            api.inbox.withSession(session).forMembership(context.membershipId).notices("received", child).items.firstOrNull()
        }.onSuccess { item ->
            notice = item?.let {
                FamilyNotice(
                    id = it.id,
                    summary = it.summary,
                    published = runCatching { java.time.OffsetDateTime.parse(it.publishedAt).atZoneSameInstant(zone).toLocalDate() }.getOrNull(),
                    unread = it.state.value == "not_opened",
                )
            }
        }
    }

    return FamilyHomeData(
        schoolName = context.school.nameAr,
        personName = context.personName,
        formOfAddress = context.person?.formOfAddress,
        role = context.role,
        children = emptyList(),
        selectedChildId = null,
        childName = "",
        today = today,
        now = LocalTime.now(zone),
        weekDays = week,
        entries = entries,
        notice = notice,
        nextSessions = sessions,
        schoolPhone = null,
        language = language,
        monthNames = context.settings.monthNames,
        problem = problem,
    )
}

/** Stateless family home, shared by both loaders and the screenshot tests. */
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
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val words = attendanceWords()
    val byDay = remember(data.entries) { entriesByDay(data.entries) }

    LazyColumn(
        modifier = modifier.fillMaxSize().background(colors.bg),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        item(key = "band") { FamilyBand(data, onSelectChild, onOpenAccount, onSwitchContext) }
        data.problem?.let { text ->
            item(key = "problem") { MbBanner(kind = MbBannerKind.Error, text = text, modifier = Modifier.padding(horizontal = space.s4)) }
        }
        item(key = "today") {
            Column(
                Modifier
                    .padding(horizontal = space.s4)
                    .mbCard()
                    .padding(horizontal = space.s4, vertical = 14.dp),
            ) {
                BasicText(
                    data.childName,
                    modifier = Modifier.semantics { heading() },
                    style = type.heading.copy(color = colors.fg),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Rule()
                Overline(stringResource(R.string.family_today_overline, formatDayDate(data.today, data.language, data.monthNames)))
                val todayEntries = byDay[data.today].orEmpty()
                val todayMark = dayMark(todayEntries)
                Row(
                    Modifier.padding(top = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    if (todayEntries.isEmpty()) {
                        MbStatusChip(kind = null.statusKind(), label = stringResource(R.string.family_not_published_short))
                        BasicText(stringResource(R.string.family_today_not_published), style = type.body.copy(color = colors.fg2))
                    } else {
                        MbStatusChip(kind = todayMark.statusKind(), label = words.labelOf(todayMark))
                        arrivalEntry(todayEntries)?.let { e ->
                            BasicText(
                                stringResource(R.string.family_today_detail, e.groupLabel, isolate(e.startTime.orEmpty())),
                                style = type.body.copy(color = colors.fg),
                            )
                        }
                    }
                }
                Rule()
                val weekMarks = data.weekDays.filter { !it.isAfter(data.today) }.map { dayMark(byDay[it].orEmpty()) }
                val counts = MbMarkCounts.of(weekMarks.filterNotNull())
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Overline(stringResource(R.string.family_this_week), Modifier.weight(1f))
                    BasicText(
                        MbAttendanceMark.entries.filter { counts.of(it) > 0 }
                            .joinToString(" · ") { "${isolate(counts.of(it).toString())} ${words.labelOf(it)}" },
                        style = type.small.copy(color = colors.fg2),
                    )
                }
                MbWeekStrip(
                    days = data.weekDays.map { day ->
                        val mark = dayMark(byDay[day].orEmpty())
                        MbWeekDay(
                            label = if (day == data.today) stringResource(R.string.family_today_short) else weekdayName(day, data.language),
                            mark = mark,
                            word = when {
                                mark != null -> words.labelOf(mark)
                                day.isAfter(data.today) -> "–"
                                else -> stringResource(R.string.family_not_published_short)
                            },
                            isToday = day == data.today,
                        )
                    },
                    modifier = Modifier.padding(top = 10.dp),
                )
                MbButton(
                    text = stringResource(R.string.family_all_attendance),
                    onClick = onOpenAttendance,
                    variant = MbButtonVariant.Quiet,
                    modifier = Modifier.padding(top = space.s2),
                )
            }
        }
        item(key = "actions") {
            Row(Modifier.padding(horizontal = space.s4), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                if (data.schoolPhone != null && onCall != null) {
                    ActionTile(R.drawable.ic_phone, stringResource(R.string.family_action_call), { onCall(data.schoolPhone) }, Modifier.weight(1f))
                }
                ActionTile(R.drawable.ic_message_circle, stringResource(R.string.family_action_message), { onOpenMessages(null) }, Modifier.weight(1f))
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
                        n.published?.let { BasicText(formatShortDate(it, data.language, data.monthNames), style = type.small.copy(color = colors.fg2)) }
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
                        stringResource(R.string.family_next_sessions_title, formatDayDate(day, data.language, data.monthNames)),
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
                                isolate("${s.startTime}–${s.endTime}"),
                                modifier = Modifier.width(96.dp),
                                style = type.small.copy(color = colors.fg2, fontWeight = FontWeight(600)),
                            )
                            Column(Modifier.weight(1f)) {
                                BasicText(s.group.label, style = type.bodyStrong.copy(color = colors.fg), maxLines = 1, overflow = TextOverflow.Ellipsis)
                                s.teacher?.name?.let { BasicText(it, style = type.small.copy(color = colors.fg2), maxLines = 1) }
                            }
                        }
                    }
                }
            }
        }
        item(key = "end") { Spacer(Modifier.height(space.s6)) }
    }
}

@Composable
private fun FamilyBand(data: FamilyHomeData, onSelectChild: (String) -> Unit, onOpenAccount: () -> Unit, onSwitchContext: (() -> Unit)?) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    MbHeaderBand {
        Row(
            Modifier.fillMaxWidth().padding(top = space.s1),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(9.dp),
        ) {
            Icon(painterResource(R.drawable.ic_school), contentDescription = null, tint = colors.onMain, modifier = Modifier.size(24.dp))
            BasicText(
                data.schoolName,
                modifier = Modifier.weight(1f),
                style = type.bodyStrong.copy(color = colors.onMain),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            onSwitchContext?.let {
                MbBandButton(icon = R.drawable.ic_arrow_up_down, contentDescription = stringResource(R.string.nav_switch_context), onClick = it)
            }
            MbBandButton(icon = R.drawable.ic_user, contentDescription = stringResource(R.string.nav_account), onClick = onOpenAccount)
        }
        val firstName = data.personName.trim().substringBefore(' ')
        BasicText(
            stringResource(if (data.now.hour < 12) R.string.greeting_morning else R.string.greeting_evening, firstName),
            modifier = Modifier.padding(top = space.s2).semantics { heading() },
            style = type.title.copy(color = colors.onMain),
        )
        MbBandMeta(
            if (data.role == "guardian" && data.children.isNotEmpty()) {
                // Generated gendered strings keep the selector as argument 1 (i18n-export).
                stringResource(
                    if (data.formOfAddress == "f") R.string.family_guardian_of_female else R.string.family_guardian_of_male,
                    data.formOfAddress.orEmpty(),
                    joinNames(data.children.map { it.name.trim().substringBefore(' ') }),
                )
            } else {
                roleLabel(data.role, data.formOfAddress)
            },
        )
        if (data.children.size > 1) {
            MbChildSwitcher(
                children = data.children.map { MbChild(it.studentId, it.name.trim().substringBefore(' ')) },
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
