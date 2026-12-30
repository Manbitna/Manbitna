package com.manbitna.app.home

import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.components.MbListCard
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.NewPayment
import com.manbitna.app.api.PayerAccount
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.StudentBalance
import com.manbitna.app.api.TuitionApi
import com.manbitna.app.api.TuitionCharge
import com.manbitna.app.api.TuitionPayment
import com.manbitna.app.api.signed
import com.manbitna.app.api.PaymentAllocation
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.api.printBody
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataView
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.formatMonthYear
import java.time.YearMonth
import com.manbitna.app.ui.FailureKind
import com.manbitna.app.ui.classifyFailure
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.moneyFieldText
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

internal fun statusLabel(status: String): Int = when (status) {
    "overdue" -> R.string.tuition_status_overdue
    "paid" -> R.string.tuition_status_paid
    "partly_paid" -> R.string.tuition_status_partly_paid
    "waived" -> R.string.tuition_status_waived
    else -> R.string.tuition_status_due
}

internal fun statusKind(status: String): MbStatusKind = when (status) {
    "overdue" -> MbStatusKind.Absent
    "paid" -> MbStatusKind.Present
    "waived" -> MbStatusKind.Excused
    else -> MbStatusKind.Neutral
}

@Composable
private fun dayText(iso: String?): String = iso?.let(schoolDates()::date).orEmpty()

/** A figure with its label, the amount in the school's currency. */
@Composable
private fun Figure(label: String, minor: Long, currency: String, late: Boolean = false) {
    val colors = LocalMbColors.current
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        BasicText(label, Modifier.weight(1f), style = LocalMbType.current.body.copy(color = colors.fg2))
        BasicText(moneyText(minor, currency), style = LocalMbType.current.bodyStrong.copy(color = if (late) colors.late else colors.fg))
    }
}

