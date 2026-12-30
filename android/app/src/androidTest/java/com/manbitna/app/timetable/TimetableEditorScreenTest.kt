package com.manbitna.app.timetable

import com.manbitna.app.api.StaffCreationOptions

import android.content.res.Configuration
import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.manbitna.app.R
import com.manbitna.app.api.CalendarDay
import com.manbitna.app.api.ProjectedSlot
import com.manbitna.app.api.WeekSubject
import com.manbitna.app.api.AcademicYear
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AvailabilityWindow
import com.manbitna.app.api.CalendarException
import com.manbitna.app.api.ChangesPreview
import com.manbitna.app.api.GroupEnrolment
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.GroupRoster
import com.manbitna.app.api.GroupSummary
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.OfficeToday
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.Programme
import com.manbitna.app.api.PublishPreview
import com.manbitna.app.api.Publication
import com.manbitna.app.api.Room
import com.manbitna.app.api.SavedSlot
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.StaffDirectory
import com.manbitna.app.api.SessionChange
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.StaffContact
import com.manbitna.app.api.StaffDetail
import com.manbitna.app.api.StaffEndResult
import com.manbitna.app.api.StaffSummary
import com.manbitna.app.api.TeachingAssignment
import com.manbitna.app.api.Term
import com.manbitna.app.api.TimetableCheck
import com.manbitna.app.api.TimetableDetail
import com.manbitna.app.api.TimetableSlot
import com.manbitna.app.api.TimetableSummary
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import java.util.Locale
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** T073 (US4): instrumented Compose UI test for the phone timetable editor. */
@RunWith(AndroidJUnit4::class)
class TimetableEditorScreenTest {

    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    @Test
    fun showsDayTabsFromFirstTeachingDaySlotListGapsAndInlineProblem() {
        val id = "tt-1"
        val summary = TimetableSummary(id, "regular", "الأسبوع العادي", "draft", "2026-12-06", null, null, 2, null, null)
        val slots = listOf(
            TimetableSlot("sl-1", "sk-1", id, "g-1", "الأولى أ", 7, "08:00", "09:00", "st-1", "أمينة", "rm-1", "غرفة ١", 1),
            TimetableSlot("sl-2", "sk-2", id, "g-3", "الثالثة أ", 7, "10:00", "11:00", "st-1", "أمينة", "rm-1", "غرفة ١", 1),
        )
        val detail = TimetableDetail(summary, slots, weekOrder = listOf(7, 1, 2, 3, 4))
        val api = StubTimetableApi(detail)
        val vm = TimetableEditorViewModel(api)
        runBlocking { vm.openVersion(id) }
        val host = rule.activity
        val config = Configuration(host.resources.configuration).apply { setLocale(Locale.forLanguageTag("ar")) }
        val arabic = host.createConfigurationContext(config)

        rule.setContent {
            CompositionLocalProvider(LocalContext provides arabic, LocalConfiguration provides config) {
                MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                    TimetableEditorScreen(
                        vm = vm,
                        timetableId = id,
                        groups = listOf(GroupRef("g-1", "الأولى أ")),
                        staff = SlotChoices(listOf(NamedRef("st-1", "أمينة")), rooms = listOf(NamedRef("rm-1", "غرفة ١"))),
                    )
                }
            }
        }

        rule.onNode(hasText("الأحد") and hasClickAction()).assertIsSelected().assertIsDisplayed()
        rule.onNode(hasText("الأولى أ") and hasClickAction()).assertIsDisplayed()
        rule.onNodeWithText("09:00–10:00").performScrollTo().assertIsDisplayed()
        rule.onNode(hasText("الثالثة أ") and hasClickAction()).performScrollTo().assertIsDisplayed()

        // Material3 creates the sheet from the Activity's view context, not the page's Arabic override.
        val none = host.getString(R.string.timetable_none)
        val dropdown = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.DropdownList)
        rule.onNodeWithText(arabic.getString(R.string.timetable_slot_add)).performClick()
        rule.onNode(dropdown and hasContentDescription("${host.getString(R.string.timetable_field_teacher)}: $none"))
            .performScrollTo().assertIsDisplayed().performClick()
        rule.onNode(hasText("أمينة") and hasClickAction()).performClick()
        rule.onNode(dropdown and hasContentDescription("${host.getString(R.string.timetable_field_room)}: $none"))
            .performScrollTo().assertIsDisplayed().performClick()
        rule.onNode(hasText("غرفة ١") and hasClickAction()).performClick()
        rule.onNodeWithText(host.getString(R.string.action_save)).performScrollTo().performClick()
        rule.onNodeWithText("تعارض في القاعة").performScrollTo().assertIsDisplayed()
    }
}

private class StubTimetableApi(private val detail: TimetableDetail) : SchedulingApi {
    override suspend fun getTimetable(id: String) = detail
    override suspend fun checkTimetable(id: String) = TimetableCheck(emptyList(), emptyList())
    override suspend fun addSlot(
        timetableId: String,
        groupId: String,
        weekday: Int,
        startTime: String,
        endTime: String,
        teacherId: String?,
        roomId: String?,
    ): SavedSlot {
        assertEquals(detail.summary.id, timetableId)
        assertEquals("g-1", groupId)
        assertEquals(7, weekday)
        assertEquals("08:00", startTime)
        assertEquals("09:00", endTime)
        assertEquals("st-1", teacherId)
        assertEquals("rm-1", roomId)
        throw ProblemException(ApiProblem(409, "slot_clash", "تعارض في القاعة"))
    }

