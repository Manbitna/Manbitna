package com.manbitna.app.api

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 054 FR-017, FR-022: what a private thread's row and a guardian's row say. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class, sdk = [34])
class ConversationsApiParseTest {
    @Test fun aPrivateThreadNamesTheOtherPartyItsSubjectAndItsLastMessage() {
        val row = parseMessageRow(
            JSONObject(
                """{"type":"thread","thread":{"id":"t","label":"وليّ ياسين · نادية","detail":"ردّ خاص · الاجتماع","lastMessage":"سنحضر",
                   "unreadCount":2,"updatedAt":"2026-12-01T10:00:00Z","state":"open","canReply":true}}""",
            ),
        )
        assertEquals(listOf("وليّ ياسين · نادية", "ردّ خاص · الاجتماع", "سنحضر"), listOf(row.title, row.detail, row.latestExcerpt))
        assertEquals(2, row.unreadCount)
    }

    @Test fun aGuardianIsListedWithThePupilsTheViewerKnows() {
        val person = parseRecipient(
            JSONObject("""{"personId":"p","name":"نادية","as":"guardian","joined":true,"formOfAddress":"f","pupils":[{"name":"ياسين","className":"الفوج أ"},{"name":"مريم"}]}"""),
        )
        assertEquals(listOf("ياسين" to "الفوج أ", "مريم" to null), person.pupils)
        assertEquals("f", person.form)
    }
}
