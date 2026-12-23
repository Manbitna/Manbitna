package com.manbitna.app.home

import com.manbitna.app.api.SpotlightRow
import org.junit.Assert.assertEquals
import org.junit.Test

/** 044 FR-011, FR-023: the best hit carries its own role's actions only, three at most. */
class SpotlightRolesTest {
    private fun row(id: String, task: String? = null, membershipId: String? = null) =
        SpotlightRow(id, "task", id, null, "user", false, null, null, task, null, "student:1", membershipId)

    @Test fun bestHitCarriesItsOwnRolesActionsOnly() {
        val best = row("student:1")
        val own = (1..4).map { row("t$it", "attendance") }
        val other = row("o", "child-progress", "m2")
        assertEquals(listOf("t1", "t2", "t3"), quickActions(best, listOf(best, other) + own).map { it.id })
        assertEquals(emptyList<SpotlightRow>(), quickActions(null, own))
    }
}
