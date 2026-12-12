package com.manbitna.app.home

import com.manbitna.app.api.TuitionCharge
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
}
