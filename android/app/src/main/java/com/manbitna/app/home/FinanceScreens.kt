package com.manbitna.app.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.NewPayment
import com.manbitna.app.api.PayerAccount
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.TuitionApi
import com.manbitna.app.api.TuitionCharge
import com.manbitna.app.api.TuitionPayment
import com.manbitna.app.api.TuitionSummary
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.minorUnits
import com.manbitna.app.ui.moneyText
import com.manbitna.app.ui.parseMoney
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

private fun statusLabel(status: String): Int = when (status) {
    "overdue" -> R.string.tuition_status_overdue
    "paid" -> R.string.tuition_status_paid
    "waived" -> R.string.tuition_status_waived
    else -> R.string.tuition_status_due
}

private fun statusKind(status: String): MbStatusKind = when (status) {
    "overdue" -> MbStatusKind.Absent
    "paid" -> MbStatusKind.Present
    "waived" -> MbStatusKind.Excused
    else -> MbStatusKind.Neutral
}

@Composable
private fun dayText(iso: String?): String {
    val day = iso?.let { runCatching { LocalDate.parse(it) }.getOrNull() } ?: return ""
    return formatShortDate(day, uiLanguage(), null, LocalMbDigits.current)
}

/** A figure with its label, the amount in the school's currency. */
@Composable
private fun Figure(label: String, minor: Long, currency: String, late: Boolean = false) {
    val colors = LocalMbColors.current
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        BasicText(label, Modifier.weight(1f), style = LocalMbType.current.body.copy(color = colors.fg2))
        BasicText(moneyText(minor, currency), style = LocalMbType.current.bodyStrong.copy(color = if (late) colors.late else colors.fg))
    }
}

/** One charge: the student and what it is for, what is left to pay, and where it stands. */
@Composable
private fun ChargeRowItem(charge: TuitionCharge, currency: String, onClick: (() -> Unit)?) {
    val due = dayText(charge.nextDueOn)
    MbListRow(
        primary = charge.studentName,
        secondary = listOfNotNull(charge.description, charge.payerName, due.takeIf { it.isNotEmpty() }).joinToString(" · "),
        onClick = onClick,
        trailing = {
            Column(horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                BasicText(moneyText(charge.outstanding, currency), style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg))
                MbStatusChip(statusKind(charge.status), stringResource(statusLabel(charge.status)))
            }
        },
    )
}

