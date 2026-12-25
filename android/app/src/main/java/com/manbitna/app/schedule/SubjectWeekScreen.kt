package com.manbitna.app.schedule

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.SubjectKind
import com.manbitna.app.api.WeekSubject
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.weekdayName
import java.time.LocalDate
import kotlinx.coroutines.CancellationException

/**
 * 019 US1 to US3: the week of one group, teacher, room or student, as on the web. The office can
 * switch to an open draft read as that week; the week links to the other subjects the viewer may
 * open; overlapping sessions carry the overlap word; holidays and closures are listed under the
 * table. A refused or unknown subject reads as unavailable, never as an empty week.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SubjectWeekScreen(
    vm: SubjectWeekViewModel,
    subject: WeekSubject,
    office: Boolean,
    today: LocalDate,
    week: LocalDate? = null,
    weekendDays: List<Int> = emptyList(),
    arabicIndic: Boolean = false,
    monthNames: String? = null,
    loadHeading: suspend () -> SubjectHeading? = { null },
    onOpenSubject: (WeekSubject) -> Unit = {},
    onOpenSession: ((com.manbitna.app.api.SessionView) -> Unit)? = null,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val language = uiLanguage()
    val digits = if (arabicIndic) MbDigits(arabicIndic = true) else LocalMbDigits.current
    var weekOffset by rememberSaveable(subject) { mutableIntStateOf(0) }
    var draftId by rememberSaveable(subject) { mutableStateOf<String?>(null) }
    var attempt by rememberKept("subject-attempt", subject) { mutableIntStateOf(0) }
    var heading by rememberKept("subject-heading", subject) { mutableStateOf<SubjectHeading?>(null) }
    val weekDays = remember(week, today, weekendDays, weekOffset) {
        schoolWeekDays(week ?: today, weekendDays).map { it.plusDays(7L * weekOffset) }
    }

    LoadEffect("subject-context", vm, subject, office) {
        vm.loadContext(office)
        try {
            heading = loadHeading()
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            markFailed()
        }
    }
    LoadEffect("subject-week", vm, subject, weekDays, draftId, attempt) {
        if (!vm.load(subject, weekDays.first().toString(), weekDays.last().plusDays(1).toString(), draftId)) markFailed()
    }

    val title = heading?.name?.let { name ->
        when (subject.kind) {
            SubjectKind.Group -> stringResource(R.string.subject_week_title_group, name)
            SubjectKind.Teacher -> stringResource(R.string.subject_week_title_teacher, name)
            SubjectKind.Room -> stringResource(R.string.subject_week_title_room, name)
            SubjectKind.Student -> stringResource(R.string.subject_week_title_student, name)
        }
    } ?: stringResource(R.string.subject_timetable_action)
    val draft = vm.drafts.firstOrNull { it.id == draftId }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = title,
            subtitle = draft?.let { stringResource(R.string.subject_week_draft) + " · " + it.label },
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        vm.problem?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = problemText(p),
                actionLabel = stringResource(R.string.sync_retry),
                onAction = { attempt++ },
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            )
        }
        Column(
            modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(top = space.s3, bottom = space.s6),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (heading?.active == false) {
                MbBanner(
                    kind = MbBannerKind.Info,
                    text = stringResource(R.string.subject_week_inactive),
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }
            // The office's version switch: the timetable in force, then each open draft (FR-013).
            if (office && vm.drafts.isNotEmpty()) {
                MbSectionHeader(text = stringResource(R.string.subject_week_versions))
                FlowRow(
                    modifier = Modifier.padding(horizontal = space.s4),
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                    verticalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    MbButton(
                        stringResource(R.string.subject_week_in_force),
                        { draftId = null },
                        variant = if (draftId == null) MbButtonVariant.Primary else MbButtonVariant.Secondary,
                    )
                    vm.drafts.forEach { d ->
                        val start = runCatching { LocalDate.parse(d.effectiveFrom) }.getOrNull()
                        MbButton(
                            stringResource(
                                R.string.subject_week_draft_label,
                                d.label,
                                start?.let { formatShortDate(it, language, monthNames, digits) } ?: d.effectiveFrom,
                            ),
                            {
                                // A draft that starts after the week shown opens on its own first week.
                                if (start != null && start > weekDays.last()) {
                                    weekOffset += ((start.toEpochDay() - weekDays.first().toEpochDay()) / 7).toInt()
                                }
                                draftId = d.id
                            },
                            variant = if (draftId == d.id) MbButtonVariant.Primary else MbButtonVariant.Secondary,
                        )
                    }
                }
            }
            WeekNavigator(
                label = stringResource(
                    R.string.schedule_week_label,
                    formatShortDate(weekDays.first(), language, monthNames, digits),
                    formatShortDate(weekDays.last(), language, monthNames, digits),
                ),
                onPrevious = { weekOffset-- },
                onNext = { weekOffset++ },
                onCurrent = { weekOffset = 0 }.takeIf { weekOffset != 0 },
                modifier = Modifier.padding(horizontal = space.s4),
            )
            when {
                vm.sessions.isNotEmpty() -> SessionWeekTable(
                    sessions = vm.sessions,
                    days = weekDays,
                    today = today,
                    weekendDays = weekendDays,
                    monthNames = monthNames,
                    digits = digits,
                    markOverlaps = true,
                    // A draft's lessons are not dated sessions yet, so nothing opens from them.
                    onOpenSession = onOpenSession.takeIf { draftId == null },
                    modifier = Modifier.padding(horizontal = space.s4),
                    selectedDay = week,
                )
                vm.answer == Answer.Received -> MbEmptyState(text = stringResource(R.string.subject_week_empty))
                vm.answer == Answer.Unavailable -> MbEmptyState(text = stringResource(R.string.android_schedule_unavailable))
                else -> MbSkeleton(rows = 4, modifier = Modifier.padding(horizontal = space.s4))
            }
            // Holidays and closures of the programmes this subject meets in.
            vm.days.filter { it.exceptions.isNotEmpty() }.forEach { day ->
                val date = runCatching { LocalDate.parse(day.date) }.getOrNull() ?: return@forEach
                MbListRow(
                    primary = day.exceptions.joinToString(" · ") { it.name },
                    secondary = "${weekdayName(date, language)} ${formatShortDate(date, language, monthNames, digits)}",
                )
            }
            // The other weeks this one leads to, each said to be a group, a teacher or a room (048 FR-020).
            val links = subjectLinks(vm.sessions, if (office) null else vm.linkableGroups, office).filter { it.first != subject }
            if (links.isNotEmpty()) {
                MbSectionHeader(text = stringResource(R.string.subject_week_other))
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    links.forEachIndexed { i, (target, name) ->
                        val (kind, icon) = when (target.kind) {
                            SubjectKind.Teacher -> R.string.timetable_field_teacher to R.drawable.ic_user
                            SubjectKind.Room -> R.string.timetable_field_room to R.drawable.ic_school
                            else -> R.string.timetable_field_group to R.drawable.ic_users
                        }
                        MbListRow(
                            primary = name, secondary = stringResource(kind), icon = icon, chevron = true,
                            showDivider = i < links.lastIndex, onClick = { onOpenSubject(target) },
                        )
                    }
                }
            }
        }
    }
}
