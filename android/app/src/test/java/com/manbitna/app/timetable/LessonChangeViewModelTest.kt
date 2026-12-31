package com.manbitna.app.timetable

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ChangePreview
import com.manbitna.app.api.ConfirmChange
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.LessonChange
import com.manbitna.app.api.LessonChoice
import com.manbitna.app.api.LessonOptions
import com.manbitna.app.api.LessonPlace
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.ScopePreview
import com.manbitna.app.api.TimetableChange
import com.manbitna.app.api.TimetableLesson
import com.manbitna.app.api.TimetableWeek
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.api.WeekDay
import com.manbitna.app.api.confirmChangeJson
import com.manbitna.app.api.parseLessonOptions
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 064 T050 (US6, FR-045): a day at a time, a list of times, confirm, refusal, no connection, undo. */
@RunWith(RobolectricTestRunner::class) // org.json
@Config(sdk = [34])
class LessonChangeViewModelTest {

    private val lesson = TimetableLesson(
        "s-1", "2027-01-12", "08:00", "09:00", NamedRef("g-1", "الأولى أ"), NamedRef("t-1", "أمينة"), NamedRef("r-1", "غرفة ١"),
        status = "scheduled", canChange = true, fingerprint = "f1",
    )
    private val other = lesson.copy(sessionId = "s-2", start = "10:00", end = "11:00", group = NamedRef("g-2", "الثانية أ"))

    private inner class Api : FakeSchedulingApi() {
        var weekCalls = mutableListOf<Triple<String?, String, String?>>()
        var optionCalls = 0
        val previews = mutableListOf<LessonChange>()
        val confirmed = mutableListOf<ConfirmChange>()
        val undone = mutableListOf<Pair<String, String>>()
        var fail: ApiProblem? = null
        var changes = emptyList<TimetableChange>()
        var onceAllowed = true

        private fun failNow() {
            fail?.let { fail = null; throw ProblemException(it) }
        }

        override suspend fun getTimetableWeek(week: String?, subject: String, subjectId: String?): TimetableWeek {
            weekCalls.add(Triple(week, subject, subjectId))
            val from = week ?: "2027-01-10"
            return TimetableWeek(from, "2027-01-12", listOf(WeekDay(from, "الأحد"), WeekDay("2027-01-12", "الثلاثاء")), listOf(other, lesson),
                listOf(other.copy(sessionId = "s-3", date = "2027-01-13", movedFrom = "2027-01-12")), false)
        }

        override suspend fun getLessonOptions(sessionId: String, week: String): LessonOptions {
            optionCalls++
            failNow()
            return LessonOptions(
                lesson,
                times = listOf(LessonPlace("2027-01-13", "09:00", "10:00"), LessonPlace("2027-01-12", "14:00", "15:00")),
                swaps = listOf(LessonPlace("2027-01-12", "10:00", "11:00", swapWith = other)),
                teachers = listOf(LessonChoice("t-2", "رشيد", "free")),
                rooms = listOf(LessonChoice("r-2", "غرفة ٢", "free")),
            )
        }

        override suspend fun previewTimetableChange(change: LessonChange): ChangePreview {
            previews.add(change)
            failNow()
            return ChangePreview(
                before = listOf(lesson),
                after = listOf(LessonPlace(change.date ?: lesson.date, change.start ?: lesson.start, change.end ?: lesson.end)),
                once = ScopePreview(onceAllowed, "2027-01-12"),
                weekly = ScopePreview(true, "2027-01-12"),
                fingerprints = mapOf("s-1" to "f1"),
            )
        }

        override suspend fun applyTimetableChange(change: ConfirmChange): TimetableChange {
            confirmed.add(change)
            failNow()
            return TimetableChange("c-1", change.change.action, change.scope, "تغيّرت الحصة", "نبيلة", "2027-01-10T09:00:00Z", canUndo = true)
        }

        override suspend fun listTimetableChanges(): List<TimetableChange> = changes

        override suspend fun undoTimetableChange(changeId: String, clientId: String): TimetableChange {
            undone.add(changeId to clientId)
            failNow()
            return TimetableChange("c-2", "move", "once", "", "", "", canUndo = false)
        }
    }

