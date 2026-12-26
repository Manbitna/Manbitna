package com.manbitna.app.operator

import com.manbitna.app.auth.SessionStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

/** 053 T029: a support session is held in memory and never touches what the phone keeps. */
class SupportSessionStoreTest {
    private class Device : SessionStore {
        val token = MutableStateFlow<String?>("own")
        val membership = MutableStateFlow<String?>(null)
        var identity: String? = "operator"
        var cleared = 0
        override val tokenFlow: Flow<String?> = token
        override val activeMembershipIdFlow: Flow<String?> = membership
        override suspend fun readToken() = token.value
        override suspend fun saveToken(token: String) { this.token.value = token }
        override suspend fun readActiveMembershipId() = membership.value
        override suspend fun saveActiveMembershipId(membershipId: String?) { membership.value = membershipId }
        override suspend fun readVerifiedIdentity() = identity
        override suspend fun saveVerifiedIdentity(json: String?) { identity = json }
        override suspend fun clear() { cleared++; token.value = null }
    }

    @Test
    fun aSupportSessionLeavesThePhoneAsItWas() = runBlocking {
        val device = Device()
        val store = SupportSessionStore(device)
        store.enter("bound", "m-1")
        assertEquals("bound", store.tokenFlow.first())
        store.saveActiveMembershipId("m-1")
        store.saveVerifiedIdentity("member")
        assertEquals("member", store.readVerifiedIdentity())
        // The session ends under it (sign-out or 401): only the support session goes.
        store.clear()
        assertFalse(store.inSupport)
        assertEquals("own", store.readToken())
        assertEquals(null, device.membership.value)
        assertEquals("operator", device.identity)
        assertEquals(0, device.cleared)
    }
}
