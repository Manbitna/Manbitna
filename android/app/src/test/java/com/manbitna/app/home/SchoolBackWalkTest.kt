package com.manbitna.app.home

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.manbitna.app.R
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * 022 FR-002: system Back removes exactly one entry on every `SchoolPage`. The stack is driven the way
 * `SignedInSchool` drives it (a state that recomposes the navigator), and Back goes through the
 * activity's dispatcher, which is where the real gesture ends up. The first version of the handler
 * kept the first, one-entry stack and this test failed on every page.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class SchoolBackWalkTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val roles = listOf("director", "teacher", "guardian", "student", "finance_officer")
    private val permissions = setOf("manage_roles", "contact_visibility", "tuition")
    private val removed = mutableListOf<Int>()

    private lateinit var navigator: SchoolNavigator
    private var current: SchoolNavigation? = null

    private var role by mutableStateOf("director")
    private var hosted = false

    private fun host(next: String) {
        removed.clear()
        role = next
        if (!hosted) {
            hosted = true
            rule.setContent {
                var saved by rememberSaveable { mutableStateOf<ArrayList<String>?>(null) }
                val navigation = SchoolNavigation.restore("scope", saved.orEmpty())
                current = navigation
                navigator = schoolNavigator(
                    navigation, SchoolAccess(role, permissions, verifiedCoverCoordinator = true, scanEntrance = true),
                    updateNavigation = { saved = it.save() },
                    removeState = { removed += it },
                    dropDraft = {},
                )
            }
        }
        rule.waitForIdle()
    }

    private fun back() {
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
        rule.waitForIdle()
    }

    private fun route(page: SchoolPage) = SchoolRoute(page, "id-1", "group", "2026-12-12")

    @Test
    fun everyPageIsReachedByAtLeastOneRole() {
        val unreachable = SchoolPage.entries.filter { page ->
            roles.none { SchoolAccess(it, permissions, true, scanEntrance = true).allows(page) }
        }
        assertTrue("no role opens $unreachable", unreachable.isEmpty())
    }

    @Test
    fun backRemovesExactlyOneEntryOnEveryPage() {
        for (role in roles) {
            host(role)
            val access = SchoolAccess(role, permissions, true, scanEntrance = true)
            for (page in SchoolPage.entries.filter { it != SchoolPage.Home && access.allows(it) }) {
                rule.runOnUiThread { navigator.open(route(page)) }
                rule.waitForIdle()
                assertEquals("$role opens $page", page, current!!.current.route.page)
                assertEquals("$role $page stack", 2, current!!.entries.size)
                back()
                assertEquals("$role Back from $page", SchoolPage.Home, current!!.current.route.page)
                assertEquals("$role Back from $page pops one", 1, current!!.entries.size)
            }
        }
    }

    @Test
    fun backPopsOneOfSeveralAndStateOfThePoppedEntryIsReleased() {
        host("director")
        rule.runOnUiThread { navigator.open(route(SchoolPage.Students)) }
        rule.waitForIdle()
        rule.runOnUiThread { navigator.open(route(SchoolPage.StudentRecord)) }
        rule.waitForIdle()
        val top = current!!.current.key
        back()
        assertEquals(SchoolPage.Students, current!!.current.route.page)
        assertEquals(listOf(top), removed)
        back()
        assertEquals(SchoolPage.Home, current!!.current.route.page)
    }

    /** 009 FR-031: back, a tab and the bottom bar ask before they drop what a form holds; nothing typed, nothing asked. */
    @Test
    fun leavingAFormWithSomethingTypedAsksFirst() {
        host("director")
        val word = { id: Int -> rule.activity.getString(id) }
        rule.runOnUiThread { navigator.open(route(SchoolPage.Enrol)) }
        rule.waitForIdle()
        for (leave in listOf<() -> Unit>({ navigator.back() }, { navigator.top(SchoolRoute(SchoolPage.Students)) }, { navigator.within(SchoolRoute(SchoolPage.Groups)) })) {
            rule.runOnUiThread { navigator.guard.unsaved = { true }; leave() }
            rule.onNodeWithText(word(R.string.activities_leave_keep)).performClick()
            rule.waitForIdle()
            assertEquals(SchoolPage.Enrol, current!!.current.route.page)
            assertTrue(removed.isEmpty())
        }
        rule.runOnUiThread { navigator.top(SchoolRoute(SchoolPage.Students)) }
        rule.onNodeWithText(word(R.string.activities_leave_discard)).performClick()
        rule.waitForIdle()
        assertEquals(SchoolPage.Students, current!!.current.route.page)
    }

    @Test
    fun aFormSaysWhetherItHoldsSomething() {
        val guard = LeaveGuard()
        var typed by mutableStateOf(false)
        var shown by mutableStateOf(true)
        rule.setContent { CompositionLocalProvider(LocalLeaveGuard provides guard) { if (shown) AskBeforeLeaving { typed } } }
        rule.waitForIdle()
        assertEquals(false, guard.unsaved())
        rule.runOnUiThread { typed = true }
        rule.waitForIdle()
        assertTrue(guard.unsaved())
        rule.runOnUiThread { shown = false }
        rule.waitForIdle()
        assertEquals("a form that is gone holds nothing", false, guard.unsaved())
    }

    @Test
    fun backOnTheHomeIsLeftToTheSystem() {
        host("director")
        // The handler is disabled on a home, so the dispatcher has nothing to run: the activity finishes.
        back()
        assertEquals(1, current!!.entries.size)
    }
}
