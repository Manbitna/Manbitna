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
}
