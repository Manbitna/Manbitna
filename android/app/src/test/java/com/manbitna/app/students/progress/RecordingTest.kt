package com.manbitna.app.students.progress

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.LessonInput
import com.manbitna.app.api.PassageChoice
import com.manbitna.app.api.PassageOptions
import com.manbitna.app.api.PassageRef
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.ProgressAbsences
import com.manbitna.app.api.ProgressApi
import com.manbitna.app.api.ProgressMap
import com.manbitna.app.api.ProgressReport
import com.manbitna.app.api.RecitationKind
import com.manbitna.app.api.RecitationPupil
import com.manbitna.app.api.RecitationSheet
import com.manbitna.app.api.RecitationSurah
import com.manbitna.app.api.RecordedLesson
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.api.parseProgressReport
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A school that keeps lessons by id as the server does (029 FR-035). Fictional pupils. */
internal class FakeProgressApi : ProgressApi {
    var groupUnit: Pair<String, Int?>? = null
    override suspend fun setGroupUnit(groupId: String, unit: String, size: Int?) {
        groupUnit = unit to size
    }
    val lessons = linkedMapOf<String, Pair<String, LessonInput>>()
    val writes = mutableListOf<String>()
    val absent = mutableSetOf("p3")
    /** The next write is recorded, then its answer is lost. */
    var loseAnswer = false
    var offline = false
    var refuse: (studentId: String) -> Map<String, String> = { emptyMap() }

    val kinds = listOf(RecitationKind("new", "الحفظ الجديد"), RecitationKind("recent", "المراجعة القريبة"))
    val surahs = listOf(RecitationSurah(1, "الفاتحة", 7), RecitationSurah(2, "البقرة", 285))

    fun around(n: Int) = PassageChoice(
        "$n-$n", "صفحة $n",
        previous = PassageRef("${n - 1}-${n - 1}", "صفحة ${n - 1}").takeIf { n > 1 }, next = PassageRef("${n + 1}-${n + 1}", "صفحة ${n + 1}"),
    )

    private fun answer() {
        if (offline) throw ProblemException(TransportFailure.Offline.problem())
    }

    private fun written(id: String) {
        writes += id
        if (loseAnswer) {
            loseAnswer = false
            throw ProblemException(TransportFailure.Timeout.problem())
        }
    }

    override suspend fun recitation(groupId: String, date: String?): RecitationSheet {
        answer()
        val day = date ?: "2026-12-29"
        return RecitationSheet(
            day, "2026-12-29", "الأولى أ", "غائب", kinds, surahs,
            listOf("p1" to "إلياس عمراني", "p2" to "بلال شريف", "p3" to "ريم قاسمي", "p4" to "سعاد بن عبد الرحمن الهاشمي").map { (id, name) ->
                RecitationPupil(
                    id, name, "وحدة التعلّم: صفحة", id in absent, around(5).takeIf { id != "p4" },
                    lessons.filterValues { it.first == id && it.second.date == day }.map { (l, v) -> RecordedLesson(l, "صفحة 5", "${v.second.mark} من 20") }.reversed(),
                )
            },
        )
    }

    override suspend fun passages(studentId: String, passage: String?): PassageOptions {
        answer()
        return PassageOptions("2026-12-29", kinds, surahs, around(passage?.substringBefore('-')?.toInt() ?: 5))
    }

    override suspend fun record(studentId: String, lessonId: String, lesson: LessonInput) {
        answer()
        lessons[lessonId]?.let {
            if (it != studentId to lesson) throw ProblemException(ApiProblem(409, "idempotency_key_reused", "سبق"))
            return written(lessonId)
        }
        val errors = refuse(studentId)
        if (errors.isNotEmpty()) throw ProblemException(ApiProblem(422, "validation_failed", "راجع الحقول", errors = errors))
        lessons[lessonId] = studentId to lesson
        written(lessonId)
    }

    val changes = mutableListOf<String>()

    override suspend fun correct(studentId: String, lessonId: String, id: String, reason: String, lesson: LessonInput) {
        answer()
        changes += "correct $lessonId ${lesson.mark} $reason"
        written(id)
    }

    override suspend fun void(studentId: String, lessonId: String, id: String, reason: String) {
        answer()
        changes += "void $lessonId $reason"
        written(id)
    }

    override suspend fun practise(studentId: String, lessonId: String, id: String, count: Int, date: String, reason: String) {
        answer()
        if (count == 0) throw ProblemException(ApiProblem(422, "validation_failed", "راجع الحقول", errors = mapOf("count" to "عدد غير صالح")))
        changes += "practise $lessonId $count $date"
        written(id)
    }

    override suspend fun report(studentId: String, period: String, on: String?): ProgressReport = parseProgressReport(JSONObject(REPORT))
    override suspend fun absences(studentId: String, period: String, on: String?): ProgressAbsences = throw NotImplementedError()
    override suspend fun map(studentId: String, memorization: Boolean, hizb: Int?, period: String, on: String?): ProgressMap = throw NotImplementedError()
    override suspend fun printable(studentId: String, period: String, on: String?) = ByteArray(0)

