package com.manbitna.app.demo

import com.manbitna.api.Problem
import com.manbitna.api.ProblemException
import com.manbitna.api.demo.DemoApi
import com.manbitna.api.demo.DemoMailboxMessage
import com.manbitna.api.demo.DemoMailboxPage
import com.manbitna.api.demo.DemoPersona
import com.manbitna.api.demo.DemoPersonasResponse
import com.manbitna.api.demo.DemoSession
import com.manbitna.app.auth.SessionStore
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class DemoViewModelTest {
    private class FakeSessionStore : SessionStore {
        private val token = MutableStateFlow<String?>(null)
        private val membership = MutableStateFlow<String?>(null)
        var visitToken: String? = null
        var persona: String? = null

        override val tokenFlow: Flow<String?> = token
        override val activeMembershipIdFlow: Flow<String?> = membership
        override suspend fun readToken(): String? = token.value
        override suspend fun saveToken(token: String) { this.token.value = token }
        override suspend fun readActiveMembershipId(): String? = membership.value
        override suspend fun saveActiveMembershipId(membershipId: String?) { membership.value = membershipId }
        override suspend fun readDemoVisitToken(): String? = visitToken
        override suspend fun saveDemoVisitToken(token: String?) { visitToken = token }
        override suspend fun readDemoPersona(): String? = persona
        override suspend fun saveDemoPersona(persona: String?) { this.persona = persona }
        override suspend fun clear() {
            token.value = null
            membership.value = null
            persona = null
        }
    }

    private class FakeDemoApi(
        var personasResult: DemoPersonasResponse? = DemoPersonasResponse(
            hasCopy = false,
            personas = listOf(
                DemoPersona("director", "عبد الرحمن", "المدير", "يدير المدرسة"),
                DemoPersona("teacher", "فاطمة", "الأستاذة", "تدير أفواجها"),
            ),
        ),
        var nextError: Problem? = null,
    ) : DemoApi {
        var mailboxPages = mutableListOf<DemoMailboxPage>()

        override suspend fun personas(visitToken: String?): DemoPersonasResponse? = personasResult

        override suspend fun enter(persona: String, visitToken: String?): DemoSession {
            nextError?.let { throw ProblemException(it) }
            return DemoSession("sess-$persona", visitToken ?: "visit-1", "mem-$persona", persona)
        }

        override suspend fun switchRole(persona: String, visitToken: String): DemoSession {
            nextError?.let { throw ProblemException(it) }
            return DemoSession("sess-switched-$persona", visitToken, "mem-$persona", persona)
        }

        override suspend fun startOver(visitToken: String, persona: String?): DemoSession {
            nextError?.let { throw ProblemException(it) }
            val p = persona ?: "director"
            return DemoSession("sess-fresh-$p", "visit-2", "mem-fresh-$p", p)
        }

        override suspend fun mailbox(cursor: String?): DemoMailboxPage {
            nextError?.let { throw ProblemException(it) }
            return if (cursor == null) mailboxPages.first() else mailboxPages[1]
        }
    }

    @Test
    fun probeSetsProductModeOn404() = runTest {
        val store = FakeSessionStore()
        val api = FakeDemoApi(personasResult = null)
        val vm = DemoViewModel(api, store, this)

        vm.probe()
        advanceUntilIdle()

        assertTrue(vm.state.value.probed)
        assertFalse(vm.state.value.isDemoServer)
    }

    @Test
    fun enterSwitchRoleAndStartOverPersistSessionAndVisit() = runTest {
        val store = FakeSessionStore()
        val api = FakeDemoApi()
        val vm = DemoViewModel(api, store, this)

        vm.probe()
        advanceUntilIdle()
        assertTrue(vm.state.value.isDemoServer)
        assertEquals(2, vm.state.value.personas.size)

        var entered = 0
        vm.enter("director") { entered++ }
        advanceUntilIdle()
        assertEquals(1, entered)
        assertEquals("sess-director", store.readToken())
        assertEquals("visit-1", store.visitToken)
        assertEquals("mem-director", store.readActiveMembershipId())
        assertEquals("director", vm.state.value.activePersona)

        var switched = 0
        vm.switchRole("teacher", onSwitched = { switched++ }, onCopyEnded = {})
        advanceUntilIdle()
        assertEquals(1, switched)
        assertEquals("sess-switched-teacher", store.readToken())
        assertEquals("visit-1", store.visitToken)
        assertEquals("teacher", vm.state.value.activePersona)

        var restarted = 0
        vm.startOver(onRestarted = { restarted++ }, onCopyEnded = {})
        advanceUntilIdle()
        assertEquals(1, restarted)
        assertEquals("sess-fresh-teacher", store.readToken())
        assertEquals("visit-2", store.visitToken)
        assertEquals("teacher", vm.state.value.activePersona)
    }

    @Test
    fun copyEndedClearsVisitAndSignalsCaller() = runTest {
        val store = FakeSessionStore().apply {
            saveToken("old-sess")
            visitToken = "expired-visit"
            persona = "director"
        }
        val api = FakeDemoApi(
            nextError = Problem(title = "Ended", status = 409, code = "demo_copy_ended"),
        )
        val vm = DemoViewModel(api, store, this)

        var ended = 0
        vm.switchRole("teacher", onSwitched = {}, onCopyEnded = { ended++ })
        advanceUntilIdle()

        assertEquals(1, ended)
        assertNull(store.visitToken)
        assertNull(store.readToken())
        assertEquals("demo_copy_ended", vm.state.value.errorCode)
        assertFalse(vm.state.value.hasCopy)
    }

    @Test
    fun mailboxLoadsInitialAndNextPage() = runTest {
        val store = FakeSessionStore()
        val api = FakeDemoApi().apply {
            mailboxPages += DemoMailboxPage(
                messages = listOf(DemoMailboxMessage("1", "invitation", "a@test", "S1", "B1", "2026-12-01T10:00Z")),
                nextCursor = "c2",
            )
            mailboxPages += DemoMailboxPage(
                messages = listOf(DemoMailboxMessage("2", "inbox_push", "b@test", "S2", "B2", "2026-12-01T09:00Z")),
                nextCursor = null,
            )
        }
        val vm = DemoViewModel(api, store, this)

        vm.loadMailbox(reset = true)
        advanceUntilIdle()
        assertEquals(listOf("1"), vm.state.value.mailboxMessages.map { it.id })
        assertEquals("c2", vm.state.value.mailboxNextCursor)

        vm.loadMailbox(reset = false)
        advanceUntilIdle()
        assertEquals(listOf("1", "2"), vm.state.value.mailboxMessages.map { it.id })
        assertNull(vm.state.value.mailboxNextCursor)
    }
}
