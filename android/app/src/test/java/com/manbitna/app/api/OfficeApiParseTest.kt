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

/** The home summary and search payloads of the 012 contract, read as the app draws them (022 FR-006). */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class OfficeApiParseTest {
    private val target = """{"screen":"cover_desk","webPath":"/s/x/director/cover"}"""

    @Test fun aDirectorSummaryKeepsTheServersOrderAndPrimary() {
        val json = JSONObject(
            """
            {"role":"director","date":"2026-12-12","weekday":6,"now":"13:01","refreshSeconds":300,
             "quickActions":[{"id":"new_notice","variant":"primary","target":$target}],
             "decisions":{"calm":false,"items":[
               {"id":"registers","count":2,"tone":"overdue","primary":true,"action":$target,
                "oldest":{"groupName":"أ","start":"08:00","end":"09:00","sessionId":"s1","date":"2026-12-09"},"remindSessionId":"s1"},
               {"id":"enrolment","count":3,"tone":"waiting","primary":false,"action":$target,"names":["بلال"],"unverifiedGuardians":1}]},
             "info":[{"id":"notice","action":$target,"families":76,"opened":61,"unread":15}],
             "fees":{"outstanding":88850000,"overdue":15600000,"collectedThisMonth":0,"overdueCharges":4,"overduePayers":2,
               "recentPayments":[],"target":$target,"overdueTarget":$target}}
            """.trimIndent(),
        )
        val home = parseHomeSummary(json)
        assertEquals(listOf("registers", "enrolment"), home.decisions!!.map { it.id })
        assertEquals(listOf(true, false), home.decisions!!.map { it.primary })
        assertEquals("s1", home.decisions!![0].remindSessionId)
        assertEquals(listOf("بلال"), home.decisions!![1].names)
        assertEquals(15, home.info.single().unread)
        assertEquals(88_850_000L, home.fees!!.outstanding)
        assertTrue(home.quickActions.single().primary)
        assertEquals(300, home.refreshSeconds)
    }

    @Test fun aFinanceOfficerSummaryHasOnlyFees() {
        val home = parseHomeSummary(
            JSONObject(
                """{"role":"finance_officer","date":"2026-12-12","weekday":6,"now":"09:00","refreshSeconds":300,"quickActions":[],
                   "fees":{"outstanding":1,"overdue":0,"collectedThisMonth":0,"overdueCharges":0,"overduePayers":0,"recentPayments":[],
                   "target":$target,"overdueTarget":$target}}""",
            ),
        )
        assertNull(home.decisions)
        assertNull(home.attendance)
        assertNull(home.timeline)
        assertNull(home.groups)
        assertNull(home.lastNotice)
        assertTrue(home.info.isEmpty())
        assertFalse(home.fees == null)
    }

    @Test fun spotlightRowsKeepTheServersOrderAndWhatEachStillNeeds() {
        val answer = parseSpotlight(
            JSONObject(
                """{"total":5,"minChars":2,"suggestion":null,"rows":[
                  {"id":"student:a","type":"record","title":"رياض","subtitle":"تلميذ","icon":"user","best":true,"record":"student:a",
                   "needs":null,"task":null,"target":{"screen":"student","id":"a","webPath":"/x"}},
                  {"id":"task:note","type":"task","title":"إضافة ملاحظة","subtitle":null,"icon":"pencil","best":false,"record":null,
                   "needs":"student","task":"note","target":null}]}""",
            ),
        )
        assertEquals(listOf("student:a", "task:note"), answer.rows.map { it.id })
        assertEquals(5, answer.total)
        assertEquals("a", answer.rows[0].target?.id)
        assertEquals("student", answer.rows[1].needs)
        assertNull(answer.rows[1].target)
        assertNull(answer.suggestion)
    }

    @Test fun theAttentionBlockKeepsTheServersOrderAndReadsEveryField() {
        val card = { id: String, urgent: Boolean, action: String ->
            """{"id":"$id","kind":"presence_request","word":"حضور","title":"t-$id","status":"s","urgent":$urgent,"escalated":false,
               "since":"2026-12-15T10:00:00Z","action":$action}"""
        }
        val home = parseHomeSummary(
            JSONObject(
                """{"role":"director","date":"2026-12-15","weekday":2,"now":"09:00","refreshSeconds":300,"quickActions":[],
                   "attention":{"cards":[
                     ${card("a", true, """{"label":"افتح","route":"presence","id":null,"presentation":"sheet"}""")},
                     ${card("b", false, """{"label":"راجع","route":"note","id":"n1","presentation":"page"}""")}]}}""",
            ),
        )
        assertEquals(listOf("a", "b"), home.attention.map { it.id })
        assertTrue(home.attention[0].urgent)
        assertNull(home.attention[0].action.id)
        assertTrue(home.attention[0].action.sheet)
        assertEquals("n1", home.attention[1].action.id)
        assertEquals("راجع", home.attention[1].action.label)
    }

    @Test fun anAttentionBlockThatIsNullOrAbsentIsNoCards() {
        assertTrue(parseHomeSummary(JSONObject("""{"role":"teacher","date":"2026-12-15","quickActions":[],"attention":null}""")).attention.isEmpty())
        assertTrue(parseHomeSummary(JSONObject("""{"role":"teacher","date":"2026-12-15","quickActions":[]}""")).attention.isEmpty())
    }
}
