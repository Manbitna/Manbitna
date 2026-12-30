package com.manbitna.app.ui

import com.manbitna.api.InviteMany
import com.manbitna.api.InviteManyResult
import com.manbitna.api.ManbitnaApi
import com.manbitna.app.auth.StubManbitnaApi
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** 057 FR-010 to FR-012: the summary first, then the whole choice in calls of the server's size, nobody twice. */
class BulkInviteTest {
    private val calls = mutableListOf<Pair<InviteMany, Boolean>>()
    private var failOn = -1

    private fun bulk(answers: List<InviteManyResult>) = BulkInvite(
        object : ManbitnaApi by StubManbitnaApi() {
            private var sent = 0
            override suspend fun inviteMany(membershipId: String, body: InviteMany, preview: Boolean): InviteManyResult {
                calls += body to preview
                if (preview) return InviteManyResult(invited = 70, queued = 5, noEmail = 2)
                if (calls.size == failOn) throw java.io.IOException("lost")
                return answers[sent++]
            }
        },
        "m",
    ) { InviteMany(studentIds = listOf("s-1", "s-2")) }

    @Test
    fun nothingIsSentBeforeTheSummaryIsConfirmed() = runBlocking {
        val bulk = bulk(emptyList())
        bulk.preview()
        assertEquals(75, bulk.toSend)
        assertEquals(listOf(InviteMany(studentIds = listOf("s-1", "s-2")) to true), calls)
        assertFalse(bulk.started)
    }

    @Test
    fun theRestIsSentAsPersonsAndTheCountsAddUp() = runBlocking {
        failOn = 3
        val bulk = bulk(
            listOf(
                InviteManyResult(invited = 50, noEmail = 2, remaining = listOf("p-51", "p-75")),
                InviteManyResult(invited = 20, queued = 5, unverified = 1),
            ),
        )
        bulk.preview()
        bulk.send()
        assertNotNull(bulk.error)
        assertEquals("what was done stays counted", 25, bulk.left)
        assertFalse(bulk.done)
        bulk.send()
        assertTrue(bulk.done)
        assertEquals(InviteMany(personIds = listOf("p-51", "p-75")), calls.last().first)
        assertEquals(InviteManyResult(invited = 70, queued = 5, noEmail = 2, unverified = 1), bulk.sent)
        val before = calls.size
        bulk.send()
        assertEquals(before, calls.size)
    }
}
