package com.manbitna.app.home

import com.manbitna.app.ui.components.MbListCard
import androidx.compose.runtime.key
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.background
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
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.components.MbSearchField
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

/** M10 headline: what is left, how much of it is late, and what was collected. */
@Composable
internal fun FeeSummary(s: TuitionSummary, currency: String, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(
        modifier.fillMaxWidth().clip(RoundedCornerShape(space.radiusCard)).background(colors.main).padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        BasicText(stringResource(R.string.tuition_outstanding), style = type.caption.copy(color = colors.onMain))
        BasicText(moneyText(s.outstanding, currency), style = type.heading.copy(color = colors.onMain))
        Row(Modifier.fillMaxWidth()) {
            Column(Modifier.weight(1f)) {
                BasicText(stringResource(R.string.tuition_summary_overdue), style = type.caption.copy(color = colors.onMain))
                BasicText(moneyText(s.overdue, currency), style = type.bodyStrong.copy(color = colors.onMain))
            }
            Column(Modifier.weight(1f)) {
                BasicText(stringResource(R.string.tuition_summary_collected), style = type.caption.copy(color = colors.onMain))
                BasicText(moneyText(s.collectedThisMonth, currency), style = type.bodyStrong.copy(color = colors.onMain))
            }
        }
    }
}