/** What a payer's figures come to: what is left first and larger, the rest side by side in the same card (006 FR-012). */
@Composable
private fun AccountFigures(account: PayerAccount, currency: String) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    // Beside each other two amounts do not fit at large text sizes (017 FR-041).
    val columns = if (LocalDensity.current.fontScale > 1.3f) 1 else 2
    val figures = listOf(
        Triple(R.string.tuition_summary_overdue, account.overdue, account.overdue > 0),
        Triple(R.string.tuition_credit, account.credit, false),
        Triple(R.string.tuition_summary_charged, account.charged, false),
        Triple(R.string.tuition_paid_amount, account.paid, false),
    )
    Column(Modifier.fillMaxWidth().mbCard().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        Column(Modifier.semantics(mergeDescendants = true) {}) {
            BasicText(stringResource(R.string.tuition_outstanding), style = type.small.copy(color = colors.fg2))
            BasicText(moneyText(account.outstanding, currency), style = type.title.copy(color = colors.fg, fontFeatureSettings = "tnum"))
        }
        figures.chunked(columns).forEach { pair ->
            Row(horizontalArrangement = Arrangement.spacedBy(space.s3)) {
                pair.forEach { (label, amount, late) ->
                    Column(Modifier.weight(1f).semantics(mergeDescendants = true) {}) {
                        BasicText(stringResource(label), style = type.small.copy(color = colors.fg2))
                        BasicText(moneyText(amount, currency), style = type.bodyStrong.copy(color = if (late) colors.absent else colors.fg, fontFeatureSettings = "tnum"))
                    }
                }
            }
        }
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

/** A payer's account: the totals, then the charges and the payments in one list (046). [onRecord] is null when the viewer may not record. */
@Composable
internal fun AccountView(
    account: PayerAccount,
    currency: String,
    onRecord: (() -> Unit)?,
    onCharge: ((String) -> Unit)?,
    onReverse: ((String) -> Unit)?,
    modifier: Modifier = Modifier,
    onPrint: (MbDataViewState) -> Unit = {},
    printFailure: String? = null,
    printTitle: String = "",
    /** Null when there is no credit an open charge could take, or the viewer may not record. */
    onAllocate: (() -> Unit)? = null,
    /** The guardian's statement (046): views on the charges and a child filter. */
    statement: Boolean = false,
) {
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }
    val space = LocalMbSpacing.current
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    val month = state.filters["month"]
    val child = state.filters["child"]
    val inScope = account.charges.filter { (month == null || it.periodMonth?.startsWith(month) == true) && (child == null || it.studentId == child) }
    val view = state.view ?: "outstanding"
    val charges = if (statement) inScope.filter { view == "all" || (it.outstanding > 0) == (view == "outstanding") } else inScope
    // A payment is the payer's, not one child's, and is no part of what is left to pay.
    val payments = account.payments.filter { child == null && !(statement && view == "outstanding") && (month == null || it.receivedOn.startsWith(month)) }
    val owing = inScope.count { it.outstanding > 0 }
    val views = if (!statement) emptyList() else listOf(
        MbViewTab("outstanding", stringResource(R.string.dv_view_outstanding), owing),
        MbViewTab("paid", stringResource(R.string.tuition_status_paid), inScope.size - owing),
        MbViewTab("all", stringResource(R.string.dv_all), inScope.size),
    )
    val children = if (!statement) emptyList() else account.charges.distinctBy { it.studentId }.map { MbOption(it.studentId, it.studentName) }
    val monthNames = LocalMbDateSettings.current.monthNames
    val months = (account.charges.mapNotNull { it.periodMonth?.take(7) } + account.payments.map { it.receivedOn.take(7) })
        .distinct().sortedDescending()
        .mapNotNull { key -> runCatching { MbOption(key, formatMonthYear(YearMonth.parse(key), language, monthNames, digits)) }.getOrNull() }
    val chargesHeading = stringResource(R.string.tuition_charges)
    val paymentsHeading = stringResource(R.string.tuition_payments)
    val reverse = stringResource(R.string.tuition_reverse)
    val rows = charges.map { c ->
        MbDataRow(
            id = c.id,
            title = c.description,
            second = listOf(c.studentName, dayText(c.nextDueOn)).filter { it.isNotEmpty() }.joinToString(" · "),
            amount = moneyText(if (c.status == "paid") c.paidAmount else c.outstanding, currency),
            amountDanger = c.status == "overdue",
            chip = MbDataChip(statusKind(c.status), stringResource(statusLabel(c.status))),
            day = chargesHeading,
        )
    } + payments.map { p ->
        MbDataRow(
            id = p.id,
            title = paymentKindLabel(if (p.kind == "payment") p.method else p.kind),
            second = listOfNotNull(dayText(p.receivedOn), p.reference?.let { isolate(it) }, if (p.reversed) stringResource(R.string.tuition_reversed) else null)
                .filter { it.isNotEmpty() }.joinToString(" · "),
            amount = moneyText(p.signed(account.payments), currency),
            menu = if (onReverse != null && p.kind == "payment" && !p.reversed) {
                listOf(MbDataAction(reverse, R.drawable.ic_undo_2, danger = true) { onReverse(p.id) })
            } else {
                emptyList()
            },
            day = paymentsHeading,
        )
    }
    Column(modifier.fillMaxSize()) {
        printFailure?.let { MbBanner(MbBannerKind.Error, it) }
        MbDataView(
            state = state,
            onStateChange = { state = it },
            rows = rows,
            total = rows.size,
            emptyText = stringResource(R.string.tuition_charges_empty),
            printTitle = printTitle,
            onPrint = { onPrint(it) },
            views = views,
            filters = listOfNotNull(
                children.takeIf { it.size > 1 }?.let { MbDataFilter("child", stringResource(R.string.tuition_student), it) },
                months.takeIf { it.isNotEmpty() }?.let { MbDataFilter("month", stringResource(R.string.tuition_filter_month), it) },
            ),
            onOpen = onCharge?.let { go -> { row -> if (charges.any { it.id == row.id }) go(row.id) } },
            header = {
                Column(Modifier.padding(bottom = space.s3), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                    BasicText(account.payerName, Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg))
                    AccountFigures(account, currency)
                    if (onRecord != null && onAllocate != null) MbButtonRow { button ->
                        MbButton(stringResource(R.string.tuition_allocate_credit), onAllocate, button, variant = MbButtonVariant.Secondary)
                        MbButton(stringResource(R.string.tuition_record_payment), onRecord, button)
                    } else {
                        onRecord?.let { MbButton(stringResource(R.string.tuition_record_payment), it, Modifier.fillMaxWidth()) }
                        onAllocate?.let { MbButton(stringResource(R.string.tuition_allocate_credit), it, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary) }
                    }
                }
            },
        )
    }
}

