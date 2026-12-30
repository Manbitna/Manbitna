package com.manbitna.app.attendance

import com.manbitna.app.ui.timeRange
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.manbitna.app.R
import com.manbitna.app.api.RosterEntry
import com.manbitna.app.api.SessionView
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate

/** A lesson whose register does not exist yet; [roster] is null when the school refused the names. */
data class UpcomingLesson(val session: SessionView, val roster: List<RosterEntry>?)

/** M04's upcoming state: the dated lesson and its pupils, with nothing to mark or scan (028 R3). */
@Composable
internal fun UpcomingLessonContent(
    lesson: UpcomingLesson,
    language: String,
    monthNames: String?,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    onOpenStudent: ((String) -> Unit)? = null,
    /** 038 FR-052: cancel the lesson, or call the guardians and restore it once cancelled; first on the page. */
    sessionActions: (@Composable (String) -> Unit)? = null,
    /** 039: «تعديل» of an extra session, drawn under its facts. */
    extraActions: (@Composable (SessionView) -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val digits = LocalMbDigits.current
    val s = lesson.session
    // The register's other states draw a band under the status bar; this one has a plain bar, so it keeps clear of it.
    Column(modifier.fillMaxSize().background(colors.bg).windowInsetsPadding(WindowInsets.statusBars)) {
        MbTopBar(title = stringResource(R.string.register_title), onBack = onBack, backLabel = stringResource(R.string.action_back))
        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical = space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            Column(Modifier.padding(horizontal = space.s4), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    BasicText(s.group.label, Modifier.weight(1f).semantics { heading() }, style = type.title.copy(color = colors.fg))
                    MbStatusChip(
                        MbStatusKind.Neutral,
                        stringResource(if (s.status == "cancelled") R.string.schedule_chip_cancelled else R.string.session_upcoming),
                        showIcon = false,
                    )
                }
                val date = runCatching { LocalDate.parse(s.sessionDate) }.getOrNull()
                    ?.let { formatDayDate(it, language, monthNames, digits) } ?: s.sessionDate
                BasicText(
                    listOfNotNull(date, timeRange(s.startTime, s.endTime, digits), s.room?.name).joinToString(" · "),
                    style = type.small.copy(color = colors.fg2),
                )
                (s.cover ?: s.teacher)?.name?.let { BasicText(it, style = type.small.copy(color = colors.fg2)) }
                // 039 FR-017: the extra mark and its type; the note to pupils travels with it.
                if (s.extra && s.status != "cancelled") com.manbitna.app.extrasessions.ExtraSessionChip()
                s.extraSession?.let { extra ->
                    BasicText(extra.type, style = type.small.copy(color = colors.fg2))
                    extra.note?.takeIf { it.isNotBlank() }?.let { BasicText(it, style = type.small.copy(color = colors.fg)) }
                }
            }
            sessionActions?.invoke(s.id)
            if (s.extra && s.status != "cancelled") extraActions?.let { Column(Modifier.padding(horizontal = space.s4)) { it(s) } }
            if (s.status != "cancelled") {
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    BasicText(
                        stringResource(R.string.register_not_open_yet),
                        Modifier.padding(space.s4),
                        style = type.body.copy(color = colors.mainText),
                    )
                }
            }
            lesson.roster?.let { pupils ->
                MbSectionHeader(
                    stringResource(R.string.register_roster_title),
                    count = digits.format(pluralStringResource(R.plurals.register_pupils_count, pupils.size, pupils.size)),
                )
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    pupils.forEachIndexed { i, pupil ->
                        MbListRow(
                            primary = pupil.name,
                            icon = R.drawable.ic_user,
                            chevron = onOpenStudent != null,
                            showDivider = i < pupils.lastIndex,
                            onClick = onOpenStudent?.let { open -> { open(pupil.studentId) } },
                        )
                    }
                }
            }
        }
    }
}