    private suspend fun loaded(api: Api) = LessonChangeViewModel(api).also { it.load() }

    @Test
    fun showsOneDayOfTheWeekInOrderAndAnotherSubject() = runBlocking {
        val api = Api()
        val vm = loaded(api)

        assertEquals("2027-01-12", vm.day)
        assertEquals(listOf("s-1", "s-2"), vm.lessons.map { it.sessionId })
        assertEquals(listOf("s-3"), vm.movedAway.map { it.sessionId })
        vm.selectDay("2027-01-10")
        assertTrue(vm.lessons.isEmpty())

        vm.show("teacher", "t-1")
        assertEquals(Triple("2027-01-10", "teacher", "t-1"), api.weekCalls.last())
        vm.moveWeek(1)
        assertEquals(Triple("2027-01-17", "teacher", "t-1"), api.weekCalls.last())
    }

    @Test
    fun listsTheTimesSameDayFirstAndConfirmsOneTimeOnly() = runBlocking {
        val api = Api()
        val vm = loaded(api)
        vm.open(lesson)
        assertEquals(LessonStep.Menu, vm.step)

        vm.pick(LessonStep.Times)
        assertEquals(listOf("2027-01-12", "2027-01-13"), vm.timesByDay.map { it.first })

        vm.moveTo("2027-01-12", "14:00", "15:00")
        assertEquals(LessonStep.Confirm, vm.step)
        assertEquals("once", vm.scope)
        assertTrue(vm.notifyFamilies)
        assertEquals(LessonChange("move", "s-1", date = "2027-01-12", start = "14:00", end = "15:00"), api.previews.single())

        assertNull(vm.confirm())
        val sent = api.confirmed.single()
        assertEquals("once", sent.scope)
        assertEquals(mapOf("s-1" to "f1"), sent.fingerprints)
        assertNull(vm.step)
        assertEquals("c-1", vm.made?.id)
    }

    @Test
    fun swapsWithAnotherLessonAndSendsTeacherAndRoom() = runBlocking {
        val api = Api()
        val vm = loaded(api)
        vm.open(lesson)
        vm.pick(LessonStep.Times)
        vm.swapWith("s-2")
        vm.open(lesson)
        vm.chooseTeacher("t-2")
        vm.open(lesson)
        vm.chooseRoom("r-2")
        assertEquals(
            listOf(
                LessonChange("swap", "s-1", withSessionId = "s-2"),
                LessonChange("teacher", "s-1", teacherId = "t-2"),
                LessonChange("room", "s-1", roomId = "r-2"),
            ),
            api.previews,
        )
    }

    @Test
    fun aTypedTimeIsCheckedBeforeContinuingAndARefusalStaysThere() = runBlocking {
        val api = Api()
        val vm = loaded(api)
        vm.open(lesson)
        vm.pick(LessonStep.Typed)
        api.fail = ApiProblem(422, "place_taken", "المعلّمة مشغولة")
        vm.moveTo("2027-01-13", "08:30", "09:30")
        assertEquals(LessonStep.Typed, vm.step)
        assertEquals("place_taken", vm.problem?.code)
        vm.moveTo("2027-01-13", "11:00", "12:00")
        assertEquals(LessonStep.Confirm, vm.step)
        assertNull(vm.problem)
    }

    @Test
    fun cancellingOnceGoesToThe038FlowAndWeeklyGoesHere() = runBlocking {
        val api = Api().apply { onceAllowed = false }
        val vm = loaded(api)
        vm.open(lesson)
        vm.cancelLesson()
        assertEquals(LessonStep.Confirm, vm.step)
        assertTrue("once is always possible for a cancellation", vm.canConfirm)
        assertEquals("s-1", vm.confirm())
        assertTrue(api.confirmed.isEmpty())
        assertNull(vm.step)

        vm.open(lesson)
        vm.cancelLesson()
        vm.scope = "weekly"
        assertNull(vm.confirm())
        assertEquals("cancel", api.confirmed.single().change.action)
    }

