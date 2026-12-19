package com.manbitna.app.students.progress

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import com.manbitna.app.api.parseProgressMap
import org.json.JSONObject
import org.junit.Test

/** A tap on a juz of the web artwork opens the juz's first half (029 FR-014); any other link opens nothing. */
class ProgressArtTest {
    @Test fun aJuzLinkOpensItsHizb() {
        assertEquals(5, hizbOfLink("/s/demo/students/1/progress/memorization?hizb=5&period=month"))
        assertEquals(59, hizbOfLink("\"/x?period=year&hizb=59\""))
    }

    @Test fun otherLinksOpenNothing() {
        assertNull(hizbOfLink(null))
        assertNull(hizbOfLink(""))
        assertNull(hizbOfLink("/x?subhizb=3"))
        assertNull(hizbOfLink("/x?hizb=61"))
    }

    @Test fun theInPlaceUpdateCarriesWhatTheArtworkDraws() {
        val map = parseProgressMap(
            JSONObject(
                """{"map":"memorization","ring":42,"center":{"title":"t","value":"34","detail":"d"},
                "legend":[{"state":"untouched","glyph":"","label":"l"}],
                "juz":[{"number":1,"label":"1","name":"n","selected":true,"active":false,"ticks":["memorized"]}]}""",
            ),
        )
        val sent = JSONObject(artUpdateJson(map))
        assertEquals(42, sent.getInt("ring"))
        assertEquals("34", sent.getJSONObject("center").getString("value"))
        assertEquals("untouched", sent.getJSONArray("legend").getJSONObject(0).getString("state"))
        val juz = sent.getJSONArray("juz").getJSONObject(0)
        assertEquals(true, juz.getBoolean("selected"))
        assertEquals("memorized", juz.getJSONArray("ticks").getString(0))
    }

    @Test fun aJuzOpensItsFirstHizb() {
        assertEquals(1, firstHizbOf(1))
        assertEquals(59, firstHizbOf(30))
    }
}
