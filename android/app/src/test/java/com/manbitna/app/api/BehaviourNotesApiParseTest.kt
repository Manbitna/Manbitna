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

/** The 040 payloads, read as the screens show them: every label as the school worded it. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class BehaviourNotesApiParseTest {
    @Test fun composeKeepsTheWordedMotivesAndTheOtherFlag() {
        val compose = parseBehaviourCompose(
            JSONObject(
                """
                {"studentName":"سلمى ناصر","guardianRecipients":2,"kinds":[
                  {"kind":"praise","label":"إشادة","motives":[{"key":"praise.helped_classmate","label":"ساعدت زميلتها","other":false},
                    {"key":"praise.other","label":"أخرى","other":true}]}]}
                """.trimIndent(),
            ),
        )
        assertEquals(2, compose.guardianRecipients)
        assertEquals("ساعدت زميلتها", compose.kinds.single().motives.first().label)
        assertTrue(compose.kinds.single().motives.last().other)
    }

    @Test fun newNotesRoundTripAsTheSealedOutboxBody() {
        val notes = BehaviourNewNotes(
            listOf(BehaviourNoteTarget("n1", "s1")), "concern", listOf("concern.talking"), "  نص  ", "both", sessionRef = "lesson-1",
        )
        val back = parseNewNotes(JSONObject(notes.toJson().toString()))
        assertEquals(notes.copy(text = "نص"), back)
        assertNull(back.groupId)
    }

    @Test fun detailReadsVersionsEventsAndTheCurrentVersion() {
        val detail = parseNoteDetail(
            JSONObject(
                """
                {"id":"b1","studentId":"s1","studentName":"آدم منصور","authorName":"أمينة بوزيد","kind":"praise",
                 "motiveLabels":["شارك بفاعلية"],"audience":"both","sentAt":"2026-12-15T10:00:00Z","status":"corrected",
                 "followUpOn":null,"canCorrect":true,"canWithdraw":false,
                 "versions":[{"version":1,"kind":"concern","motiveLabels":["الكلام أثناء الدرس"],"at":"2026-12-15T10:00:00Z"},
                   {"version":2,"kind":"praise","motiveLabels":["شارك بفاعلية"],"reason":"خطأ في النوع","at":"2026-12-15T11:00:00Z"}],
                 "authorGender":"female",
                 "events":[{"kind":"sent","actorName":"أمينة بوزيد","at":"2026-12-15T10:00:00Z"},
                   {"kind":"direction_acknowledged","actorName":"نبيلة حداد","actorGender":"female","at":"2026-12-15T12:00:00Z"}]}
                """.trimIndent(),
            ),
        )
        assertEquals(2, detail.currentVersion)
        assertEquals("خطأ في النوع", detail.current?.reason)
        assertNull(detail.note.followUpOn)
        assertFalse(detail.note.unread)
        assertEquals("sent", detail.events.first().kind)
        assertEquals("female", detail.note.authorGender)
        assertEquals(listOf(null, "female"), detail.events.map { it.actorGender })
    }

    @Test fun familyCopyKeepsTheWithdrawnReason() {
        val copy = parseFamilyCopy(
            JSONObject(
                """{"studentName":"سلمى","kind":"praise","kindLabel":"إشادة","motiveLabels":[],"authorName":"أمينة","sentAt":"2026-12-15T10:00:00Z","withdrawnReason":"أُرسلت خطأً"}""",
            ),
        )
        assertEquals("أُرسلت خطأً", copy.withdrawnReason)
        assertFalse(copy.corrected)
        assertNull("no gender: the masculine wording", copy.authorGender)
    }
}
