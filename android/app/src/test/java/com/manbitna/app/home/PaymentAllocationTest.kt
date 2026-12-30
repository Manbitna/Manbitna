package com.manbitna.app.home

import com.manbitna.app.api.PayerAccount
import com.manbitna.app.api.TuitionCharge
import com.manbitna.app.api.TuitionPayment
import com.manbitna.app.api.signed
import org.junit.Assert.assertEquals
import org.junit.Test

class PaymentAllocationTest {
    private fun charge(id: String, due: String?, outstanding: Long, status: String = "due") = TuitionCharge(
        id, "طالب", null, "p", "ولي", "رسوم", null, outstanding, 0, outstanding, 0, due, status,
    )

    @Test fun paysTheOldestDueFirstAndKeepsTheRest() {
        val plan = planAllocation(
            700,
            listOf(charge("b", "2026-11-05", 500), charge("a", "2026-10-05", 300), charge("c", "2026-12-05", 400)),
        )
        assertEquals(listOf("a" to 300L, "b" to 400L), plan.allocations.map { it.chargeId to it.amount })
        assertEquals(0L, plan.credit)
    }

    @Test fun anAmountOverTheDebtBecomesCredit() {
        val plan = planAllocation(1_000, listOf(charge("a", "2026-10-05", 300)))
        assertEquals(300L, plan.allocations.single().amount)
        assertEquals(700L, plan.credit)
    }

    @Test fun skipsWaivedAndSettledCharges() {
        val plan = planAllocation(100, listOf(charge("w", "2026-10-05", 100, "waived"), charge("z", "2026-10-06", 0, "paid")))
        assertEquals(emptyList<Any>(), plan.allocations)
        assertEquals(100L, plan.credit)
    }

    private fun payment(id: String, kind: String, amount: Long, unapplied: Long = 0, reverses: String? = null) =
        TuitionPayment(id, kind, "2026-12-01", "cash", null, amount, unapplied, false, reverses)

    /** 006 FR-007: existing credit goes to the open charges, oldest first, never above what is left of it. */
    @Test fun creditIsSpreadOverThePaymentsThatHaveSome() {
        val account = PayerAccount(
            "p", "ولي", 0, 0, 0, 0, credit = 500,
            charges = listOf(charge("b", "2026-12-05", 400), charge("a", "2026-11-05", 300)),
            payments = listOf(payment("x", "payment", 900, unapplied = 200), payment("y", "payment", 900), payment("z", "payment", 900, unapplied = 400)),
        )
        val plan = planCredit(account).map { (id, lines) -> id to lines.map { it.chargeId to it.amount } }
        assertEquals(listOf("x" to listOf("a" to 200L), "z" to listOf("a" to 100L, "b" to 200L)), plan)
        assertEquals(emptyList<Any>(), planCredit(account.copy(charges = emptyList())))
    }

    /** 006 FR-010: money out and a cancelled payment are negative; a cancelled refund comes back. */
    @Test fun refundsAndReversalsCarryTheirSign() {
        val all = listOf(
            payment("p1", "payment", 100), payment("r1", "reversal", 100, reverses = "p1"),
            payment("f1", "refund", 40), payment("r2", "reversal", 40, reverses = "f1"),
        )
        assertEquals(listOf(100L, -100L, -40L, 40L), all.map { it.signed(all) })
    }
}