/** The finance follow-up list (006 FR-014, 022 FR-007): the figures, a status filter, a name search, the charges. */
@Composable
internal fun TuitionScreen(api: TuitionApi, currency: String, version: Int, onOpenCharge: (String) -> Unit, modifier: Modifier = Modifier) {
    val space = LocalMbSpacing.current
    var status by rememberSaveable { mutableStateOf("") }
    var query by rememberSaveable { mutableStateOf("") }
    var summary by rememberKept("tuition-summary") { mutableStateOf<TuitionSummary?>(null) }
    val rows = rememberKept("tuition-rows") { mutableStateListOf<TuitionCharge>() }
    var next by rememberKept("tuition-next") { mutableStateOf<String?>(null) }
    var failure by rememberKept("tuition-failure") { mutableStateOf<Throwable?>(null) }
    var loaded by rememberKept("tuition-loaded") { mutableStateOf(false) }
    var more by remember { mutableStateOf(0) }
    val scope = rememberCoroutineScope()

    LoadEffect("tuition-summary", version, failed = { summary == null }) { runCatching { api.summary() }.getOrNull()?.let { summary = it } }
    LoadEffect("tuition-rows", status, query, version, failed = { failure != null }) {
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
                FeeSummary(s, currency, Modifier.padding(horizontal = space.s4, vertical = space.s2))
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
            item(key = "empty") {
                val filtered = status.isNotEmpty() || query.isNotBlank()
                MbEmptyState(stringResource(if (filtered) R.string.tuition_no_match else R.string.tuition_followup_empty), Modifier.padding(space.s4))
            }
        }
        item(key = "rows") {
            if (rows.isNotEmpty()) MbListCard(Modifier.padding(horizontal = space.s4, vertical = space.s2)) {
                rows.forEach { charge ->
                    key(charge.id) { ChargeRowItem(charge, currency) { onOpenCharge(charge.id) } }
                }
            }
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
    // A payment is the payer's, not one child's.
    val payments = account.payments.filter { child == null && (month == null || it.receivedOn.startsWith(month)) }
    val owing = inScope.count { it.outstanding > 0 }
    val views = if (!statement) emptyList() else listOf(
        MbViewTab("outstanding", stringResource(R.string.dv_view_outstanding), owing),
        MbViewTab("paid", stringResource(R.string.tuition_status_paid), inScope.size - owing),
        MbViewTab("all", stringResource(R.string.dv_all), inScope.size),
    )
    val children = if (!statement) emptyList() else account.charges.distinctBy { it.studentId }.map { MbOption(it.studentId, it.studentName) }
    val months = (account.charges.mapNotNull { it.periodMonth?.take(7) } + account.payments.map { it.receivedOn.take(7) })
        .distinct().sortedDescending()
        .mapNotNull { key -> runCatching { MbOption(key, formatMonthYear(YearMonth.parse(key), language, null, digits)) }.getOrNull() }
    val chargesHeading = stringResource(R.string.tuition_charges)
    val paymentsHeading = stringResource(R.string.tuition_payments)
    val reverse = stringResource(R.string.tuition_reverse)
    val rows = charges.map { c ->
        MbDataRow(
            id = c.id,
            title = c.description,
            second = listOf(c.studentName, dayText(c.nextDueOn)).filter { it.isNotEmpty() }.joinToString(" · "),
            amount = moneyText(c.outstanding, currency),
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
            amount = moneyText(p.amount, currency),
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
            onPrint = { onPrint(state) },
            views = views,
            filters = listOfNotNull(
                children.takeIf { it.size > 1 }?.let { MbDataFilter("child", stringResource(R.string.tuition_student), it) },
                months.takeIf { it.isNotEmpty() }?.let { MbDataFilter("month", stringResource(R.string.tuition_filter_month), it) },
            ),
            onOpen = onCharge?.let { go -> { row -> if (charges.any { it.id == row.id }) go(row.id) } },
            header = {
                Column(Modifier.padding(horizontal = space.s1, vertical = space.s2)) {
                    BasicText(account.payerName, Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg))
                    Figure(stringResource(R.string.tuition_summary_charged), account.charged, currency)
                    Figure(stringResource(R.string.tuition_paid_amount), account.paid, currency)
                    Figure(stringResource(R.string.tuition_outstanding), account.outstanding, currency)
                    Figure(stringResource(R.string.tuition_summary_overdue), account.overdue, currency, late = account.overdue > 0)
                    if (account.credit > 0) Figure(stringResource(R.string.tuition_credit), account.credit, currency)
                    onRecord?.let { MbButton(stringResource(R.string.tuition_record_payment), it, Modifier.padding(top = space.s2)) }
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
    modifier: Modifier = Modifier,
) {
    var printing by remember { mutableStateOf(MbDataViewState()) }
    val printer = rememberListPrint(stringResource(R.string.tuition_payer_title)) {
        api.printList("/tuition/payers/$payerId/print", printing.printBody())
    }
    Loaded(payerId to version, { api.payer(payerId) }) { account, _ ->
        AccountView(account, currency, onRecord, onCharge, onReverse, modifier, { printing = it; printer.print() }, printer.failure)
    }
}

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
        else AccountView(account, currency, null, null, null, modifier, { printing = it; printer.print() }, printer.failure, statement = true)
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
) {
    Loaded(payerId, { api.payer(payerId) }) { account, _ ->
        PaymentForm(api, account, currency, today, onDone, modifier, initialAmount)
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
) {
    val space = LocalMbSpacing.current
    val units = com.manbitna.app.ui.schoolMinorUnits(currency)
    var amountText by rememberSaveable { mutableStateOf(initialAmount.orEmpty()) }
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

/** One charge: what it was for, its amounts, the adjustments made to it and the payments applied (006 FR-004). */
@Composable
internal fun TuitionChargeScreen(
    api: TuitionApi, chargeId: String, currency: String, version: Int, modifier: Modifier = Modifier,
    onOpenPayer: ((String) -> Unit)? = null,
) {
    var printing by remember { mutableStateOf(MbDataViewState()) }
    val printer = rememberListPrint(stringResource(R.string.tuition_charge_title)) {
        api.printList("/tuition/charges/$chargeId/print", printing.printBody())
    }
    Loaded(chargeId to version, { api.charge(chargeId) }) { detail, _ ->
        ChargeView(detail, currency, modifier, detail.charge.payerId?.let { id -> onOpenPayer?.let { open -> { open(id) } } }, { printing = it; printer.print() }, printer.failure)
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
) {
    val space = LocalMbSpacing.current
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
            onPrint = { onPrint(state) },
            header = {
                Column(Modifier.padding(horizontal = space.s1, vertical = space.s2)) {
                    BasicText(c.studentName, Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg))
                    BasicText(listOfNotNull(c.description, c.payerName, c.groupName).joinToString(" · "), style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2))
                    MbStatusChip(statusKind(c.status), stringResource(statusLabel(c.status)))
                    // The statement (028 FR-031): charge, collected and remaining to the minor unit.
                    Figure(stringResource(R.string.tuition_amount), detail.amount, currency)
                    Figure(stringResource(R.string.tuition_adjusted_amount), c.adjustedAmount, currency)
                    Figure(stringResource(R.string.tuition_paid_amount), c.paidAmount, currency)
                    Figure(stringResource(R.string.tuition_outstanding), c.outstanding, currency, late = c.overdueAmount > 0)
                    onOpenPayer?.let { open ->
                        MbButton(stringResource(R.string.tuition_payer_title), open, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary)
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

/**
 * Reverses a payment with a reason (006 FR-010): a new record that cancels it, with the original kept
 * (constitution: history is never rewritten). The reason needs at least three characters.
 */
@Composable
internal fun ReversePaymentScreen(api: TuitionApi, paymentId: String, onDone: () -> Unit, modifier: Modifier = Modifier) {
    val space = LocalMbSpacing.current
    var reason by rememberSaveable { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    val scope = rememberCoroutineScope()
    Column(modifier.fillMaxSize().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        BasicText(stringResource(R.string.tuition_reverse_title), Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg))
        MbTextField(reason, { reason = it.take(200) }, stringResource(R.string.tuition_reason), required = true)
        failure?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
        MbButton(
            text = stringResource(R.string.tuition_reverse),
            onClick = {
                saving = true
                failure = null
                scope.launch {
                    try {
                        api.reversePayment(paymentId, reason.trim())
                        onDone()
                    } catch (cancelled: CancellationException) {
                        throw cancelled
                    } catch (error: Exception) {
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