/** The finance desk's view of one payer (006 US2): their account and the way to record a payment. */
@Composable
internal fun TuitionPayerScreen(
    api: TuitionApi,
    payerId: String,
    currency: String,
    version: Int,
    onRecord: () -> Unit,
    onCharge: (String) -> Unit,
    onReverse: (String) -> Unit,
    /** The credit was used: the account and the lists are read again. */
    onAllocated: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var allocating by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val inviter = com.manbitna.app.ui.LocalInviter.current
    val allocated = stringResource(R.string.tuition_notice_allocated)
    var printing by remember { mutableStateOf(MbDataViewState()) }
    val printer = rememberListPrint(stringResource(R.string.tuition_payer_title)) {
        api.printList("/tuition/payers/$payerId/print", printing.printBody())
    }
    Loaded(payerId to version, { api.payer(payerId) }) { account, _ ->
        val write = com.manbitna.app.conversations.rememberWrite(listOf(payerId), "guardian")
        Column(modifier) {
            write[payerId]?.let {
                com.manbitna.app.conversations.WriteButton(it, Modifier.fillMaxWidth().padding(horizontal = LocalMbSpacing.current.s4, vertical = LocalMbSpacing.current.s2))
            }
            val credit = planCredit(account)
            AccountView(
                account, currency, onRecord, onCharge, onReverse, Modifier.weight(1f), { printing = it; printer.print() }, printer.failure,
                printTitle = stringResource(R.string.tuition_payer_title),
                onAllocate = { allocating = true }.takeIf { credit.isNotEmpty() },
            )
            if (allocating) {
                MbDialog(
                    title = stringResource(R.string.tuition_allocate_credit),
                    body = creditLines(credit, account, currency),
                    confirmLabel = stringResource(R.string.tuition_allocate_credit),
                    onDismiss = { allocating = false },
                    onConfirm = {
                        allocating = false
                        scope.launch {
                            // The school refuses a line above what is left, so a second try cannot use the credit twice.
                            try {
                                credit.forEach { (payment, lines) -> api.allocate(payment, lines) }
                                inviter?.say(allocated)
                            } catch (cancelled: CancellationException) {
                                throw cancelled
                            } catch (error: Exception) {
                                inviter?.error = error
                            }
                            onAllocated()
                        }
                    },
                )
            }
        }
    }
}

/** The charges the credit goes to, one line each, as the person confirms them (constitution V: allocated explicitly). */
@Composable
private fun creditLines(plan: List<Pair<String, List<PaymentAllocation>>>, account: PayerAccount, currency: String): String =
    plan.flatMap { it.second }.groupBy { it.chargeId }.map { (id, lines) ->
        val charge = account.charges.first { it.id == id }
        "${charge.studentName} · ${charge.description}: ${moneyText(lines.sumOf { it.amount }, currency)}"
    }.joinToString("\n")

/** The result of the statement read: no payer link is a normal state, not a failure. */
private class StatementResult(val account: PayerAccount?)

