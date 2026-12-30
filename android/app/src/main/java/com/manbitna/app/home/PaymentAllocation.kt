package com.manbitna.app.home

import com.manbitna.app.api.PayerAccount
import com.manbitna.app.api.PaymentAllocation
import com.manbitna.app.api.TuitionCharge

/** What a desk payment pays off, and what is left over as credit. */
internal data class AllocationPlan(val allocations: List<PaymentAllocation>, val credit: Long)

/**
 * The payer's open charges, oldest due first, are paid in turn up to what is outstanding on each; what
 * remains becomes credit (006 US2: the desk fills the allocation, the person may change it on the web).
 * A charge with nothing outstanding, or one waived, is skipped.
 */
internal fun planAllocation(amount: Long, charges: List<TuitionCharge>): AllocationPlan {
    var left = amount
    val allocations = charges
        .filter { it.outstanding > 0 && it.status != "waived" }
        .sortedWith(compareBy({ it.nextDueOn ?: it.periodMonth ?: "9999-12-31" }, { it.id }))
        .mapNotNull { charge ->
            val part = minOf(left, charge.outstanding)
            if (part <= 0) null else PaymentAllocation(charge.id, part).also { left -= part }
        }
    return AllocationPlan(allocations, left)
}

/** The credit of [account] over its open charges, oldest due first, as one allocation per payment that has some left. */
internal fun planCredit(account: PayerAccount): List<Pair<String, List<PaymentAllocation>>> {
    var credit = account.credit
    var charges = account.charges
    return account.payments.filter { it.unapplied > 0 }.mapNotNull { payment ->
        val lines = planAllocation(minOf(credit, payment.unapplied), charges).allocations
        credit -= lines.sumOf { it.amount }
        charges = charges.map { c -> c.copy(outstanding = c.outstanding - (lines.firstOrNull { it.chargeId == c.id }?.amount ?: 0)) }
        lines.takeIf { it.isNotEmpty() }?.let { payment.id to it }
    }
}