    override suspend fun listAcademicYears(): List<AcademicYear> = emptyList()
    override suspend fun createAcademicYear(label: String, startsOn: String, endsOn: String): AcademicYear = error("unused")
    override suspend fun createTerm(yearId: String, label: String, startsOn: String, endsOn: String): Term = error("unused")
    override suspend fun listProgrammes(includeDisabled: Boolean): List<Programme> = emptyList()
    override suspend fun createProgramme(name: String, teachingDays: List<Int>?): Programme = error("unused")
    override suspend fun updateProgramme(id: String, name: String?, teachingDays: List<Int>?, enabled: Boolean?): Programme = error("unused")
    override suspend fun listRooms(includeArchived: Boolean): List<Room> = emptyList()
    override suspend fun createRoom(name: String, campusId: String?): Room = error("unused")
    override suspend fun archiveRoom(id: String): Room = error("unused")
    override suspend fun listCalendarExceptions(status: String?): List<CalendarException> = emptyList()
    override suspend fun draftCalendarException(kind: String, label: String, startsOn: String, endsOn: String, programmeId: String?): CalendarException = error("unused")
    override suspend fun withdrawCalendarException(id: String, reason: String): CalendarException = error("unused")
    override suspend fun listStaff(q: String?, kind: String?, directory: StaffDirectory?): List<StaffSummary> = emptyList()
    override suspend fun getStaff(id: String): StaffDetail = error("unused")
    override suspend fun getMyStaff(): StaffDetail = error("unused")
    override suspend fun createStaff(nameAr: String, kind: String, title: String?, startsOn: String, endsOn: String?, teaching: Boolean, photo: String?, options: StaffCreationOptions): StaffDetail = error("unused")
    override suspend fun endStaff(id: String, effectiveOn: String, reason: String): StaffEndResult = error("unused")
    override suspend fun replaceAvailability(id: String, windows: List<AvailabilityWindow>): List<AvailabilityWindow> = emptyList()
    override suspend fun setStaffContact(id: String, phone: String, reason: String): StaffContact = error("unused")
    override suspend fun listGroups(q: String?, includeArchived: Boolean): List<GroupSummary> = emptyList()
    override suspend fun getGroup(id: String): GroupSummary = error("unused")
    override suspend fun createGroup(programmeId: String, termId: String, label: String, capacity: Int?): GroupSummary = error("unused")
    override suspend fun listGroupTeachers(groupId: String): List<TeachingAssignment> = emptyList()
    override suspend fun assignTeacher(groupId: String, staffId: String, startsOn: String): TeachingAssignment = error("unused")
    override suspend fun endAssignment(assignmentId: String, effectiveOn: String, reason: String): TeachingAssignment = error("unused")
    override suspend fun listGroupEnrolments(groupId: String, includeEnded: Boolean): List<GroupEnrolment> = emptyList()
    override suspend fun getGroupRoster(groupId: String, on: String?): GroupRoster = error("unused")
    override suspend fun addStudentsToGroup(groupId: String, studentIds: List<String>, startsOn: String, capacityOverrideReason: String?): com.manbitna.app.api.GroupPlacement = error("unused")
    override suspend fun endEnrolment(enrolmentId: String, effectiveOn: String, reason: String): GroupEnrolment = error("unused")
    override suspend fun transferStudent(studentId: String, fromGroupId: String, toGroupId: String, effectiveOn: String, reason: String, capacityOverrideReason: String?): GroupEnrolment = error("unused")
    override suspend fun listTimetables(): List<TimetableSummary> = listOf(detail.summary)
    override suspend fun createTimetable(kind: String, label: String, effectiveFrom: String, effectiveTo: String?, cloneFromId: String?): TimetableSummary = error("unused")
    override suspend fun discardTimetable(id: String): TimetableSummary = error("unused")
    override suspend fun withdrawTimetable(id: String, reason: String): TimetableSummary = error("unused")
    override suspend fun updateSlot(slotId: String, revision: Int, weekday: Int?, startTime: String?, endTime: String?, teacherId: String?, roomId: String?): SavedSlot = error("unused")
    override suspend fun removeSlot(slotId: String, revision: Int) {}
    override suspend fun previewTimetablePublish(id: String, replacesId: String?): PublishPreview = error("unused")
    override suspend fun publishTimetable(id: String, replacesId: String?, confirmWithdrawnOneOffs: Boolean): Publication = error("unused")
    override suspend fun getPublication(id: String): Publication = error("unused")
    override suspend fun listSessions(from: String, to: String, groupId: String?): List<SessionView> = emptyList()
    override suspend fun listSessionChanges(status: String?): List<SessionChange> = emptyList()
    override suspend fun draftSessionChange(kind: String, sessionId: String?, reason: String, roomId: String?, startTime: String?, endTime: String?, teacherId: String?, groupId: String?, sessionDate: String?): SessionChange = error("unused")
    override suspend fun discardSessionChange(id: String): SessionChange = error("unused")
    override suspend fun previewChangesPublish(sessionChangeIds: List<String>, calendarExceptionIds: List<String>): ChangesPreview = error("unused")
    override suspend fun publishChanges(sessionChangeIds: List<String>, calendarExceptionIds: List<String>, notifyFamilies: Boolean): ChangesPreview = error("unused")
    override suspend fun getMySessions(from: String, to: String): List<SessionView> = emptyList()
    override suspend fun getStudentSessions(studentId: String, from: String, to: String): List<SessionView> = emptyList()
    override suspend fun listSubjectSessions(subject: WeekSubject, from: String, to: String): List<SessionView> = emptyList()
    override suspend fun getCalendarWeek(subject: WeekSubject, from: String, to: String): List<CalendarDay> = emptyList()
    override suspend fun getTimetableProjection(timetableId: String, subject: WeekSubject, from: String, to: String): List<ProjectedSlot> = emptyList()
    override suspend fun getOfficeToday(date: String?): OfficeToday = error("unused")
}
