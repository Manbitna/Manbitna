package com.manbitna.app.home

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.AttendanceToday
import com.manbitna.app.api.Decision
import com.manbitna.app.api.Fees
import com.manbitna.app.api.GroupTiles
import com.manbitna.app.api.InfoLine
import com.manbitna.app.api.LastNotice
import com.manbitna.app.api.Target
import com.manbitna.app.api.Timeline
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.moneyText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate
import java.time.OffsetDateTime

/** The card every home block sits in (012 FR-044 to FR-051): a heading, then its content. */
@Composable
internal fun MbHomeBlock(title: String, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Column(
        modifier.fillMaxWidth().mbCard().padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        BasicText(title, modifier = Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = colors.fg))
        content()
    }
}

@Composable
private fun Body(text: String, muted: Boolean = false, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    BasicText(text, modifier, style = LocalMbType.current.body.copy(color = if (muted) colors.fg2 else colors.fg))
}

@Composable
private fun Small(text: String, modifier: Modifier = Modifier) {
    BasicText(text, modifier, style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2))
}

/** A "see all" style link: 48 dp tall, the school text colour. */
@Composable
internal fun MbHomeLink(text: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    Box(
        modifier.defaultMinSize(minWidth = 48.dp, minHeight = 48.dp).clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.CenterStart,
    ) {
        BasicText(text, style = LocalMbType.current.bodyStrong.copy(color = colors.mainText))
    }
}

/** The names of a list, then how many more there are (012 FR-049). */
@Composable
private fun namesAndMore(names: List<String>, total: Int, separator: String): String {
    val more = total - names.size
    val digits = LocalMbDigits.current
    return buildString {
        append(names.joinToString(separator))
        if (more > 0) {
            if (isNotEmpty()) append(separator)
            append(digits.format(stringResource(R.string.home_and_more_people, more)))
        }
    }
}

@Composable
private fun decisionDetail(d: Decision): String {
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    return when (d.id) {
        "uncovered" -> d.first?.let {
            stringResource(R.string.home_decision_uncovered_first, it.groupName, isolate(digits.format("${it.start}–${it.end}")))
        } ?: stringResource(R.string.home_decision_uncovered_some)
        "registers" -> d.oldest?.let {
            val date = runCatching { LocalDate.parse(it.date) }.getOrNull()
            stringResource(
                R.string.home_decision_registers_oldest,
                it.session.groupName,
                date?.let { day -> formatShortDate(day, language, null, digits) } ?: it.date,
                isolate(digits.format("${it.session.start}–${it.session.end}")),
            )
        }.orEmpty()
        else -> namesAndMore(d.names, d.count, " · ")
    }
}

private fun decisionTitle(id: String): Int = when (id) {
    "uncovered" -> R.string.home_decision_uncovered
    "registers" -> R.string.home_decision_registers
    else -> R.string.home_decision_enrolment
}

private fun decisionAction(id: String): Int = when (id) {
    "uncovered" -> R.string.home_decision_uncovered_action
    "registers" -> R.string.home_decision_registers_action
    else -> R.string.home_decision_enrolment_action
}

/**
 * What needs the viewer now (012 FR-044, FR-045, FR-048): the rows the server sent, in its order, the filled
 * action on the row it marked `primary`, or the calm sentence. The client never recounts anything.
 */
