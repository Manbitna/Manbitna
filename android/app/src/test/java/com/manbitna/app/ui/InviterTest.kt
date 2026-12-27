package com.manbitna.app.ui

import com.manbitna.api.Invitation
import com.manbitna.api.InvitationCreate
import com.manbitna.api.InviteAccount
import com.manbitna.api.ManbitnaApi
import com.manbitna.app.auth.StubManbitnaApi
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

/** 055: one tap, its undo, and when the form has to ask (FR-008, FR-009). */
class InviterTest {
    private val sent = mutableListOf<InvitationCreate>()
    private var created = true
    private val api = object : ManbitnaApi by StubManbitnaApi() {
        override suspend fun inviteOnce(membershipId: String, body: InvitationCreate): Pair<Invitation, Boolean> {
            sent += body
            return Invitation("inv", "m", "a@example.test", body.role, "pending", "2030-01-01T00:00:00Z") to created
        }
    }
    private val inviter = Inviter(api, "m", CoroutineScope(Dispatchers.Unconfined))
    private fun target(state: String, role: String?) = InviteTarget("p", "Wassim", InviteAccount(state), role)

    @Test
    fun oneTapSendsTheRoleDefaultsAndOffersUndo() {
        inviter.tap(target("none", "teacher"))
        assertEquals(InvitationCreate("p", "teacher"), sent.single())
        assertEquals("inv", inviter.notice?.undo)
        assertEquals(1, inviter.revision)
    }

    @Test
    fun anEarlierInvitationIsNeverOfferedForUndo() {
        created = false
        inviter.tap(target("none", "teacher"))
        assertNull(inviter.notice?.undo)
    }

    @Test
    fun withoutAnEmailOrARoleTheFormAsks() {
        inviter.tap(target("no_email", "teacher"))
        inviter.tap(target("none", null))
        assertNotNull(inviter.form)
        assertEquals(emptyList<InvitationCreate>(), sent)
    }

    @Test
    fun aGuardianCanHoldNoPermission() = assertEquals(emptyList<String>(), grantsFor("guardian"))
}
