package com.manbitna.app.absencenotices

import com.manbitna.app.R
import com.manbitna.app.api.parseAbsenceNotices
import com.manbitna.app.api.parseProblem
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 059: reporting, changing and cancelling a child's absence from the phone. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class AbsenceNoticesModelTest {
    private val api = FakeAbsenceNoticesApi()
    private var ids = 0

    private fun model(office: Boolean = false) = AbsenceNoticesModel(api, "p-1", office) { "c-${++ids}" }.also { runBlocking { it.load() } }

    @Test
    fun todayIsChosenAndOnlyTheReasonIsMissing() = runBlocking { // FR-001, SC-001
        val m = model()
        m.report()
        assertNull(m.send())
        assertEquals(mapOf("category" to R.string.absence_notice_problem_category), m.draft!!.refused)
        assertTrue("nothing left the phone", api.clientIds.isEmpty())
        m.draft!!.category = "illness"
        assertEquals(R.string.absence_notice_sent, m.send())
        assertNull(m.draft)
        assertEquals(TODAY to TODAY, m.list!!.items.single().let { it.firstDay to it.lastDay })
        assertEquals(listOf<String?>(null), api.channels)
    }

    @Test
    fun aRetryNeverMakesASecondReport() = runBlocking { // Edge case: a double tap or a retry makes one report
        val m = model()
        m.report()
        m.draft!!.category = "travel"
        api.loseNextAnswer = true
        assertNull(m.send())
        assertEquals(R.string.absence_notice_not_sent, m.draft!!.problem!!.text)
        // Closed and opened again: the same form, under the same id.
        m.dismiss()
        m.report()
        assertEquals("travel", m.draft!!.category)
        assertEquals(R.string.absence_notice_sent, m.send())
        assertEquals(listOf("c-1", "c-1"), api.clientIds)
        assertEquals(1, api.items.size)
        assertEquals(1, m.list!!.items.size)
        // The next report is a new one.
        m.report()
        assertEquals("c-2", m.draft!!.clientId)
    }

    @Test
    fun anEditAfterALostAnswerIsNotSaidToBeSent() = runBlocking {
        val m = model()
        m.report()
        m.draft!!.category = "travel"
        api.loseNextAnswer = true
        m.send()
        m.draft!!.day = "tomorrow"
        assertNull(m.send())
        val problem = m.draft!!.problem!!
        assertEquals(R.string.absence_notice_problem_overlap, problem.text)
        assertEquals("the report the school holds is offered to change", TODAY, problem.notice!!.firstDay)
        assertEquals(1, api.items.size)
    }

    @Test
    fun withoutAConnectionNothingIsQueuedAndTheFormStays() = runBlocking { // US1 AC4
        val m = model()
        api.offline = true
        m.report()
        m.draft!!.category = "family"
        assertNull(m.send())
        assertEquals(R.string.absence_notice_not_sent, m.draft!!.problem!!.text)
        assertEquals("family", m.draft!!.category)
        assertFalse(m.draft!!.saving)
        assertTrue(api.items.isEmpty() && m.list!!.items.isEmpty())
    }

    @Test
    fun anOverlapOffersTheOtherReport() = runBlocking { // FR-003
        val m = model()
        api.items = listOf(absence("theirs", TODAY, "2026-12-30")) // the other guardian, meanwhile
        m.report()
        m.draft!!.category = "illness"
        assertNull(m.send())
        val offered = m.draft!!.problem!!.notice!!
        assertEquals("theirs", offered.id)
        m.change(offered)
        m.draft!!.last = "2026-12-31"
        assertEquals(R.string.absence_notice_changed, m.send())
        assertEquals("2026-12-31", api.items.single().lastDay)
    }

    @Test
    fun aStaleChangeOverwritesNothingAndShowsTheNewerState() = runBlocking { // US4 AC2
        api.items = listOf(absence("n", "2027-01-04", "2027-01-05"))
        val m = model()
        val read = m.list!!.items.single()
        api.items = listOf(read.copy(version = 2, lastDay = "2027-01-08"))
        m.change(read)
        m.draft!!.last = "2027-01-04"
        assertNull(m.send())
        assertEquals("2027-01-08", m.draft!!.problem!!.notice!!.lastDay)
        assertEquals("2027-01-08", m.list!!.items.single().lastDay)
        assertEquals("2027-01-08", api.items.single().lastDay)
    }

    @Test
    fun theDaysAreCheckedBeforeSending() = runBlocking { // FR-001, FR-004, FR-005
        fun refusal(m: AbsenceNoticesModel, first: String, last: String): Int? {
            m.draft!!.first = first
            m.draft!!.last = last
            val before = api.clientIds.size + api.reasons.size
            runBlocking { m.send() }
            return m.draft?.refused?.get("days").also { if (it != null) assertEquals(before, api.clientIds.size + api.reasons.size) }
        }
        val m = model()
        m.report()
        m.draft!!.apply { day = "other"; category = "travel" }
        assertEquals(R.string.absence_notice_problem_order, refusal(m, "2027-01-05", "2027-01-04"))
        assertEquals(R.string.absence_notice_problem_past, refusal(m, "2026-12-28", TODAY))
        assertEquals(R.string.absence_notice_problem_too_long, refusal(m, TODAY, "2027-01-12"))
        assertEquals(R.string.absence_notice_problem_too_far, refusal(m, "2027-02-28", "2027-02-28"))
        assertNull(refusal(m, TODAY, "2027-01-11"))
        // A guardian's started report keeps its first day; its last day is not put in the past.
        m.change(absence("s", "2026-12-27", "2026-12-31"))
        assertEquals(R.string.absence_notice_problem_past, refusal(m, "2026-12-27", "2026-12-28"))
        // The office also records past days.
        val office = model(office = true)
        office.report()
        office.draft!!.apply { day = "other"; category = "illness" }
        assertNull(refusal(office, "2026-12-20", "2026-12-21"))
    }

    @Test
    fun theOfficeSaysHowItWasToldAndWhyItChanges() = runBlocking { // FR-005
        val m = model(office = true)
        m.report()
        m.draft!!.category = "appointment"
        m.draft!!.channel = "desk"
        assertEquals(R.string.absence_notice_recorded, m.send())
        assertEquals(listOf<String?>("desk"), api.channels)
        m.cancel(m.list!!.items.single())
        assertNull(m.send())
        assertEquals(mapOf("reason" to R.string.absence_notice_problem_reason), m.draft!!.refused)
        m.draft!!.reason = " سُجّل لتلميذ آخر "
        assertEquals(R.string.absence_notice_cancelled, m.send())
        assertEquals(listOf<String?>("سُجّل لتلميذ آخر"), api.reasons)
        assertEquals("cancelled", m.list!!.items.single().state)
    }

    @Test
    fun aLinkThatEndedTakesTheReportsAway() = runBlocking { // FR-012
        api.items = listOf(absence("n"))
        val m = model()
        assertEquals(1, m.list!!.items.size)
        api.refused = true
        m.load()
        assertNull(m.list)
        m.report()
        assertNull(m.draft)
    }

    @Test
    fun thePageOpensWhatWasAskedOnce() = runBlocking {
        api.items = listOf(absence("n"))
        val m = model(office = true)
        m.begin("n")
        assertEquals(AbsenceDraft.Kind.Cancel, m.draft!!.kind)
        m.dismiss()
        m.begin("n")
        assertNull(m.draft)
        model(office = true).run { begin(AbsenceNoticesModel.START_NEW); assertEquals(AbsenceDraft.Kind.Report, draft!!.kind) }
    }

    /** FR-013: whatever prints these values for a log or a crash report, the reason is not in it. */
    @Test
    fun theReasonIsReadButNeverPrinted() {
        val notice = """{"id":"n","studentId":"p","version":2,"firstDay":"2026-12-28","lastDay":"2026-12-30","category":"illness","state":"active","started":true,
            "canChange":true,"canCancel":true,"history":[{"version":2,"event":"changed","firstDay":"2026-12-28","lastDay":"2026-12-30","category":"illness","at":"2026-12-29T07:10:00Z","by":"guardian"}]}"""
        val list = parseAbsenceNotices(JSONObject("""{"today":"2026-12-29","maxDays":14,"maxDaysAhead":60,"canReport":true,"items":[$notice]}"""))
        assertEquals("illness", list.items.single().category)
        assertTrue(list.items.single().started)
        assertFalse("illness" in list.toString())
        val problem = parseProblem(409, """{"status":409,"code":"absence_overlap","title":"يوجد إبلاغ","notice":$notice}""")
        assertNotNull(problem.absence)
        assertFalse("illness" in problem.toString())
        // Erased after 90 days (FR-017): the property is simply not there.
        assertNull(parseAbsenceNotices(JSONObject("""{"today":"2026-12-29","maxDays":14,"maxDaysAhead":60,"canReport":false,"items":[${notice.replace("\"category\":\"illness\",", "")}]}""")).items.single().category)
    }
}