@Composable
internal fun MbDecisionList(
    decisions: List<Decision>,
    calm: Boolean,
    onAction: (Target) -> Unit,
    onRemind: (String) -> Unit,
    modifier: Modifier = Modifier,
    calmDetail: String? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    MbHomeBlock(stringResource(R.string.home_decisions_title), modifier) {
        if (calm || decisions.isEmpty()) {
            Body(stringResource(R.string.home_decisions_calm))
            calmDetail?.let { Small(it) }
        }
        decisions.forEach { d ->
            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                // One announcement for TalkBack: the count and what it counts, then the buttons.
                Row(Modifier.semantics(mergeDescendants = true) {}, horizontalArrangement = Arrangement.spacedBy(space.s3), verticalAlignment = Alignment.Top) {
                    MbStatusChip(if (d.overdue) MbStatusKind.Late else MbStatusKind.Neutral, digits.format(d.count))
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        BasicText(stringResource(decisionTitle(d.id)), style = LocalMbType.current.bodyStrong.copy(color = colors.fg))
                        // Overdue is said in words too (web flag, iPhone chip), not by the count's colour alone (022 FR-017).
                        if (d.overdue) MbStatusChip(MbStatusKind.Late, stringResource(R.string.tuition_status_overdue))
                        decisionDetail(d).takeIf { it.isNotEmpty() }?.let { Small(it) }
                        if (d.id == "enrolment" && d.unverifiedGuardians > 0) {
                            Small(digits.format(stringResource(R.string.home_decision_enrolment_unverified, d.unverifiedGuardians)))
                        }
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                    MbButton(
                        text = stringResource(decisionAction(d.id)),
                        onClick = { onAction(d.action) },
                        variant = if (d.primary) MbButtonVariant.Primary else MbButtonVariant.Secondary,
                    )
                    d.remindSessionId?.let { id ->
                        MbButton(
                            text = stringResource(R.string.home_remind),
                            onClick = { onRemind(id) },
                            variant = MbButtonVariant.Tinted,
                        )
                    }
                }
            }
        }
    }
}

/** One quiet information line with its link: the notice reach, the contracts ending (012 FR-049). */
@Composable
internal fun MbInfoLine(info: InfoLine, onAction: (Target) -> Unit, modifier: Modifier = Modifier) {
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val text = when (info.id) {
        "notice" -> "${stringResource(R.string.home_decision_notice)}: ${digits.format(info.unread)} · " +
            stringResource(R.string.home_notice_read, digits.format(info.opened), digits.format(info.families))
        else -> {
            val date = info.firstEndsOn?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
                ?.let { formatShortDate(it, language, null, digits) }.orEmpty()
            val first = stringResource(R.string.home_info_contract, info.firstName.orEmpty(), date)
            "${stringResource(R.string.home_decision_contracts)}: " + namesAndMore(listOf(first), info.total, " · ")
        }
    }
    val label = stringResource(if (info.id == "notice") R.string.home_decision_notice_action else R.string.home_decision_contracts_action)
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Body(text, muted = true)
        MbHomeLink(label, { onAction(info.action) })
    }
}

