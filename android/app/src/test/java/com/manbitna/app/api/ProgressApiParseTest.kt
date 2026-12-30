package com.manbitna.app.api

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The 029 progress payloads, read as the screen shows them: every string as the server worded it (FR-031). */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class ProgressApiParseTest {
    @Test fun aReportKeepsTheServersWordsAndTheOptionalParts() {
        val report = parseProgressReport(
            JSONObject(
                """
                {"student":{"id":"s1","name":"بلال"},"attendance":false,"unit":"وحدة التعلّم: صفحة",
                 "period":{"kind":"month","on":"2026-12-01","label":"ديسمبر ٢٠٢٦","earlierOn":"2026-11-01"},
                 "previousLabel":"نوفمبر","results":[{"key":"memorization","label":"الحفظ","value":"٣ صفحات","previous":"٢ صفحتان"},
                   {"key":"absence","label":"الغياب","value":"١"}],
                 "goals":[{"label":"الحفظ","done":3,"target":5}],"awards":["نجمة"],"subjects":[],"outstanding":["واجب"],
                 "lessons":[{"passage":"الفاتحة","corrected":true,"date":"١٢ ديسمبر","kind":"جديد","mark":"٩/١٠","slips":"٠","repetition":"٣"}]}
                """.trimIndent(),
            ),
        )
        assertEquals("بلال", report.studentName)
        assertFalse(report.attendance)
        assertEquals("ديسمبر ٢٠٢٦", report.period.label)
        assertEquals("2026-11-01", report.period.earlierOn)
        assertNull(report.period.laterOn)
        assertEquals(listOf("٢ صفحتان", null), report.results.map { it.previous })
        assertEquals(3, report.goals.single().done)
        assertNull(report.note)
        assertTrue(report.lessons.single().corrected)
    }

    @Test fun aPeriodWithoutALabelIsOneTheSchoolHasNot() {
        val absences = parseProgressAbsences(
            JSONObject(
                """{"student":{"id":"s1","name":"بلال"},"period":{"kind":"term","on":"2026-12-01"},
                   "counts":[{"label":"أيام","value":"٢"}],"days":[{"date":"٣ ديسمبر","label":"بعذر","excused":true}]}""",
            ),
        )
        assertNull(absences.period.label)
        assertEquals("٢", absences.counts.single().value)
        assertTrue(absences.days.single().excused)
    }

    @Test fun aMapReadsTheRingTheUnitsAndTheMeter() {
        val map = parseProgressMap(
            JSONObject(
                """
                {"student":{"id":"s1","name":"بلال"},"attendance":true,"map":"repetition","period":{"kind":"month","on":"2026-12-01"},
                 "unit":"وحدة التعلّم: صفحة","hizb":3,"ring":42,
                 "juz":[{"number":2,"label":"٢","name":"الجزء ٢","selected":true,"active":true,"ticks":["learning","untouched"]}],
                 "center":{"title":"الحزب ٣","value":"٤٢٪","detail":"مكرّر"},"legend":[{"state":"pending","glyph":"○","label":"قيد التكرار"}],
                 "hizbTitle":"الحزب ٣","strip":[],"halves":[{"hizb":3,"label":"الحزب ٣","selected":true}],"subtotal":"٤ من ١٠","due":"",
                 "units":[{"at":1,"badge":"١","division":"","title":"ص ١","range":"١ – ٢","detail":"٣ من ٥",
                   "mark":{"state":"partial","glyph":"◐","label":"جزئي"},"meter":{"done":3,"target":5}},
                   {"at":2,"badge":"٢","division":"ربع","title":"ص ٢","range":"٣ – ٤","detail":"",
                   "mark":{"state":"complete","glyph":"●","label":"تام"}}],
                 "next":{"title":"ص ٣","label":"٣","hizb":4,"at":3},"revise":[],"plan":[],
                 "log":[{"title":"ص ١","line":"١٢ ديسمبر","facts":["٣"]}],"licence":"رخصة"}
                """.trimIndent(),
            ),
        )
        assertFalse(map.memorization)
        assertEquals(42, map.ring)
        assertEquals(listOf("learning", "untouched"), map.juz.single().ticks)
        assertEquals(3, map.units[0].meter!!.done)
        assertNull(map.units[1].meter)
        assertEquals(4, map.next!!.hizb)
        assertNull(map.total)
        assertEquals("٤٢٪", map.center.value)
    }

    /** FR-010, FR-031, FR-032: the tile's short figure, what a recording teacher gets, and older answers without them. */
    @Test fun aRecordingTeacherGetsIdsValuesAndPassages() {
        val report = parseProgressReport(
            JSONObject(
                """{"canRecord":true,"results":[{"key":"absence","label":"الغياب","value":"1 دون عذر · 1 بعذر","short":"يومان","detail":"الخصم: 2"},
                     {"key":"memorization","label":"الحفظ","value":"15 من 20"}],
                   "lessons":[{"passage":"صفحة 5","lessonId":"l1","values":{"date":"2026-12-29","kind":"new","passage":"5-9","mark":null,"errors":1,"prompts":0,"target":10,"done":4}},
                     {"passage":"صفحة 4"}]}""",
            ),
        )
        assertTrue(report.canRecord)
        assertEquals(listOf("يومان" to "الخصم: 2", "15 من 20" to null), report.results.map { it.short to it.detail })
        assertEquals(LessonValues("2026-12-29", "new", "5-9", null, 1, 0, 10, 4), report.lessons.first().values)
        assertNull(report.lessons.last().lessonId)
        assertFalse(parseProgressReport(JSONObject("{}")).canRecord)

        val map = parseProgressMap(
            JSONObject(
                """{"canRecord":true,"map":"repetition","units":[{"at":1,"title":"صفحة 1","passage":"1-7","mark":{},
                     "assignments":[{"lessonId":"l1","line":"29 ديسمبر · صفحة 1","label":"4 من 10","done":4,"target":10}]}],
                   "plan":[{"title":"صفحة 2","label":"البقرة 1 – 5","hizb":1,"at":2,"passage":"8-12"}]}""",
            ),
        )
        assertTrue(map.canRecord)
        assertEquals("1-7" to "l1", map.units.single().let { it.passage to it.assignments.single().lessonId })
        assertEquals("8-12", map.plan.single().passage)
    }

    @Test fun theClassSheetReadsEachPupil() {
        val sheet = parseRecitationSheet(
            JSONObject(
                """{"date":"2026-12-28","today":"2026-12-29","groupLabel":"الأولى أ","absentLabel":"غائب","kinds":[{"key":"new","label":"الحفظ الجديد"}],
                   "surahs":[{"number":1,"name":"الفاتحة","verses":7}],"pupils":[
                   {"studentId":"p1","name":"إلياس","unitLabel":"صفحة","absent":false,"suggested":{"passage":"8-12","label":"صفحة 2","previous":{"passage":"1-7","label":"صفحة 1"},"next":null},
                    "recorded":[{"lessonId":"l1","label":"صفحة 1","mark":null}]},
                   {"studentId":"p2","name":"ريم","unitLabel":"صفحة","absent":true,"suggested":null,"recorded":[]}]}""",
            ),
        )
        val (first, second) = sheet.pupils
        assertEquals("1-7", first.suggested!!.previous!!.passage)
        assertNull(first.suggested!!.next)
        assertNull(first.recorded.single().mark)
        assertTrue(second.absent && second.suggested == null)
    }

    /** FR-012, FR-035: a missing mark is unassessed, so it is left out and never sent as 0. */
    @Test fun aLessonSendsOnlyWhatWasTyped() {
        val body = LessonInput("2026-12-29", "new", passage = "8-12", errors = 2).json()
        assertEquals(setOf("date", "kind", "passage", "errors"), body.keys().asSequence().toSet())
    }
}
