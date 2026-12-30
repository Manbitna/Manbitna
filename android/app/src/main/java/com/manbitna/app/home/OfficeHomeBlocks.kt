package com.manbitna.app.home

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.Decision
import com.manbitna.app.api.Fees
import com.manbitna.app.api.Target
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.moneyText
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.timeRange
import com.manbitna.app.ui.uiLanguage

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

/** 012 FR-021: every home turns from morning to evening at noon, the school's time. */
@Composable
internal fun homeGreeting(hour: Int, name: String): String =
    stringResource(if (hour < 12) R.string.home_greeting_morning else R.string.home_greeting_evening, name)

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
internal fun decisionDetail(d: Decision): String {
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    return when (d.id) {
        "uncovered" -> d.first?.let {
            stringResource(R.string.home_decision_uncovered_first, it.groupName, timeRange(it.start, it.end, digits))
        } ?: stringResource(R.string.home_decision_uncovered_some)
        "registers" -> d.oldest?.let {
            stringResource(
                R.string.home_decision_registers_oldest,
                it.session.groupName,
                schoolDates().day(it.date),
                timeRange(it.session.start, it.session.end, digits),
            )
        }.orEmpty()
        else -> namesAndMore(d.names, d.count, " · ")
    }
}

/** The figures, today's receipts by method and the last payments (012 FR-025, 006 US5). Amounts come in minor units. */
@Composable
internal fun MbFeesBlock(fees: Fees, currency: String, onAction: (Target) -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val digits = LocalMbDigits.current
    val space = LocalMbSpacing.current
    val language = uiLanguage()
    MbHomeBlock(stringResource(R.string.tuition_home_title), modifier) {
        Figure(R.string.tuition_outstanding, moneyText(fees.outstanding, currency), null)
        Figure(
            R.string.tuition_home_overdue, moneyText(fees.overdue, currency),
            if (fees.overdueCharges > 0) "${stringResource(R.string.tuition_charges)}: ${digits.format(fees.overdueCharges)}" else null,
            tone = if (fees.overdue > 0) MbStatusKind.Late else null,
        )
        Figure(R.string.home_fees_collected_month, moneyText(fees.collectedThisMonth, currency), null)
        MbHomeLink(stringResource(R.string.tuition_home_open), { onAction(fees.overdueTarget) })
        // Absent in the answer of a school not updated yet: then nothing is claimed about today.
        fees.todayByMethod?.let { today ->
            Subheading(R.string.home_receipts_today)
            if (today.isEmpty()) Body(stringResource(R.string.home_receipts_none), muted = true)
            today.forEach { Figure(paymentKind(it.method), moneyText(it.amount, currency), null) }
        }
        Subheading(R.string.tuition_home_recent)
        if (fees.recentPayments.isEmpty()) Body(stringResource(R.string.empty_recent_payments), muted = true)
        fees.recentPayments.forEach { p ->
            val date = schoolDates().date(p.receivedOn)
            Column(
                Modifier.fillMaxWidth().defaultMinSize(minHeight = 48.dp).clickable(role = Role.Button) { onAction(p.target) },
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                    BasicText(p.payerName, Modifier.weight(1f), style = LocalMbType.current.bodyStrong.copy(color = colors.fg))
                    BasicText(moneyText(if (p.kind == "refund") -p.amount else p.amount, currency), style = LocalMbType.current.bodyStrong.copy(color = colors.fg))
                }
                Small("${paymentKindLabel(p.kind)} · $date")
            }
        }
    }
}

@Composable
private fun Subheading(text: Int) =
    BasicText(stringResource(text), Modifier.semantics { heading() }, style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg))

@Composable
internal fun paymentKindLabel(kind: String): String = stringResource(paymentKind(kind))

private fun paymentKind(kind: String): Int = when (kind) {
    "cash" -> R.string.tuition_method_cash
    "transfer" -> R.string.tuition_method_transfer
    "reversal" -> R.string.tuition_payment_kind_reversal
    "refund" -> R.string.tuition_payment_kind_refund
    else -> R.string.tuition_payment_kind_payment
}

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
