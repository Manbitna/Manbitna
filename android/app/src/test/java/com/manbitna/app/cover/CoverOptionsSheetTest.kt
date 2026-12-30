package com.manbitna.app.cover

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.CandidateDto
import com.manbitna.app.api.CoverOptionsDto
import com.manbitna.app.api.DeskItemDto
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.StaffRef
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The decision page of an absent teacher's lesson (004 FR-006, FR-011, FR-042; 038 FR-048). */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class CoverOptionsSheetTest {
    @get:Rule
    val rule = createComposeRule()

    private val session = AttendanceSessionRef("s-1", GroupRef("g-1", "الأولى أ"), "2026-11-01", "08:00", "09:00")
    private val item = DeskItemDto(session, "a-1", "confirmed", StaffRef("st-a", "أمينة"), "pending")
    private val options = CoverOptionsDto(
        session, listOf(CandidateDto("st-1", "خالد", "regular", true), CandidateDto("st-2", "سمية", "regular", true, teaching = false)),
        emptyList(), emptyList(), "confirmed", changeReasonRequired = true, canCancel = true,
    )
    private var cancelled = 0

    private fun show(api: FakeAttendanceApi) = rule.setContent {
        MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
            CoverOptionsSheet(CoverOptionsViewModel(api), item, {}, onCancelSession = { cancelled++ })
        }
    }

    @Test
    fun aStartedLessonAsksWhyListsTeachersFirstAndCancelsThroughTheSharedConfirmation() {
        val api = FakeAttendanceApi().apply { coverOptions = options }
        show(api)
        rule.onNodeWithText("سبب القرار المتأخر", substring = true).assertIsDisplayed()
        rule.onNodeWithText("اختر المعلّم").performScrollTo().performClick()
        rule.onNodeWithText("موظفون آخرون").assertExists()

        rule.onNodeWithText("إلغاء الحصة لغياب المعلّم").performScrollTo().performClick()
        assertEquals(1, cancelled)
        assertTrue("the desk itself cancels nothing", api.coverHistory.isEmpty())
    }

    @Test
    fun aCoordinatorSeesNoCancellation() {
        show(FakeAttendanceApi().apply { coverOptions = options.copy(canCancel = false) })
        rule.onNodeWithText("اختر المعلّم").assertExists()
        assertTrue(rule.onAllNodesWithText("إلغاء الحصة لغياب المعلّم").fetchSemanticsNodes().isEmpty())
    }

    @Test
    fun anUnconfirmedAbsenceIsConfirmedBeforeAnyForm() {
        show(FakeAttendanceApi().apply { coverOptions = options.copy(absenceStatus = "reported") })
        rule.onNodeWithText("هذا الغياب لم يُؤكَّد بعد.").assertIsDisplayed()
        rule.onNodeWithText("تأكيد الغياب").assertIsDisplayed()
        assertTrue(rule.onAllNodesWithText("اختر المعلّم").fetchSemanticsNodes().isEmpty())
    }
}