/** Today's marks across the school: the figure, the stacked bar and the counts with their words. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun MbTodayMarks(marks: AttendanceToday, onAction: (Target) -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val digits = LocalMbDigits.current
    val space = LocalMbSpacing.current
    val total = maxOf(marks.expected, marks.marked)
    MbHomeBlock(stringResource(R.string.home_marks_title), modifier) {
        if (marks.marked == 0) Body(stringResource(R.string.home_marks_empty), muted = true)
        Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.Bottom) {
            BasicText(digits.format(marks.present), style = LocalMbType.current.display.copy(color = colors.fg))
            Body(stringResource(R.string.home_marks_of, digits.format(total)), muted = true, modifier = Modifier.padding(bottom = 6.dp))
        }
        val parts = listOf(
            marks.present to colors.present, marks.late to colors.late,
            marks.absent to colors.absent, marks.excused to colors.excused,
        )
        // A bar is decoration: every figure is also written below, so no colour is the only signal.
        Row(Modifier.fillMaxWidth().height(10.dp).clip(RoundedCornerShape(5.dp)).background(colors.surface)) {
            parts.filter { it.first > 0 }.forEach { (count, color) ->
                Box(Modifier.weight(count.toFloat()).height(10.dp).background(color))
            }
            val rest = (maxOf(total, 1) - parts.sumOf { it.first }).coerceAtLeast(0)
            if (rest > 0) Box(Modifier.weight(rest.toFloat()).height(10.dp))
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
            MbStatusChip(MbStatusKind.Present, "${stringResource(R.string.mark_present)} ${digits.format(marks.present)}")
            MbStatusChip(MbStatusKind.Late, "${stringResource(R.string.mark_late)} ${digits.format(marks.late)}")
            MbStatusChip(MbStatusKind.Absent, "${stringResource(R.string.mark_absent)} ${digits.format(marks.absent)}")
            MbStatusChip(MbStatusKind.Excused, "${stringResource(R.string.mark_excused_short)} ${digits.format(marks.excused)}")
        }
        Small(digits.format(stringResource(R.string.home_marks_unexcused, marks.absent)))
        if (marks.expected > 0) Small(stringResource(R.string.home_marks_hint))
        Row(horizontalArrangement = Arrangement.spacedBy(space.s4)) {
            MbHomeLink(stringResource(R.string.home_details), { onAction(marks.detailsTarget) })
            MbHomeLink(stringResource(R.string.home_marks_absent_list), { onAction(marks.absentTarget) })
        }
    }
}

/** The rest of today's sessions with the "now" marker between what is over and what is next. */
@Composable
internal fun MbTimeline(timeline: Timeline, onAction: (Target) -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val digits = LocalMbDigits.current
    val space = LocalMbSpacing.current
    MbHomeBlock(stringResource(R.string.home_timeline_title), modifier) {
        if (timeline.done > 0) {
            Body(digits.format(stringResource(R.string.home_timeline_done, timeline.done)), muted = true)
            if (timeline.doneGroups.isNotEmpty()) {
                val more = timeline.done - timeline.doneGroups.size
                Small(
                    timeline.doneGroups.joinToString("، ") +
                        if (more > 0) "، " + digits.format(stringResource(R.string.home_and_more_groups, more)) else "",
                )
            }
        }
        MbStatusChip(MbStatusKind.Neutral, stringResource(R.string.home_now, isolate(digits.format(timeline.now))))
        if (timeline.upcoming.isEmpty()) Body(stringResource(R.string.home_timeline_empty), muted = true)
        timeline.upcoming.forEach { s ->
            Row(horizontalArrangement = Arrangement.spacedBy(space.s3), verticalAlignment = Alignment.Top) {
                BasicText(
                    isolate(digits.format("${s.start}–${s.end}")),
                    style = LocalMbType.current.bodyStrong.copy(color = colors.fg2),
                    modifier = Modifier.defaultMinSize(minWidth = 92.dp),
                )
                Column(Modifier.weight(1f)) {
                    BasicText(s.groupName, style = LocalMbType.current.bodyStrong.copy(color = colors.fg))
                    listOfNotNull(s.room, s.teacherName).joinToString(" · ").takeIf { it.isNotEmpty() }?.let { Small(it) }
                }
            }
        }
        val more = stringResource(R.string.home_open_today) +
            if (timeline.upcomingTotal > timeline.upcoming.size) " (${digits.format(timeline.upcomingTotal)})" else ""
        MbHomeLink(more, { onAction(timeline.target) })
    }
}

/** The groups with their seats: a bar only when a capacity is set, since no capacity would look full. */
@Composable
internal fun MbGroupTiles(groups: GroupTiles, onAction: (Target) -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val digits = LocalMbDigits.current
    val space = LocalMbSpacing.current
    MbHomeBlock(stringResource(R.string.groups_title), modifier) {
        if (groups.total > groups.tiles.size) Small(digits.format(stringResource(R.string.home_groups_count, groups.total)))
        groups.tiles.forEach { g ->
            Column(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).clickable(role = Role.Button) { onAction(g.target) },
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                    BasicText(g.label, Modifier.weight(1f), style = LocalMbType.current.bodyStrong.copy(color = colors.fg))
                    if (g.full) MbStatusChip(MbStatusKind.Late, stringResource(R.string.home_groups_full))
                    BasicText(
                        isolate(digits.format(if (g.capacity != null) "${g.enrolled}/${g.capacity}" else "${g.enrolled}")),
                        style = LocalMbType.current.small.copy(color = colors.fg2),
                    )
                }
                g.teacherName?.let { Small(it) }
                g.capacity?.takeIf { it > 0 }?.let { capacity ->
                    val fill = (g.enrolled.toFloat() / capacity).coerceIn(0.02f, 1f)
                    Row(Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(3.dp)).background(colors.surface)) {
                        Box(Modifier.weight(fill).height(6.dp).background(if (g.full) colors.late else colors.main))
                        if (fill < 1f) Box(Modifier.weight(1f - fill))
                    }
                }
            }
        }
        Small(stringResource(R.string.home_groups_seats, isolate(digits.format("${groups.seatsTaken}/${groups.seatsTotal}")), digits.format(groups.groupsFull)))
        MbHomeLink(stringResource(R.string.home_open_groups), { onAction(groups.target) })
    }
}

