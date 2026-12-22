package com.manbitna.app.home

import androidx.compose.material3.Text
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import com.manbitna.api.DataRevision
import com.manbitna.app.account.AccountPage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 028 FR-036, FR-037: what a page loaded outlives navigation, and loads run only when something changed. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class KeptScreensTest {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun `a value is kept by route and name until its inputs change`() {
        val store = KeptScreens()
        val first = store.get("students", "list", listOf("a")) { Any() }
        assertSame(first, store.get("students", "list", listOf("a")) { Any() })
        assertTrue(first !== store.get("groups", "list", listOf("a")) { Any() })
        val replaced = store.get("students", "list", listOf("b")) { Any() }
        assertTrue(first !== replaced)
        assertSame(replaced, store.get("students", "list", listOf("b")) { Any() })
    }

    @Test
    fun `the least recently shown route is dropped past the capacity`() {
        val store = KeptScreens(capacity = 2)
        val home = store.get("home", "x", emptyList()) { Any() }
        store.get("week", "x", emptyList()) { Any() }
        // Home shown again, so the week is the oldest when a third page arrives.
        store.get("home", "x", emptyList()) { Any() }
        store.get("inbox", "x", emptyList()) { Any() }
        assertEquals(2, store.routeCount)
        assertSame(home, store.get("home", "x", emptyList()) { Any() })
        val week = store.get("week", "x", emptyList()) { "fresh" }
        assertEquals("fresh", week)
    }

    @Test
    fun `a gate runs for a new stamp only and not after a load that did not complete`() {
        val gate = LoadGate()
        assertTrue(gate.shouldRun(listOf("a", 0, 0L)))
        gate.completed(listOf("a", 0, 0L))
        assertFalse(gate.shouldRun(listOf("a", 0, 0L)))
        assertTrue(gate.shouldRun(listOf("a", 1, 0L)))
        assertTrue(gate.shouldRun(listOf("a", 0, 1L)))
        assertTrue(gate.shouldRun(listOf("b", 0, 0L)))
    }

    @Test
    fun `only a successful change counts as a new revision`() {
        val before = DataRevision.value
        DataRevision.record("GET", 200)
        DataRevision.record("POST", 422)
        DataRevision.record("HEAD", 204)
        assertEquals(before, DataRevision.value)
        DataRevision.record("POST", 201)
        DataRevision.record("delete", 204)
        assertEquals(before + 2, DataRevision.value)
    }

    @Test
    fun `forms, the register being marked and the scanner take no pull`() {
        assertTrue(pullable(SchoolRoute(SchoolPage.Students)))
        assertTrue(pullable(SchoolRoute(SchoolPage.Home)))
        assertTrue(pullable(SchoolRoute(SchoolPage.Inbox)))
        assertFalse(pullable(SchoolRoute(SchoolPage.Inbox, com.manbitna.app.inbox.COMPOSE_ID)))
        assertFalse(pullable(SchoolRoute(SchoolPage.Scan)))
        assertFalse(pullable(SchoolRoute(SchoolPage.Register, "s1")))
        assertFalse(pullable(SchoolRoute(SchoolPage.Enrol)))
        assertFalse(pullable(SchoolRoute(SchoolPage.RecordPayment, "p1")))
        assertTrue(pullable(SchoolRoute(SchoolPage.Account)))
        assertFalse(pullable(SchoolRoute(SchoolPage.Account, AccountPage.LANGUAGE)))
    }

    @Test
    fun `a page that reappears does not load again, unless pulled, retried or after a change`() {
        val store = KeptScreens()
        var shown by mutableStateOf(true)
        var attempt by mutableIntStateOf(0)
        var loads = 0
        compose.setContent {
            CompositionLocalProvider(LocalKept provides KeptOwner(store, "students")) {
                if (shown) {
                    var value by rememberKept("value") { mutableStateOf("") }
                    LoadEffect("value", attempt) { loads++; value = "loaded $loads" }
                    Text(value)
                } else {
                    Text("child page")
                }
            }
        }
        compose.waitForIdle()
        assertEquals(1, loads)

        // Into a child page and back: kept, no load.
        shown = false
        compose.waitForIdle()
        shown = true
        compose.waitForIdle()
        assertEquals(1, loads)
        compose.onNodeWithText("loaded 1").assertExists()

        // A pull runs the loads on screen.
        store.pull()
        compose.waitForIdle()
        assertEquals(2, loads)

        // A retry is a new key.
        attempt++
        compose.waitForIdle()
        assertEquals(3, loads)

        // A change sent while away: the page loads again on return, and keeps its value until then.
        shown = false
        compose.waitForIdle()
        DataRevision.record("POST", 200)
        shown = true
        compose.waitForIdle()
        assertEquals(4, loads)
    }

    @Test
    fun `a load that failed runs again on return`() {
        val store = KeptScreens()
        var shown by mutableStateOf(true)
        var loads = 0
        compose.setContent {
            CompositionLocalProvider(LocalKept provides KeptOwner(store, "groups")) {
                if (shown) LoadEffect("groups") { loads++; if (loads == 1) markFailed() }
            }
        }
        compose.waitForIdle()
        shown = false
        compose.waitForIdle()
        shown = true
        compose.waitForIdle()
        assertEquals(2, loads)
        shown = false
        compose.waitForIdle()
        shown = true
        compose.waitForIdle()
        assertEquals(2, loads)
    }
}