/** The finance follow-up list (006 FR-014, 022 FR-007): the figures, a status filter, a name search, the charges. */
@Composable
internal fun TuitionScreen(api: TuitionApi, currency: String, version: Int, onOpenPayer: (String) -> Unit, modifier: Modifier = Modifier) {
    val space = LocalMbSpacing.current
    var status by rememberSaveable { mutableStateOf("") }
    var query by rememberSaveable { mutableStateOf("") }
    var summary by remember { mutableStateOf<TuitionSummary?>(null) }
    val rows = remember { mutableStateListOf<TuitionCharge>() }
    var next by remember { mutableStateOf<String?>(null) }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    var loaded by remember { mutableStateOf(false) }
    var more by remember { mutableStateOf(0) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(version) { summary = runCatching { api.summary() }.getOrNull() }
    LaunchedEffect(status, query, version) {
        loaded = false
        failure = null
        kotlinx.coroutines.delay(if (query.isEmpty()) 0 else 300)
        try {
            val page = api.charges(status.ifEmpty { null }, query.trim().ifEmpty { null }, null)
            rows.clear()
            rows.addAll(page.items)
            next = page.nextCursor
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
        loaded = true
    }

    LazyColumn(modifier.fillMaxSize()) {
        summary?.let { s ->
            item(key = "summary") {
                Column(Modifier.padding(horizontal = space.s4, vertical = space.s2)) {
                    Figure(stringResource(R.string.tuition_outstanding), s.outstanding, currency)
                    Figure(stringResource(R.string.tuition_summary_overdue), s.overdue, currency, late = s.overdue > 0)
                    Figure(stringResource(R.string.tuition_summary_collected), s.collectedThisMonth, currency)
                }
            }
        }
        item(key = "filters") {
            Column(Modifier.padding(horizontal = space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                MbSegmented(
                    options = listOf(
                        MbOption("", stringResource(R.string.tuition_filter_any)),
                        MbOption("overdue", stringResource(R.string.tuition_status_overdue)),
                        MbOption("due", stringResource(R.string.tuition_status_due)),
                        MbOption("paid", stringResource(R.string.tuition_status_paid)),
                    ),
                    selectedId = status,
                    onSelect = { status = it },
                )
                MbSearchField(query, { query = it }, stringResource(R.string.tuition_filter_search), clearLabel = stringResource(R.string.action_close))
            }
        }
        failure?.let {
            item(key = "failure") { MbBanner(MbBannerKind.Error, failureText(it), Modifier.padding(space.s4)) }
        }
        if (loaded && failure == null && rows.isEmpty()) {
            item(key = "empty") { MbEmptyState(stringResource(R.string.tuition_followup_empty), Modifier.padding(space.s4)) }
        }
        items(rows, key = { it.id }) { charge ->
            ChargeRowItem(charge, currency, charge.payerId?.let { id -> { onOpenPayer(id) } })
        }
        if (next != null) {
            item(key = "more") {
                MbButton(
                    stringResource(R.string.tuition_next_page),
                    {
                        scope.launch {
                            try {
                                val page = api.charges(status.ifEmpty { null }, query.trim().ifEmpty { null }, next)
                                rows.addAll(page.items.filter { n -> rows.none { it.id == n.id } })
                                next = page.nextCursor
                            } catch (cancelled: CancellationException) {
                                throw cancelled
                            } catch (error: Exception) {
                                failure = error
                            }
                        }
                    },
                    Modifier.padding(space.s4),
                    variant = MbButtonVariant.Secondary,
                )
            }
        }
    }
}

@Composable
private fun PaymentRow(payment: TuitionPayment, currency: String) {
    MbListRow(
        primary = paymentKindLabel(if (payment.kind == "payment") payment.method else payment.kind),
        secondary = listOfNotNull(dayText(payment.receivedOn), payment.reference?.let { isolate(it) }, if (payment.reversed) stringResource(R.string.tuition_reversed) else null)
            .filter { it.isNotEmpty() }.joinToString(" · "),
        trailing = { BasicText(moneyText(payment.amount, currency), style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg)) },
    )
}

/** A payer's account: the totals, the charges, the payments. [onRecord] is null when the viewer may not record. */
@Composable
private fun AccountView(account: PayerAccount, currency: String, onRecord: (() -> Unit)?, modifier: Modifier = Modifier) {
    val space = LocalMbSpacing.current
    LazyColumn(modifier.fillMaxSize()) {
        item(key = "totals") {
            Column(Modifier.padding(horizontal = space.s4, vertical = space.s2)) {
                BasicText(account.payerName, Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg))
                Figure(stringResource(R.string.tuition_summary_charged), account.charged, currency)
                Figure(stringResource(R.string.tuition_paid_amount), account.paid, currency)
                Figure(stringResource(R.string.tuition_outstanding), account.outstanding, currency)
                Figure(stringResource(R.string.tuition_summary_overdue), account.overdue, currency, late = account.overdue > 0)
                if (account.credit > 0) Figure(stringResource(R.string.tuition_credit), account.credit, currency)
                onRecord?.let { MbButton(stringResource(R.string.tuition_record_payment), it, Modifier.padding(top = space.s2)) }
            }
        }
        item(key = "charges-h") { MbSectionHeader(stringResource(R.string.tuition_charges)) }
        if (account.charges.isEmpty()) item(key = "charges-e") { MbEmptyState(stringResource(R.string.tuition_charges_empty), Modifier.padding(space.s4)) }
        items(account.charges, key = { "c-${it.id}" }) { ChargeRowItem(it, currency, null) }
        item(key = "payments-h") { MbSectionHeader(stringResource(R.string.tuition_payments)) }
        if (account.payments.isEmpty()) item(key = "payments-e") { MbEmptyState(stringResource(R.string.tuition_payments_empty), Modifier.padding(space.s4)) }
        items(account.payments, key = { "p-${it.id}" }) { PaymentRow(it, currency) }
    }
}

/** The finance desk's view of one payer (006 US2): their account and the way to record a payment. */
@Composable
internal fun TuitionPayerScreen(api: TuitionApi, payerId: String, currency: String, version: Int, onRecord: () -> Unit, modifier: Modifier = Modifier) {
    Loaded(payerId to version, { api.payer(payerId) }) { account, _ -> AccountView(account, currency, onRecord, modifier) }
}

/** The result of the statement read: no payer link is a normal state, not a failure. */
private class StatementResult(val account: PayerAccount?)

/** A guardian's own account (006 FR-012, 022 FR-007): what is charged, paid and left, charge by charge. */
@Composable
internal fun StatementScreen(api: TuitionApi, currency: String, modifier: Modifier = Modifier) {
    Loaded(Unit, {
        try {
            StatementResult(api.statement())
        } catch (e: ProblemException) {
            if (e.problem.status == 404) StatementResult(null) else throw e
        }
    }) { result, _ ->
        val account = result.account
        if (account == null) MbEmptyState(stringResource(R.string.tuition_charges_empty), modifier.padding(LocalMbSpacing.current.s4))
        else AccountView(account, currency, null, modifier)
    }
}

/**
 * Records a desk payment (006 FR-006 to FR-008, 022 FR-007): the amount, the day, cash or transfer and an
 * optional reference. The payment is spread over the payer's open charges, oldest due first, and what is
 * left becomes credit; the person sees both before saving. Receipts are deferred (006 FR-008).
 */
@Composable
internal fun RecordPaymentScreen(
    api: TuitionApi,
    payerId: String,
    currency: String,
    today: LocalDate,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Loaded(payerId, { api.payer(payerId) }) { account, _ ->
        PaymentForm(api, account, currency, today, onDone, modifier)
    }
}

@Composable
private fun PaymentForm(api: TuitionApi, account: PayerAccount, currency: String, today: LocalDate, onDone: () -> Unit, modifier: Modifier) {
    val space = LocalMbSpacing.current
    val units = minorUnits(currency)
    var amountText by rememberSaveable { mutableStateOf("") }
    var method by rememberSaveable { mutableStateOf("cash") }
    var reference by rememberSaveable { mutableStateOf("") }
    var receivedOn by remember { mutableStateOf(today) }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    val scope = rememberCoroutineScope()
    val amount = parseMoney(amountText, units)?.takeIf { it > 0 }
    val plan = amount?.let { planAllocation(it, account.charges) }
    val amountError = if (amountText.isNotEmpty() && amount == null) stringResource(R.string.problem_amount_invalid) else null

    LazyColumn(modifier.fillMaxSize(), contentPadding = androidx.compose.foundation.layout.PaddingValues(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        item {
            BasicText(account.payerName, Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg))
        }
        item {
            MbTextField(
                value = amountText, onValueChange = { amountText = it }, label = stringResource(R.string.tuition_amount),
                kind = MbFieldKind.Amount, error = amountError, required = true,
            )
        }
        item { MbDatePicker(stringResource(R.string.tuition_received_on), receivedOn, { receivedOn = it }, today = today) }
        item {
            MbSegmented(
                options = listOf(MbOption("cash", stringResource(R.string.tuition_method_cash)), MbOption("transfer", stringResource(R.string.tuition_method_transfer))),
                selectedId = method, onSelect = { method = it },
            )
        }
        item { MbTextField(reference, { reference = it.take(80) }, stringResource(R.string.tuition_reference), kind = MbFieldKind.Ltr) }
        if (plan != null) {
            item { MbSectionHeader(stringResource(R.string.tuition_allocations)) }
            if (plan.allocations.isEmpty()) item { MbEmptyState(stringResource(R.string.tuition_open_charges_empty)) }
            items(plan.allocations, key = { it.chargeId }) { part ->
                val charge = account.charges.first { it.id == part.chargeId }
                MbListRow(
                    primary = charge.studentName,
                    secondary = charge.description,
                    trailing = { BasicText(moneyText(part.amount, currency), style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg)) },
                )
            }
            if (plan.credit > 0) {
                item {
                    MbListRow(
                        primary = stringResource(R.string.tuition_remainder_credit),
                        trailing = { BasicText(moneyText(plan.credit, currency), style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg)) },
                    )
                }
            }
        }
        failure?.let { item { MbBanner(MbBannerKind.Error, failureText(it)) } }
        item {
            MbButton(
                text = stringResource(R.string.tuition_record_payment),
                onClick = {
                    val amountMinor = amount ?: return@MbButton
                    saving = true
                    failure = null
                    scope.launch {
                        try {
                            api.recordPayment(
                                NewPayment(
                                    account.payerId, receivedOn.toString(), method, reference.trim().ifEmpty { null },
                                    amountMinor, plan?.allocations.orEmpty(),
                                ),
                            )
                            onDone()
                        } catch (cancelled: CancellationException) {
                            throw cancelled
                        } catch (error: Exception) {
                            failure = error
                        }
                        saving = false
                    }
                },
                enabled = amount != null && !saving,
                loading = saving,
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