/** The last notice, quoted, with the way into it. */
@Composable
internal fun MbLastNotice(notice: LastNotice, onAction: (Target) -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    MbHomeBlock(stringResource(R.string.home_notice_title), modifier) {
        BasicText(notice.quote, style = LocalMbType.current.body.copy(color = colors.fg))
        val published = remember(notice.publishedAt) { runCatching { OffsetDateTime.parse(notice.publishedAt).toLocalDate() }.getOrNull() }
        published?.let { Small(formatShortDate(it, uiLanguage(), null, LocalMbDigits.current)) }
        MbHomeLink(stringResource(R.string.home_open_notice), { onAction(notice.target) })
    }
}

/** The tuition figures and the last payments (006 US5). Amounts come in minor units. */
@Composable
internal fun MbFeesBlock(fees: Fees, currency: String, onAction: (Target) -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val digits = LocalMbDigits.current
    val space = LocalMbSpacing.current
    val language = uiLanguage()
    MbHomeBlock(stringResource(R.string.area_tuition_title), modifier) {
        Figure(R.string.tuition_outstanding, moneyText(fees.outstanding, currency), null)
        Figure(
            R.string.tuition_home_overdue, moneyText(fees.overdue, currency),
            if (fees.overdueCharges > 0) "${digits.format(fees.overdueCharges)} · ${digits.format(fees.overduePayers)}" else null,
            tone = if (fees.overdue > 0) MbStatusKind.Late else null,
        )
        Figure(R.string.tuition_summary_collected, moneyText(fees.collectedThisMonth, currency), null)
        MbHomeLink(stringResource(R.string.tuition_home_open), { onAction(fees.overdueTarget) })
        BasicText(
            stringResource(R.string.tuition_home_recent),
            Modifier.semantics { heading() },
            style = LocalMbType.current.bodyStrong.copy(color = colors.fg),
        )
        if (fees.recentPayments.isEmpty()) Body(stringResource(R.string.empty_recent_payments), muted = true)
        fees.recentPayments.forEach { p ->
            val date = runCatching { LocalDate.parse(p.receivedOn) }.getOrNull()?.let { formatShortDate(it, language, null, digits) }.orEmpty()
            Column(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).clickable(role = Role.Button) { onAction(p.target) },
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                    BasicText(p.payerName, Modifier.weight(1f), style = LocalMbType.current.bodyStrong.copy(color = colors.fg))
                    BasicText(moneyText(p.amount, currency), style = LocalMbType.current.bodyStrong.copy(color = colors.fg))
                }
                Small("${paymentKindLabel(p.kind)} · $date")
            }
        }
    }
}

@Composable
internal fun paymentKindLabel(kind: String): String = stringResource(
    when (kind) {
        "cash" -> R.string.tuition_method_cash
        "transfer" -> R.string.tuition_method_transfer
        "reversal" -> R.string.tuition_payment_kind_reversal
        "refund" -> R.string.tuition_payment_kind_refund
        else -> R.string.tuition_payment_kind_payment
    },
)

@Composable
private fun Figure(label: Int, value: String, note: String?, tone: MbStatusKind? = null) {
    val colors = LocalMbColors.current
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Body(stringResource(label), muted = true)
            note?.let { Small(it) }
        }
        BasicText(value, style = LocalMbType.current.heading.copy(color = if (tone == MbStatusKind.Late) colors.late else colors.fg))
    }
}
