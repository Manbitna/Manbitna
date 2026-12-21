package com.manbitna.app.extrasessions

import com.manbitna.app.api.ExtraSessionAdded
import com.manbitna.app.api.ExtraSessionInput
import com.manbitna.app.api.extraSessionBody
import com.manbitna.app.api.extraSessionEditBody
import com.manbitna.app.api.parseCheckResult
import com.manbitna.app.api.parseExtraSessionAdded
import com.manbitna.app.api.parseExtraSessionDetail
import com.manbitna.app.api.parseExtraSessionList
import com.manbitna.app.api.parseProblem
import com.manbitna.app.api.parseSessionView
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 039's wire contract (contracts/openapi.yaml, research R13) as the app reads and writes it. Fictional data only. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class ExtraSessionApiParseTest {
    private val session = """
        {"session_id":"s1","group":{"id":"g1","label":"الأولى أ"},"date":"2026-12-16","start":"13:30","end":"14:30",
         "room":null,"teacher":{"id":"t1","name":"أمينة بوزيد"},
         "type":{"id":"ty1","label":"حصة تعويضية","default_key":"makeup","active":true},
         "note":null,"status":"scheduled","added_by_role":"teacher","added_by_name":"أمينة بوزيد",
         "seen":false,"needs_decision":null,"editable":true}
    """.trimIndent()

    private fun view(extra: String) = JSONObject(
        """{"id":"s1","group":{"id":"g1","label":"الأولى أ"},"session_date":"2026-12-16","start_time":"13:30","end_time":"14:30",
            "status":"cancelled","cancel_reason":"teacher","extra":true,$extra}""",
    )

    @Test fun aSessionViewReadsTheExtraTypeAndNote() {
        val s = parseSessionView(view(""""extra_session":{"type":"حصة تعويضية","note":"أحضروا كرّاسة الإملاء."}"""))
        assertTrue(s.extra)
        assertEquals("حصة تعويضية", s.extraSession?.type)
        assertEquals("أحضروا كرّاسة الإملاء.", s.extraSession?.note)
        assertEquals("teacher", s.cancelReason)
    }

    @Test fun aSessionViewWithoutAnExtraRowHasNone() {
        assertNull(parseSessionView(view(""""extra_session":null""")).extraSession)
        assertNull(parseSessionView(view(""""x":1""")).extraSession)
        assertNull(parseSessionView(view(""""extra_session":{"type":"مراجعة","note":null}""")).extraSession?.note)
    }

    @Test fun theCheckKeepsTheServersLinesAndFreeRoomsAndTeachers() {
        val check = parseCheckResult(
            JSONObject(
                """{"findings":[{"kind":"room_taken","severity":"block","text":"غرفة 5 محجوزة","field":"room"},
                    {"kind":"pupil_overlap","severity":"warn","text":"طالبان","pupils":["ياسين"]}],
                    "free_rooms":[{"id":"r3","name":"غرفة 3"}],
                    "free_teachers":[{"id":"t2","name":"نادية حمدي","free":true,"why_not":null},{"id":"t3","name":"هند راشدي","free":false,"why_not":"تعمل حتى 13:00"}]}""",
            ),
        )
        assertTrue(check.blocked)
        assertEquals(listOf("room", null), check.findings.map { it.field })
        assertEquals(listOf("ياسين"), check.findings[1].pupils)
        assertEquals("r3", check.freeRooms.single().id)
        assertEquals(listOf(true, false), check.freeTeachers.map { it.free })
        assertEquals("تعمل حتى 13:00", check.freeTeachers[1].whyNot)
        assertFalse(parseCheckResult(JSONObject("""{"findings":[],"free_rooms":[]}""")).blocked)
    }

    @Test fun addIsLiveOn201AndADraftOn202() {
        val live = parseExtraSessionAdded(JSONObject(session))
        assertEquals("s1", (live as ExtraSessionAdded.Live).session.sessionId)
        assertEquals(ExtraSessionAdded.Draft("c1"), parseExtraSessionAdded(JSONObject("""{"change_id":"c1"}""")))
    }

    @Test fun aSessionWithoutRoomOrDirectionFieldsReadsAsNull() {
        val s = parseExtraSessionAdded(JSONObject(session)).let { (it as ExtraSessionAdded.Live).session }
        assertNull(s.room)
        assertEquals(false, s.seen)
        assertNull(s.needsDecision)
        assertEquals("makeup", s.type.defaultKey)
    }

    @Test fun theDetailCarriesReasonCheckAndHistory() {
        val d = parseExtraSessionDetail(
            JSONObject(
                session.dropLast(1) + ""","reason":null,"check":{"findings":[],"free_rooms":[]},
                "history":[{"kind":"added","actor":"أمينة بوزيد","channel":"android","at":"2026-12-15T09:42:00Z","reason":null}]}""",
            ),
        )
        assertNull(d.reason)
        assertEquals("android", d.history.single().channel)
        assertTrue(d.check!!.findings.isEmpty())
    }

    @Test fun theListReadsItsSummary() {
        val list = parseExtraSessionList(JSONObject("""{"items":[$session],"summary":{"count":1,"by_teachers":1,"minutes":60}}"""))
        assertEquals(1, list.items.size)
        assertEquals(60, list.summary.minutes)
    }

    @Test fun aRefusalKeepsItsFindings() {
        val p = parseProblem(409, """{"code":"extra_room_taken","title":"تعذّر الحفظ","check":{"findings":[{"kind":"room_taken","severity":"block","text":"x","field":"room"}],"free_rooms":[]}}""")
        assertEquals("extra_room_taken", p.code)
        assertTrue(p.check!!.blocked)
        assertNull(parseProblem(409, """{"code":"extra_types_limit","title":"x"}""").check)
    }

    @Test fun theBodySendsNullForNoRoomNoNoteAndNoReason() {
        val input = ExtraSessionInput("g1", "2026-12-16", "13:30", "14:30", "ty1", note = "  ", reason = "")
        val body = extraSessionBody(input)
        assertEquals("g1", body.getString("group_id"))
        assertTrue(body.isNull("room_id"))
        assertTrue(body.isNull("note"))
        assertTrue(body.isNull("reason"))
        assertFalse(body.has("teacher_id"))
        assertFalse(body.has("draft"))
        assertFalse(body.has("session_id"))
        assertEquals("s1", extraSessionBody(input.copy(sessionId = "s1")).getString("session_id"))
        val office = extraSessionBody(input.copy(teacherId = "t2", roomId = "r3", draft = true))
        assertEquals("t2", office.getString("teacher_id"))
        assertEquals("r3", office.getString("room_id"))
        assertTrue(office.getBoolean("draft"))
    }

    @Test fun anEditNeverSendsTheGroupOrDraft() {
        val body = extraSessionEditBody(ExtraSessionInput("g1", "2026-12-17", "10:00", "11:00", "ty1", draft = true))
        assertFalse(body.has("group_id"))
        assertFalse(body.has("draft"))
        assertTrue(body.has("room_id"))
    }
}