    companion object {
        const val REPORT = """{"canRecord":true,"student":{"id":"p1","name":"إلياس عمراني"},"attendance":true,"unit":"وحدة التعلّم: صفحة",
            "period":{"kind":"month","on":"2026-12-01","label":"ديسمبر 2026"},
            "results":[{"key":"absence","label":"الغياب","value":"1 دون عذر · 1 بعذر · النقاط المخصومة: 2","short":"يومان","detail":"الخصم: 2"},
              {"key":"memorization","label":"الحفظ","value":"15.5 من 20"},{"key":"repetition","label":"التكرار","value":"5 من 10"}],
            "goals":[],"awards":[],"subjects":[],"outstanding":[],
            "lessons":[{"passage":"صفحة 5","corrected":false,"date":"29 ديسمبر 2026","kind":"الحفظ الجديد","mark":"17","slips":"","repetition":"",
              "lessonId":"l1","values":{"date":"2026-12-29","kind":"new","passage":"5-5","mark":17,"errors":1,"prompts":0,"target":10,"done":5}}]}"""
    }
}

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class RecordingTest {
    private val api = FakeProgressApi()
    private var made = 0
    private val sheet = RecitationViewModel(api, "g1") { "id-${++made}" }

    /** 061 FR-032: a size goes only with verses. */
    @Test fun oneUnitIsGivenToThePupilsWithoutOne(): Unit = runBlocking {
        sheet.groupSize = "5"
        sheet.groupUnit = "page"
        sheet.applyGroupUnit()
        assertEquals("page" to null, api.groupUnit)
        sheet.groupUnit = "verses"
        sheet.applyGroupUnit()
        assertEquals("verses" to 5, api.groupUnit)
    }

    /** FR-033: the pupil after, past the absent one. */
    @Test fun savingAPupilLeadsToTheNextWhoIsThere(): Unit = runBlocking {
        sheet.load()
        assertEquals("p1", sheet.open)
        assertNull("the keyboard waits for the teacher", sheet.advancedTo)
        sheet.drafts.getValue("p1").mark = "17"
        sheet.save("p1")
        assertEquals("p2" to "p2", sheet.open to sheet.advancedTo)
        assertEquals("17 من 20", sheet.sheet!!.pupils.first().recorded.single().mark)
        sheet.save("p2")
        assertEquals("the absent pupil is passed over", "p4", sheet.open)
        assertFalse(sheet.writable(sheet.sheet!!.pupils[2]))
        sheet.toggle("p3")
        assertFalse("p3" in sheet.drafts)
    }

    /** FR-035, FR-036: the answer was lost, so the teacher sends again. */
    @Test fun aRetryAfterATimeoutRecordsOnce(): Unit = runBlocking {
        sheet.load()
        val draft = sheet.drafts.getValue("p1").apply { mark = "17"; errors = "2" }
        api.loseAnswer = true
        sheet.save("p1")
        assertEquals(SaveProblem.NotSaved, draft.problem)
        assertEquals("17" to "2", draft.mark to draft.errors)
        assertEquals("p1", sheet.open)
        sheet.save("p1")
        assertEquals("the same id twice", 1, api.writes.toSet().size)
        assertEquals(2, api.writes.size)
        assertEquals(1, api.lessons.size)
        assertEquals("p2", sheet.open)
    }

    /** FR-036: nothing leaves the phone, nothing is lost, nothing is queued. */
    @Test fun withoutAConnectionTheValuesStayUntilTheTeacherSendsAgain(): Unit = runBlocking {
        sheet.load()
        val draft = sheet.drafts.getValue("p1").apply { mark = "12" }
        val id = draft.id
        api.offline = true
        sheet.save("p1")
        assertEquals(SaveProblem.NotSaved, draft.problem)
        assertEquals("12", draft.mark)
        assertTrue(api.lessons.isEmpty())
        api.offline = false
        sheet.save("p1")
        assertEquals(listOf(id), api.lessons.keys.toList())
    }

    /** FR-035: other values under an id the school already has. */
    @Test fun aChangeAfterALostAnswerIsNotRecordedOverTheFirst(): Unit = runBlocking {
        sheet.load()
        val draft = sheet.drafts.getValue("p1").apply { mark = "17" }
        val id = draft.id
        api.loseAnswer = true
        sheet.save("p1")
        draft.mark = "11"
        sheet.save("p1")
        assertEquals(SaveProblem.Reused, draft.problem)
        assertEquals(17, api.lessons.getValue(id).second.mark)
        assertEquals("the recorded lesson is on show", 1, sheet.sheet!!.pupils.first().recorded.size)
        assertNotEquals(id, draft.id)
        assertEquals("11", draft.mark)
    }

    /** FR-033: one refusal never loses or blocks another. */
    @Test fun oneRefusedPupilKeepsTheirValuesAndTheOthersAreSaved(): Unit = runBlocking {
        sheet.load()
        api.refuse = { if (it == "p1") mapOf("mark" to "علامة من 0 إلى 20.") else emptyMap() }
        val refused = sheet.drafts.getValue("p1").apply { mark = "25" }
        sheet.save("p1")
        assertEquals("علامة من 0 إلى 20.", refused.refused["mark"])
        assertNull(refused.problem)
        sheet.toggle("p2")
        sheet.drafts.getValue("p2").mark = "14"
        sheet.save("p2")
        assertEquals(listOf("p2"), api.lessons.values.map { it.first })
        sheet.toggle("p1")
        assertEquals("25", sheet.drafts.getValue("p1").mark)
        assertEquals(refused.id, sheet.drafts.getValue("p1").id)
    }

    /** FR-033: marked absent by someone else while the teacher typed. */
    @Test fun aPupilMarkedAbsentMeanwhileKeepsWhatWasTypedBesideTheRefusal(): Unit = runBlocking {
        sheet.load()
        sheet.drafts.getValue("p1").mark = "15"
        api.absent += "p1"
        api.refuse = { mapOf("date" to "التلميذ مسجَّل غائبًا في هذا اليوم.") }
        sheet.save("p1")
        val pupil = sheet.sheet!!.pupils.first()
        assertTrue(pupil.absent && sheet.writable(pupil))
        assertEquals("15", sheet.drafts.getValue("p1").mark)
    }

    /** FR-032: what was typed goes to the date on show. */
    @Test fun theDateOnShowIsTheOneRecorded(): Unit = runBlocking {
        sheet.load()
        sheet.drafts.getValue("p1").mark = "15"
        sheet.setDate("2026-12-28")
        sheet.save("p1")
        assertEquals("2026-12-28" to 15, api.lessons.values.single().second.let { it.date to it.mark })
    }

    /** FR-034: the neighbours of the passage, and any other one. */
    @Test fun theTeacherStepsOrTypesAnotherPassage(): Unit = runBlocking {
        val draft = LessonDraft("2026-12-29", api.around(5))
        draft.step(api, "p1", draft.choice!!.next!!)
        assertEquals(api.around(6), draft.choice)
        api.offline = true
        draft.step(api, "p1", draft.choice!!.next!!)
        assertEquals("the way back stays without a connection", "7-7" to "6-6", draft.choice!!.passage to draft.choice!!.previous!!.passage)
        assertEquals("7-7", draft.input().passage)
        draft.choosing = true
        draft.surah = "2"
        draft.from = "1"
        draft.to = "x"
        val typed = draft.input()
        assertNull("typed verses replace the proposed passage", typed.passage)
        assertEquals("text that is no number is for the school to refuse", Triple(2, 1, -1), Triple(typed.surah, typed.from, typed.to))
        assertNull("no mark is unassessed", typed.mark)
    }

    /** FR-024, FR-031: a row of the report opens what was typed. */
    @Test fun aLessonIsCorrectedVoidedAndPractisedFromTheReport(): Unit = runBlocking {
        val vm = StudentProgressViewModel(api, "p1")
        vm.load()
        vm.correct("l1")
        val task = vm.task!!
        assertEquals("17" to "5-5", task.draft.mark to task.draft.choice!!.passage)
        task.draft.mark = "18"
        task.draft.reason = "خطأ في الكتابة"
        api.loseAnswer = true
        assertFalse(vm.save(task))
        assertEquals(SaveProblem.NotSaved, vm.task!!.draft.problem)
        val reads = vm.retries
        assertTrue(vm.save(task))
        assertNull(vm.task)
        assertEquals("the page reads again", reads + 1, vm.retries)
        assertEquals(1, api.writes.toSet().size)

        vm.practise("l1", "", "2026-12-29")
        vm.task!!.draft.count = "كثير"
        vm.save(vm.task!!)
        assertEquals("عدد غير صالح", vm.task!!.draft.refused["count"])
        vm.task!!.draft.count = "-2"
        vm.save(vm.task!!)
        vm.void("l1", "")
        vm.task!!.draft.reason = "سُجّل للتلميذ الخطأ"
        vm.save(vm.task!!)
        assertEquals(
            listOf("correct l1 18 خطأ في الكتابة", "correct l1 18 خطأ في الكتابة", "practise l1 -2 2026-12-29", "void l1 سُجّل للتلميذ الخطأ"),
            api.changes,
        )
    }

    /** A new lesson starts at the passage tapped on the map or the plan. */
    @Test fun aRecordSheetStartsAtTheChosenPassage(): Unit = runBlocking {
        val vm = StudentProgressViewModel(api, "p1")
        api.offline = true
        vm.record("9-9")
        assertTrue(vm.task!!.failure != null)
        api.offline = false
        vm.prepare(vm.task!!)
        assertEquals("9-9" to "2026-12-29", vm.task!!.draft.choice!!.passage to vm.task!!.draft.date)
        vm.save(vm.task!!)
        assertEquals("9-9", api.lessons.values.single().second.passage)
    }
}