/** A guardian's own account (006 FR-012, 022 FR-007): what is charged, paid and left, charge by charge. */
@Composable
internal fun StatementScreen(api: TuitionApi, currency: String, modifier: Modifier = Modifier) {
    var printing by remember { mutableStateOf(MbDataViewState()) }
    val printer = rememberListPrint(stringResource(R.string.tuition_statement_title)) {
        api.printList("/statement/print", printing.printBody())
    }
    Loaded(Unit, {
        try {
            StatementResult(api.statement())
        } catch (e: ProblemException) {
            if (e.problem.status == 404) StatementResult(null) else throw e
        }
    }) { result, _ ->
        val account = result.account
        if (account == null) MbEmptyState(stringResource(R.string.tuition_charges_empty), modifier.padding(LocalMbSpacing.current.s4))
        else AccountView(account, currency, null, null, null, modifier, { printing = it; printer.print() }, printer.failure, statement = true, printTitle = stringResource(R.string.tuition_statement_title))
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
    /** 044: the amount typed in Spotlight, in major units; the form still needs its own review and save (FR-016). */
    initialAmount: String? = null,
    /** No answer came: the payment may be recorded, so the pages below are read again. */
    onUnanswered: () -> Unit = {},
) {
    Loaded(payerId, { api.payer(payerId) }) { account, _ ->
        PaymentForm(api, account, currency, today, onDone, modifier, initialAmount, onUnanswered)
    }
}

@Composable
internal fun PaymentForm(
    api: TuitionApi,
    account: PayerAccount,
    currency: String,
    today: LocalDate,
    onDone: () -> Unit,
    modifier: Modifier,
    initialAmount: String? = null,
    onUnanswered: () -> Unit = {},
) {
    val space = LocalMbSpacing.current
    val units = com.manbitna.app.ui.schoolMinorUnits(currency)
    var amountText by rememberSaveable { mutableStateOf(initialAmount.orEmpty()) }
    var method by rememberSaveable { mutableStateOf("cash") }
    var reference by rememberSaveable { mutableStateOf("") }
    var receivedOn by rememberSaveable { mutableStateOf(today) }
    // 006 FR-018: the form's own id. A second try after a lost answer is the same payment for the school.
    val requestId = rememberSaveable { java.util.UUID.randomUUID().toString() }
    var unanswered by rememberSaveable { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    AskBeforeLeaving { amountText != initialAmount.orEmpty() || reference.isNotBlank() }
    val inviter = com.manbitna.app.ui.LocalInviter.current
    val recorded = stringResource(R.string.tuition_notice_payment)
    var failure by remember { mutableStateOf<Throwable?>(null) }
    val scope = rememberCoroutineScope()
    val amount = parseMoney(amountText, units)?.takeIf { it > 0 }
    val plan = amount?.let { planAllocation(it, account.charges) }
    // What the payer owes, shown before an amount is typed.
    val open = planAllocation(Long.MAX_VALUE, account.charges).allocations
    val openTotal = open.sumOf { it.amount }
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
        item { MbSectionHeader(stringResource(if (plan == null) R.string.tuition_charges else R.string.tuition_allocated)) }
        if (open.isEmpty()) {
            item { MbEmptyState(stringResource(R.string.tuition_open_charges_empty)) }
        } else {
            item {
                Figure(stringResource(R.string.tuition_open_total), openTotal, currency)
                if (amount != openTotal) {
                    MbButton(
                        stringResource(R.string.tuition_pay_all), { amountText = moneyFieldText(openTotal, units) },
                        Modifier.fillMaxWidth(), variant = MbButtonVariant.Tinted, enabled = !saving,
                    )
                }
            }
            items(plan?.allocations ?: open, key = { it.chargeId }) { part ->
                val charge = account.charges.first { it.id == part.chargeId }
                MbListRow(
                    primary = charge.studentName,
                    secondary = charge.description,
                    trailing = { BasicText(moneyText(part.amount, currency), style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg)) },
                )
            }
            if (plan != null && plan.credit > 0) {
                item {
                    MbListRow(
                        primary = stringResource(R.string.tuition_remainder_credit),
                        trailing = { BasicText(moneyText(plan.credit, currency), style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg)) },
                    )
                }
            }
        }
        failure?.let { error ->
            item {
                // The school holds this form's payment already, with other content: the first try did arrive.
                val repeated = unanswered && (error as? ProblemException)?.problem?.code == "validation_failed"
                MbBanner(MbBannerKind.Error, if (repeated) stringResource(R.string.tuition_payment_repeated) else failureText(error))
            }
        }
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
                                    amountMinor, plan?.allocations.orEmpty(), requestId,
                                ),
                            )
                            inviter?.say(recorded)
                            onDone()
                        } catch (cancelled: CancellationException) {
                            throw cancelled
                        } catch (error: Exception) {
                            if (classifyFailure(error) in LOST) {
                                unanswered = true
                                onUnanswered()
                            }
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

/** Failures after which the payment may have been recorded all the same. */
private val LOST = setOf(FailureKind.Offline, FailureKind.Timeout, FailureKind.Unrecognized, FailureKind.Server)

/** One charge: what it was for, its amounts, the adjustments made to it and the payments applied (006 FR-004). */
@Composable
internal fun TuitionChargeScreen(
    api: TuitionApi, chargeId: String, currency: String, version: Int, modifier: Modifier = Modifier,
    onOpenPayer: ((String) -> Unit)? = null,
    onRecord: ((String) -> Unit)? = null,
) {
    var printing by remember { mutableStateOf(MbDataViewState()) }
    val printer = rememberListPrint(stringResource(R.string.tuition_charge_title)) {
        api.printList("/tuition/charges/$chargeId/print", printing.printBody())
    }
    Loaded(chargeId to version, { api.charge(chargeId) }) { detail, _ ->
        val payer = detail.charge.payerId
        ChargeView(
            detail, currency, modifier, payer?.let { id -> onOpenPayer?.let { open -> { open(id) } } }, { printing = it; printer.print() }, printer.failure,
            printTitle = stringResource(R.string.tuition_charge_title),
            onRecord = payer?.takeIf { detail.charge.outstanding > 0 }?.let { id -> onRecord?.let { record -> { record(id) } } },
        )
    }
}

/** The server's id of the [index]th row of one of the charge's tables (1 instalments, 2 adjustments, 3 allocations). */
internal fun chargeRowId(table: Int, index: Int) = "00000000-0000-%04x-0000-%012x".format(java.util.Locale.ROOT, table, index + 1)

/** The charge with its adjustments and allocations; apart from the load so a snapshot can draw it from fixed data. */
@Composable
internal fun ChargeView(
    detail: com.manbitna.app.api.ChargeDetail,
    currency: String,
    modifier: Modifier = Modifier,
    onOpenPayer: (() -> Unit)? = null,
    onPrint: (MbDataViewState) -> Unit = {},
    printFailure: String? = null,
    printTitle: String = "",
    onRecord: (() -> Unit)? = null,
) {
    val space = LocalMbSpacing.current
    val contact = payerContact()
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }
    val c = detail.charge
    val adjustments = stringResource(R.string.tuition_adjustments)
    val allocations = stringResource(R.string.tuition_allocations)
    val rows = detail.adjustments.mapIndexed { i, a ->
        MbDataRow(
            id = chargeRowId(2, i),
            title = stringResource(adjustmentLabel(a.kind)),
            second = a.reason.orEmpty(),
            amount = moneyText(a.amount, currency),
            day = adjustments,
        )
    } + detail.allocations.mapIndexed { i, a ->
        MbDataRow(id = chargeRowId(3, i), title = dayText(a.receivedOn), amount = moneyText(a.amount, currency), day = allocations)
    }
    Column(modifier.fillMaxSize()) {
        printFailure?.let { MbBanner(MbBannerKind.Error, it) }
        MbDataView(
            state = state,
            onStateChange = { state = it },
            rows = rows,
            total = rows.size,
            emptyText = stringResource(R.string.tuition_adjustments_empty),
            printTitle = printTitle,
            onPrint = { onPrint(it) },
            header = {
                Column(Modifier.padding(horizontal = space.s1, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    BasicText(c.studentName, Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg))
                    BasicText(listOfNotNull(c.description, c.payerName, c.groupName).joinToString(" · "), style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2))
                    MbStatusChip(statusKind(c.status), stringResource(statusLabel(c.status)))
                    // The statement (028 FR-031): charge, collected and remaining to the minor unit.
                    Figure(stringResource(R.string.tuition_amount), detail.amount, currency)
                    Figure(stringResource(R.string.tuition_adjusted_amount), c.adjustedAmount, currency)
                    Figure(stringResource(R.string.tuition_paid_amount), c.paidAmount, currency)
                    Figure(stringResource(R.string.tuition_outstanding), c.outstanding, currency, late = c.overdueAmount > 0)
                    val more = contact(c.payerPersonId, c.payerPhone, c.reminder)
                    if (more.isNotEmpty() || onOpenPayer != null || onRecord != null) MbButtonRow(more = more) { button ->
                        onOpenPayer?.let { MbButton(stringResource(R.string.tuition_payer_title), it, button, variant = MbButtonVariant.Secondary) }
                        onRecord?.let { MbButton(stringResource(R.string.tuition_record_payment), it, button) }
                    }
                }
            },
        )
    }
}

