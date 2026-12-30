package com.manbitna.app.presence

import com.manbitna.app.home.SchoolPage
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The 038 contract payloads (openapi 0.2.0), read as the screens show them; fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class PresenceApiParseTest {
    @Test fun theGuardianProjectionKeepsTheServersWords() {
        val d = parseDetail(
            JSONObject(
                """
                {"id":"r1","viewer":"guardian","studentId":"s1","studentName":"إلياس","title":"طلب حضور عاجل","urgency":"urgent",
                 "reason":"teacherAbsent","reasonLabel":"غياب الأستاذ وإلغاء الحصة","note":null,"waitingPlace":"مكتب الإدارة",
                 "slots":[],"state":"open","stateLabel":"مفتوح","sentAt":"2026-12-20T09:05:00Z","sentBy":"نبيلة حداد",
                 "myAnswer":{"kind":"coming","label":"قادمة · خلال 30 د","etaMin":30,"at":"2026-12-20T09:07:00Z"},
                 "labels":{"coming":"أنا قادمة","someoneElse":"سيأتي شخص آخر","callMe":"اتصلوا بي","waiting":"ينتظر ردّكِ"},
                 "coGuardians":[{"name":"زكرياء","relationship":"الأب","answer":null}],"schoolPhone":"+213555000111","canAnswer":true}
                """.trimIndent(),
            ),
        )
        assertTrue(d.urgent && d.open && !d.office)
        assertEquals(30, d.myAnswer?.etaMin)
        assertEquals("أنا قادمة", d.labels?.coming)
        assertNull(d.coGuardians.single().answer)
        assertNull(d.note)
        assertTrue(d.recipients.isEmpty())
    }

    @Test fun theOfficeProjectionHasRowsCountsAndHistory() {
        val d = parseDetail(
            JSONObject(
                """
                {"id":"r1","viewer":"office","studentId":"s1","studentName":"آدم خليفي","title":"طلب حضور عاجل","urgency":"urgent",
                 "slots":[],"state":"handedOver","stateLabel":"سُلِّم","sentAt":"x","sentBy":"y","escalated":true,"canCall":true,
                 "recipients":[{"guardianId":"g1","name":"زينب","relationship":"الأم","state":"noAnswer","stateLabel":"لم تردّ","appActive":true,"answer":null}],
                 "noGuardian":true,"counts":{"coming":0,"someoneElse":0,"callMe":0,"noAnswer":1,"noGuardian":1,"notReached":0,"handedOver":1,"answered":0,"total":1},
                 "handover":{"collector":"زينب خليفي","at":"2026-12-20T10:30:00Z","recordedBy":"سمير بوشامة"},
                 "history":[{"kind":"escalated","at":"z","actor":"النظام","label":"نُبِّه سمير بوشامة"}]}
                """.trimIndent(),
            ),
        )
        assertTrue(d.office && d.escalated && d.canCall && !d.open)
        assertEquals("noAnswer", d.recipients.single().state)
        assertEquals(1, d.counts?.handedOver)
        assertTrue(d.noGuardian)
        assertEquals(1, d.counts?.noGuardian)
        assertEquals("زينب خليفي", d.handover?.collector)
        assertEquals("escalated", d.history.single().kind)
    }

    @Test fun inputsAreCamelCaseAndLeaveOutWhatIsNotSet() {
        val urgent = inputJson(PresenceInput(URGENT, listOf("g1"), reason = "medicalEmergency"))
        assertEquals("medicalEmergency", urgent.getString("reason"))
        assertFalse(urgent.has("note"))
        assertEquals("g1", urgent.getJSONArray("recipientGuardianIds").getString(0))
        assertEquals(0, urgent.getJSONArray("slots").length())
        val lockScreen = answerJson(PresenceAnswerInput("coming", source = "lockScreen"))
        assertFalse(lockScreen.has("etaMin"))
        assertEquals("lockScreen", lockScreen.getString("source"))
        assertEquals("namedPerson", handoverJson(PresenceHandoverInput("namedPerson", collectorName = "يوسف")).getString("collectorKind"))
    }

    @Test fun theRecipientPreviewAndTheGroupPreview() {
        val page = parseRecipients(
            JSONObject("""{"studentName":"آدم","guardians":[{"guardianId":"g1","name":"زينب","relationship":"الأم","selected":true,"receivesAttendance":true,"numberVerified":false,"appActive":false}],"escalationMinutes":5,"openUrgentRequestId":null,"pushPreview":"طلب عاجل"}"""),
        )
        assertEquals(5, page.escalationMinutes)
        assertNull(page.openUrgentRequestId)
        assertFalse(page.guardians.single().appActive)
        val group = parseGroupPreview(
            JSONObject("""{"pupilCount":18,"recipientCount":30,"withoutAppCount":4,"withoutRecipient":2,"excluded":[{"studentId":"s9","name":"مريم","cause":"age18","causeLabel":"18 سنة أو أكثر"}],"messagePreview":"نرجو حضوركم"}"""),
        )
        assertEquals("age18", group.excluded.single().cause)
        assertEquals(2, group.withoutRecipient)
    }

    @Test fun linksOpenAPresenceRequestOnItsOwnPage() {
        assertEquals(SchoolPage.PresenceRequest, childItemRoute(PRESENCE_ITEM_TYPE, "n1").page)
        assertEquals(SchoolPage.ChildItem, childItemRoute("behaviour_note", "n1").page)
        assertEquals(SchoolPage.Inbox, childItemRoute(null, "n1").page)
        assertEquals("0b9e7f3c-1d2e-4f5a-8b6c-7d8e9f0a1b2c", presenceIdFromPath("/presence/0b9e7f3c-1d2e-4f5a-8b6c-7d8e9f0a1b2c"))
        assertNull(presenceIdFromPath("/presence/not-an-id"))
        assertNull(presenceIdFromPath("/inbox/open/0b9e7f3c-1d2e-4f5a-8b6c-7d8e9f0a1b2c"))
        assertEquals(setOf("presence_tracking", "presence_call", "presence_group", "presence_request", "session_cancellation", "session", "student"), presenceAttentionRoutes.keys)
        // An escalation push reaches the office's tracking page; a guardian could not open it as office tracking.
        val office = com.manbitna.app.home.SchoolAccess("director", emptySet())
        assertEquals(
            com.manbitna.app.home.SchoolRoute(SchoolPage.PresenceRequest, "r1"),
            com.manbitna.app.home.staffAlertRoute("presence_request", "r1", presenceAttentionRoutes, office::allows),
        )
        assertNull(com.manbitna.app.home.staffAlertRoute("presence_request", "r1", presenceAttentionRoutes, com.manbitna.app.home.SchoolAccess("teacher", emptySet())::allows))
    }
}
