package com.manbitna.app.ui.components

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 046 FR-021, FR-022: selection and list state. */
class DataViewStateTest {
    private val loaded = listOf("a", "b", "c")
    private val picked = MbDataViewState().startSelecting("a").toggle("b", loaded)

    @Test fun `holding a row starts selecting and a tap ticks and unticks`() {
        assertTrue(picked.selecting)
        assertEquals(setOf("a", "b"), picked.ids)
        val none = picked.toggle("a", loaded).toggle("b", loaded)
        assertTrue("unticking the last row stays in selection", none.selecting)
        assertEquals(0, none.selectedCount(96))
    }

    @Test fun `a new view, search or filter clears the selection`() {
        for (next in listOf(picked.withView("archived"), picked.withQuery("x"), picked.withFilters(mapOf("group" to "g1")))) {
            assertFalse(next.selecting)
            assertTrue(next.ids.isEmpty())
        }
    }

    @Test fun `the same view, search or filter and a new order keep it`() {
        for (next in listOf(picked.withView(null), picked.withQuery(""), picked.withFilters(emptyMap()), picked.withFilters(emptyMap(), "-name"))) {
            assertEquals(picked.ids, next.ids)
        }
    }

    @Test fun `every result is a flag that covers rows not loaded`() {
        val all = picked.selectAll()
        assertTrue(all.ids.isEmpty())
        assertTrue(all.isSelected("not loaded yet"))
        assertEquals(96, all.selectedCount(96))
    }

    @Test fun `unticking one of every result keeps the other loaded rows`() {
        val next = picked.selectAll().toggle("b", loaded)
        assertFalse(next.all)
        assertEquals(setOf("a", "c"), next.ids)
    }

    @Test fun `empty filter values are no filter, and clearing keeps view and order`() {
        val state = MbDataViewState(view = "v", sort = "name").withQuery("x").withFilters(mapOf("group" to "g1", "kind" to ""))
        assertEquals(mapOf("group" to "g1"), state.filters)
        assertEquals(MbDataViewState(view = "v", sort = "name"), state.cleared())
    }

    @Test fun `leaving selection forgets it`() {
        assertEquals(MbDataViewState(), picked.leaveSelection())
    }

    @Test fun `danger action flag round trips`() {
        assertFalse(MbDataAction("Accept", icon = 0) {}.danger)
        assertTrue(MbDataAction("Decline", icon = 0, danger = true) {}.danger)
    }
}