private fun adjustmentLabel(kind: String): Int = when (kind) {
    "discount" -> R.string.tuition_adjustment_discount
    "waiver" -> R.string.tuition_adjustment_waiver
    "cancellation" -> R.string.tuition_adjustment_cancellation
    else -> R.string.tuition_adjustment_correction
}

/** What is owed for one pupil, with the ways to each payer's account and to a payment (006 FR-019). */
@Composable
internal fun StudentBalanceBlock(
    api: TuitionApi, studentId: String, currency: String, onAccount: (String) -> Unit, onRecord: (String) -> Unit,
) {
    Loaded("balance" to studentId, { api.student(studentId) }) { balance, _ -> StudentBalanceCard(balance, currency, onAccount, onRecord) }
}

@Composable
internal fun StudentBalanceCard(balance: StudentBalance, currency: String, onAccount: (String) -> Unit, onRecord: (String) -> Unit) {
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val colors = LocalMbColors.current
    Column(Modifier.padding(start = space.s4, end = space.s4, bottom = space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        MbSectionHeader(stringResource(R.string.tuition_home_title), horizontalPadding = 0.dp)
        Column(Modifier.fillMaxWidth().mbCard().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
            if (balance.outstanding == 0L) {
                BasicText(stringResource(R.string.tuition_nothing_due), style = type.body.copy(color = colors.fg2))
            } else {
                Figure(stringResource(R.string.tuition_outstanding), balance.outstanding, currency)
                if (balance.overdue > 0) Figure(stringResource(R.string.tuition_summary_overdue), balance.overdue, currency, late = true)
            }
            balance.payers.forEach { payer ->
                BasicText(payer.payerName, style = type.bodyStrong.copy(color = colors.fg))
                MbButtonRow { button ->
                    MbButton(stringResource(R.string.tuition_open_account), { onAccount(payer.payerId) }, button, variant = MbButtonVariant.Secondary)
                    MbButton(stringResource(R.string.tuition_record_payment), { onRecord(payer.payerId) }, button, variant = MbButtonVariant.Tinted)
                }
            }
        }
    }
}

/**
 * «مراسلة وليّ الأمر» with the school's reminder as an editable draft, and «اتصال», each only when the answer carried
 * what it needs (006 FR-014). Nothing is sent before the person presses send.
 */
@Composable
internal fun payerContact(): (person: String?, phone: String?, reminder: String?) -> List<MbDataAction> {
    val writer = com.manbitna.app.conversations.LocalWriter.current
    val dial = com.manbitna.app.home.family.rememberSchoolDialer()
    val scope = rememberCoroutineScope()
    val write = stringResource(R.string.tuition_write_payer)
    val call = stringResource(R.string.call_action)
    return { person, phone, reminder ->
        listOfNotNull(
            if (writer == null || person == null) null
            else MbDataAction(write, R.drawable.ic_message_circle) { scope.launch { writer.write(person, "guardian", reminder) } },
            phone?.let { MbDataAction(call, R.drawable.ic_phone) { dial(it) } },
        )
    }
}

/**
 * Reverses a payment with a reason (006 FR-010): a new record that cancels it, with the original kept
 * (constitution: history is never rewritten). The payment is named above the reason, which needs at least
 * three characters.
 */
@Composable
internal fun ReversePaymentScreen(
    api: TuitionApi, payerId: String, paymentId: String, currency: String, onDone: () -> Unit, modifier: Modifier = Modifier,
    onUnanswered: () -> Unit = {},
) {
    Loaded(payerId, { api.payer(payerId) }) { account, _ ->
        account.payments.firstOrNull { it.id == paymentId }?.let {
            ReversePaymentForm(api, account.payerName, it, currency, onDone, modifier, onUnanswered)
        }
    }
}

@Composable
internal fun ReversePaymentForm(
    api: TuitionApi, payerName: String, payment: TuitionPayment, currency: String, onDone: () -> Unit, modifier: Modifier = Modifier,
    onUnanswered: () -> Unit = {},
) {
    val space = LocalMbSpacing.current
    var reason by rememberSaveable { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    val scope = rememberCoroutineScope()
    val inviter = com.manbitna.app.ui.LocalInviter.current
    val reversed = stringResource(R.string.tuition_notice_reversed)
    Column(modifier.fillMaxSize().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        MbListCard {
            MbListRow(
                primary = payerName,
                secondary = listOf(dayText(payment.receivedOn), paymentKindLabel(payment.method)).joinToString(" · "),
                trailing = { BasicText(moneyText(payment.amount, currency), style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg)) },
            )
        }
        MbTextField(reason, { reason = it.take(200) }, stringResource(R.string.tuition_reason), required = true)
        failure?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
        MbButton(
            text = stringResource(R.string.tuition_reverse),
            onClick = {
                saving = true
                failure = null
                scope.launch {
                    try {
                        api.reversePayment(payment.id, reason.trim())
                        inviter?.say(reversed)
                        onDone()
                    } catch (cancelled: CancellationException) {
                        throw cancelled
                    } catch (error: Exception) {
                        if (classifyFailure(error) in LOST) onUnanswered()
                        failure = error
                    }
                    saving = false
                }
            },
            variant = MbButtonVariant.Danger,
            enabled = reason.trim().length >= 3 && !saving,
            loading = saving,
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
