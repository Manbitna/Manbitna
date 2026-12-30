package com.manbitna.app.attendance

import android.content.Context
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.OutstandingItemDto
import com.manbitna.app.api.RegisterCanDto
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.home.lateRegisters
import com.manbitna.app.sessioncancel.SessionCancelApi
import com.manbitna.app.sessioncancel.SessionCancelMenu
import com.manbitna.app.sessioncancel.SessionCancelPreview
import com.manbitna.app.ui.theme.MbTheme
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.lang.reflect.Proxy
import java.time.LocalDateTime

/** What a register offers (004 FR-028 to FR-030, 038 FR-052) and when Home says the sessions ended. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class RegisterChoicesTest {
    @get:Rule val rule = createComposeRule()
    private val context = ApplicationProvider.getApplicationContext<Context>()

    private fun correction(excuse: Boolean, waiting: String? = null) {
        val store = InMemoryRegisterStore()
        val school = FakeSchool(listOf("p-1"))
        school.registers["s-1"] = registerView("s-1", listOf(RosterEntryDto("p-1", "سلمى", "absent")), status = "submitted", canWrite = false)
            .let { it.copy(can = RegisterCanDto(write = false, submit = false, correct = true, release = false, submitLate = false, excuse = excuse)) }
        school.status = "submitted"
        val engine = SyncEngine(store, school, TEACHER_A)
        runBlocking {
            if (waiting != null) {
                engine.recordMark("s-1", "p-1", waiting)
                engine.flush("s-1")
            }
        }
        val vm = RegisterViewModel(school, engine)
        rule.setContent { MbTheme(reducedMotion = true) { CorrectionSheet(vm, "s-1", "p-1", onDone = {}) } }
    }

    @Test
    fun whoMayNotExcuseAnAbsenceIsNotOfferedIt() {
        correction(excuse = false)
        rule.onNodeWithText("سلمى").assertIsDisplayed()
        rule.onAllNodesWithText(context.getString(R.string.mark_excused_short)).assertCountEquals(0)
        rule.onNodeWithText(context.getString(R.string.mark_late)).assertIsDisplayed()
    }

    @Test
    fun whoMayExcuseAnAbsenceIsOfferedIt() {
        correction(excuse = true)
        rule.onNodeWithText(context.getString(R.string.mark_excused_short)).assertIsDisplayed()
    }

    @Test
    fun aMarkThatCouldNotBeSentIsChosenInTheCorrection() {
        correction(excuse = false, waiting = "late")
        rule.onNodeWithText(context.getString(R.string.mark_late)).assertIsSelected()
    }

    @Test
    fun aRegisterPastItsWindowSaysWhoRecordsIt() {
        val school = FakeSchool(listOf("p-1"))
        school.registers["s-1"] = registerView("s-1", pupils("p-1"), status = "untouched", canWrite = false, windowEndsAt = "2026-11-01T08:00:00Z")
        val vm = RegisterViewModel(school)
        rule.setContent { MbTheme(reducedMotion = true) { RegisterScreen(vm, "s-1") } }
        rule.onNodeWithText(context.getString(R.string.register_closed_note)).assertIsDisplayed()
    }

    @Test
    fun cancellingIsReachedFromTheHeadersMenuAlsoWhenThePageOnlySaysWhyNot() {
        // The lesson has started: the item stays, and the page it opens gives the reason.
        val preview = SessionCancelPreview("s-1", "r", "الأولى أ", canCancel = false, refusal = "بدأت الحصة. اتصل بالإدارة.")
        val api = Proxy.newProxyInstance(SessionCancelApi::class.java.classLoader, arrayOf(SessionCancelApi::class.java)) { self, method, args ->
            if (method.name == "equals") self === args[0] else preview
        } as SessionCancelApi
        var opened = 0
        rule.setContent { MbTheme(reducedMotion = true) { SessionCancelMenu(api, "s-1") { opened++ } } }
        rule.onNodeWithContentDescription(context.getString(R.string.nav_more)).performClick()
        rule.onNodeWithText(context.getString(R.string.session_cancel_action)).performClick()
        rule.runOnIdle { assertEquals(1, opened) }
    }

    @Test
    fun homeNamesAnEndTimeOnlyWhenEveryLateSessionHasEnded() {
        fun late(id: String, end: String) =
            OutstandingItemDto(AttendanceSessionRef(id, GroupRef("g-$id", "الأولى أ"), "2026-11-01", "08:00", end), "day", "untouched", "2026-11-01T10:00:00Z", true, null, false)
        val items = listOf(late("s-1", "09:00"), late("s-2", "14:30"))
        val running = lateRegisters(items, LocalDateTime.parse("2026-11-01T13:55"))
        assertNull("one session is still running", running.endedAt)
        assertEquals("s-1", running.oldest?.session?.id)
        assertEquals("14:30", lateRegisters(items, LocalDateTime.parse("2026-11-01T14:30")).endedAt)
        assertNull("another day", lateRegisters(items, LocalDateTime.parse("2026-11-02T14:30")).endedAt)
    }
}
