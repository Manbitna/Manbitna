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
import com.manbitna.app.ui.FailureKind
import java.io.IOException
import java.net.SocketTimeoutException
import java.net.UnknownHostException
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

        /** A transport-level failure (no connection, a timeout, an unreadable answer) instead of a problem document. */
        var nextFailure: Throwable? = null

        override suspend fun personas(visitToken: String?): DemoPersonasResponse? = personasResult

        override suspend fun enter(persona: String, visitToken: String?): DemoSession {
            nextFailure?.let { throw it }
            nextError?.let { throw ProblemException(it) }
            return DemoSession("sess-$persona", visitToken ?: "visit-1", "mem-$persona", persona)
        }

        override suspend fun switchRole(persona: String, visitToken: String): DemoSession {
            nextFailure?.let { throw it }
            nextError?.let { throw ProblemException(it) }
            return DemoSession("sess-switched-$persona", visitToken, "mem-$persona", persona)
        }

        override suspend fun startOver(visitToken: String, persona: String?): DemoSession {
            nextFailure?.let { throw it }
            nextError?.let { throw ProblemException(it) }
            val p = persona ?: "director"
            return DemoSession("sess-fresh-$p", "visit-2", "mem-fresh-$p", p)
        }

        override suspend fun mailbox(cursor: String?): DemoMailboxPage {
            nextFailure?.let { throw it }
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

    // 015 FR-039: what the entrance, the demo bar and the mailbox may say about a failed request.

    @Test
    fun aLostConnectionIsATypedFailureAndNeverTheExceptionText() = runTest {
        val api = FakeDemoApi().apply {
            nextFailure = UnknownHostException("Unable to resolve host \"10.0.2.2\": No address associated with hostname")
        }
        val vm = DemoViewModel(api, FakeSessionStore(), this)

        vm.enter("director") {}
        advanceUntilIdle()

        val state = vm.state.value
        assertEquals(FailureKind.Offline, state.failure)
        assertNull("no exception text is kept", state.errorTitle)
        assertNull(state.errorCode)
        assertFalse("not busy any more", state.busy)
        assertFalse("the network address is nowhere in the state", state.toString().contains("10.0.2.2"))
    }

    @Test
    fun aTimeoutIsToldApartFromNoConnectionAndNeitherKeepsItsText() = runTest {
        val api = FakeDemoApi()
        val vm = DemoViewModel(api, FakeSessionStore(), this)

        api.nextFailure = SocketTimeoutException("timeout to /10.0.2.2:8080")
        vm.enter("director") {}
        advanceUntilIdle()
        assertEquals(FailureKind.Timeout, vm.state.value.failure)
        assertFalse(vm.state.value.toString().contains("10.0.2.2"))

        api.nextFailure = IOException("Failed to connect to /10.0.2.2:8080")
        vm.enter("director") {}
        advanceUntilIdle()
        assertEquals(FailureKind.Offline, vm.state.value.failure)
        assertFalse(vm.state.value.toString().contains("10.0.2.2"))
    }

    @Test
    fun aRefusalKeepsTheDemoSchoolsOwnSentenceAndItsCode() = runTest {
        val api = FakeDemoApi(
            nextError = Problem(title = "The demo school is very busy right now.", status = 429, code = "demo_busy"),
        )
        val vm = DemoViewModel(api, FakeSessionStore(), this)

        vm.enter("director") {}
        advanceUntilIdle()

        val state = vm.state.value
        assertEquals("demo_busy", state.errorCode)
        assertEquals("The demo school is very busy right now.", state.errorTitle)
        assertNull("a sentence from the school needs no translated kind", state.failure)
    }

    @Test
    fun anAnswerThatIsNotAProblemDocumentNeverBecomesText() = runTest {
        // The demo client makes a problem with the raw body as its title (code http_*) when the body is not a problem
        // document: a Wi-Fi sign-in page or a proxy error. That body is not the school's sentence.
        val api = FakeDemoApi(
            nextError = Problem(title = "<html><body>Sign in to the Wi-Fi at 10.0.2.2</body></html>", status = 511, code = "http_511"),
        )
        val vm = DemoViewModel(api, FakeSessionStore(), this)

        vm.enter("director") {}
        advanceUntilIdle()
        assertNull(vm.state.value.errorTitle)
        assertEquals(FailureKind.Unrecognized, vm.state.value.failure)
        assertFalse(vm.state.value.toString().contains("10.0.2.2"))

        api.nextError = Problem(title = "Bad Request", status = 400, code = "http_400")
        vm.enter("director") {}
        advanceUntilIdle()
        assertNull(vm.state.value.errorTitle)
        assertEquals(FailureKind.Unrecognized, vm.state.value.failure)
    }

    @Test
    fun aServerFailureWithNoSentenceIsTheServerKind() = runTest {
        val api = FakeDemoApi(nextError = Problem(title = "", status = 500, code = "internal_error"))
        val vm = DemoViewModel(api, FakeSessionStore(), this)

        vm.enter("director") {}
        advanceUntilIdle()

        assertEquals(FailureKind.Server, vm.state.value.failure)
        assertNull(vm.state.value.errorTitle)
    }

    @Test
    fun aNewRequestAndClearErrorForgetTheEarlierFailure() = runTest {
        val api = FakeDemoApi().apply { nextFailure = IOException("connection reset") }
        val vm = DemoViewModel(api, FakeSessionStore(), this)
        vm.enter("director") {}
        advanceUntilIdle()
        assertEquals(FailureKind.Offline, vm.state.value.failure)

        vm.clearError()
        assertNull(vm.state.value.failure)

        vm.enter("director") {}
        advanceUntilIdle()
        assertEquals(FailureKind.Offline, vm.state.value.failure)
        api.nextFailure = null
        vm.enter("director") {}
        advanceUntilIdle()
        assertNull("a request that works clears the failure", vm.state.value.failure)
        assertEquals("director", vm.state.value.activePersona)
    }

    @Test
    fun aMailboxThatCannotBeReadIsATypedFailureAndAReadClearsIt() = runTest {
        val api = FakeDemoApi().apply {
            mailboxPages += DemoMailboxPage(listOf(DemoMailboxMessage("1", "invitation", "a@test", "S1", "B1", "2026-12-01T10:00Z")), null)
            nextFailure = IOException("Failed to connect to /10.0.2.2:8080")
        }
        val vm = DemoViewModel(api, FakeSessionStore(), this)

        vm.loadMailbox(reset = true)
        advanceUntilIdle()
        val failed = vm.state.value
        assertEquals(FailureKind.Offline, failed.mailboxFailure)
        assertNull(failed.mailboxError)
        assertFalse(failed.mailboxLoading)
        assertFalse(failed.toString().contains("10.0.2.2"))

        api.nextFailure = null
        vm.loadMailbox(reset = true)
        advanceUntilIdle()
        assertNull(vm.state.value.mailboxFailure)
        assertEquals(listOf("1"), vm.state.value.mailboxMessages.map { it.id })
    }

    @Test
    fun aRefusedMailboxKeepsTheSchoolsSentence() = runTest {
        val api = FakeDemoApi(nextError = Problem(title = "Sign in again to read the mailbox.", status = 422, code = "validation_failed"))
        val vm = DemoViewModel(api, FakeSessionStore(), this)

        vm.loadMailbox(reset = true)
        advanceUntilIdle()

        assertEquals("Sign in again to read the mailbox.", vm.state.value.mailboxError)
        assertNull(vm.state.value.mailboxFailure)
    }
}