    @Test
    fun withoutConnectionNothingIsSavedAndTheRetryKeepsTheClientId() = runBlocking {
        val api = Api()
        val vm = loaded(api)
        vm.open(lesson)
        vm.moveTo("2027-01-12", "14:00", "15:00")
        api.fail = TransportFailure.Offline.problem()
        vm.confirm()
        assertEquals(LessonStep.Confirm, vm.step)
        assertEquals(0, vm.problem?.status)
        vm.confirm()
        assertEquals(api.confirmed[0].clientId, api.confirmed[1].clientId)
        assertNull(vm.step)
    }

    @Test
    fun aLessonChangedMeanwhileIsShownAsItIsNow() = runBlocking {
        val api = Api()
        val vm = loaded(api)
        vm.open(lesson)
        vm.moveTo("2027-01-12", "14:00", "15:00")
        api.fail = ApiProblem(409, "lesson_changed", "تغيّرت")
        vm.confirm()
        assertEquals(LessonStep.Confirm, vm.step)
        assertEquals("lesson_changed", vm.problem?.code)
        assertEquals(2, api.previews.size)
        assertEquals(2, api.weekCalls.size)
        vm.confirm()
        assertNotEquals(api.confirmed[0].clientId, api.confirmed[1].clientId)
    }

    @Test
    fun undoesARecentChangeAndKeepsItsIdForARetry() = runBlocking {
        val change = TimetableChange("c-9", "move", "once", "نقلت", "نبيلة", "2027-01-10T09:00:00Z", canUndo = true)
        val api = Api().apply { changes = listOf(change) }
        val vm = loaded(api)
        assertEquals(listOf(change), vm.changes)

        api.fail = TransportFailure.Timeout.problem()
        vm.undo("c-9")
        assertEquals(0, vm.problem?.status)
        api.changes = emptyList()
        vm.undo("c-9")
        assertEquals(api.undone[0], api.undone[1])
        assertTrue(vm.undone)
        assertTrue(vm.changes.isEmpty())
    }

    @Test
    fun speaksTheContract() {
        val o = confirmChangeJson(ConfirmChange(LessonChange("move", "s-1", date = "2027-01-13", start = "08:30", end = "09:30"), "k", "weekly", mapOf("s-1" to "f"), false, "replace"))
        assertEquals("k", o.getString("clientId"))
        assertEquals("move", o.getString("action"))
        assertEquals("replace", o.getString("singleChanges"))
        assertEquals(false, o.getBoolean("notifyFamilies"))
        assertEquals("f", o.getJSONObject("fingerprints").getString("s-1"))
        assertTrue(!o.has("teacherId") && !o.has("roomId"))

        val l = """{"sessionId":"s","date":"2027-01-12","start":"08:00","end":"09:00","group":{"id":"g","name":"أ"},"status":"scheduled","fingerprint":"f","canChange":true}"""
        val options = parseLessonOptions(
            JSONObject("""{"lesson":$l,"times":[{"date":"2027-01-12","start":"10:00","end":"11:00","room":{"id":"r","name":"٢"},"roomChanged":true,"warnings":[{"code":"rest_day","severity":"warn","text":"راحة"}]}],"swaps":[{"date":"2027-01-12","start":"10:00","end":"11:00","swapWith":$l}],"blocks":[],"teachers":[{"id":"t","name":"رشيد","section":"busy","busyWith":"ب","busyUntil":"10:00"}],"rooms":[]}"""),
        )
        assertNull(options.lesson.teacher)
        assertEquals("٢", options.times.single().room?.name)
        assertEquals("راحة", options.times.single().warnings.single().text)
        assertEquals("s", options.swaps.single().swapWith?.sessionId)
        assertEquals("10:00", options.teachers.single().busyUntil)
    }
}
