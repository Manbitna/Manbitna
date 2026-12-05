package com.manbitna.app.context

import com.manbitna.api.DisplaySettings
import com.manbitna.api.Me
import com.manbitna.api.MembershipContext
import com.manbitna.api.MembershipSummary
import com.manbitna.api.Problem
import com.manbitna.api.ProblemException
import com.manbitna.app.auth.OFFLINE_RETENTION_MS
import com.manbitna.app.auth.OfflineScope
import com.manbitna.app.auth.SessionStore
import com.manbitna.app.auth.StubManbitnaApi
import com.manbitna.app.auth.sampleMembership
import com.manbitna.app.auth.tokenFingerprint
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.SocketTimeoutException
import java.net.UnknownHostException

/** Session store with the verified copy, like [com.manbitna.app.auth.AndroidSessionStore]. */
private class OfflineSessionStore : SessionStore {
    val token = MutableStateFlow<String?>(null)
    val membership = MutableStateFlow<String?>(null)
    var identity: String? = null
    override val tokenFlow: Flow<String?> = token
    override val activeMembershipIdFlow: Flow<String?> = membership
    override suspend fun readToken() = token.value
    override suspend fun saveToken(token: String) { this.token.value = token }
    override suspend fun readActiveMembershipId() = membership.value
    override suspend fun saveActiveMembershipId(membershipId: String?) { membership.value = membershipId }
    override suspend fun readVerifiedIdentity() = identity
    override suspend fun saveVerifiedIdentity(json: String?) { identity = json }
    override suspend fun clear() { token.value = null; membership.value = null; identity = null }
}

/** Records what the account lifecycle asked of the offline store. */
private class RecordingOfflineWork : OfflineWork {
    var unsent = 0
    var readable = true
    var ended = emptyList<UnsentWork>()
    val calls = mutableListOf<String>()
    override suspend fun onVerified(accountKey: String, membershipIds: Set<String>): List<UnsentWork> {
        calls += "verified:$accountKey:${membershipIds.sorted().joinToString(",")}"
        return ended
    }
    override suspend fun onForeground(accountKey: String, membershipIds: Set<String>) { calls += "foreground:$accountKey" }
    override suspend fun unsentMarks(accountKey: String): Int {
        check(readable)
        return unsent
    }
    override suspend fun trySend(accountKey: String, membershipIds: Set<String>, token: String) { calls += "send:$accountKey" }
    override suspend fun onSignedOut(accountKey: String) { calls += "signedOut:$accountKey"; unsent = 0 }
    override suspend fun discardMembership(accountKey: String, membershipId: String) { calls += "discard:$membershipId" }
    override suspend fun purgeAll() { calls += "purgeAll" }
}

/** A school answering for one account; `failure` makes every call fail the given way. */
private class SchoolApi(
    var email: String,
    var memberships: List<MembershipSummary>,
    var refused: Set<String> = emptySet(),
    var accountId: String? = "00000000-0000-4000-8000-000000000001",
) : StubManbitnaApi() {
    var failure: Throwable? = null
    var signedOut = 0
    override suspend fun me(): Me {
        failure?.let { throw it }
        return Me(email = email, memberships = memberships, accountId = accountId)
    }
    override suspend fun context(membershipId: String): MembershipContext {
        failure?.let { throw it }
        if (membershipId in refused) throw ProblemException(Problem(title = "ممنوع", status = 403, code = "membership_ended"))
        return contextOf(memberships.first { it.membershipId == membershipId })
    }
    override suspend fun signOut() {
        failure?.let { throw it }
        signedOut++
    }
    override suspend fun signOutAll() = signOut()
}

private fun contextOf(m: MembershipSummary) = MembershipContext(
    membershipId = m.membershipId,
    role = m.role,
    personName = m.personName,
    school = m.school,
    settings = DisplaySettings("Africa/Algiers", "DZD", "latn", "maghreb", "gregorian", listOf(5, 6), "ar"),
    permissions = emptyList(),
    officeWebUrl = "https://sidr.manbitna.com/teacher/",
)

/**
 * 015 FR-030/FR-031 account lifecycle: an outage is never a sign-out, the last verified context of
 * the same session works offline for 72 h, an expired sign-in keeps unsent work, a refused role
 * falls back, another account never inherits a context, and sign-out asks before deleting marks.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class ContextViewModelOfflineTest {
    private val teacher = sampleMembership("m-teacher", "teacher", "sidr")
    private val guardian = sampleMembership("m-guardian", "guardian", "sidr")
    private var now = 1_800_000_000_000L

    private fun TestScope.viewModel(api: SchoolApi, store: OfflineSessionStore, work: OfflineWork = RecordingOfflineWork()) =
        ContextViewModel(api, store, this, work) { now }

    @Test
    fun offlineColdStartRestoresTheLastVerifiedContextOfTheSameSession() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-1") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        viewModel(api, store).bootstrap()
        advanceUntilIdle()

        // Restart in airplane mode.
        api.failure = UnknownHostException("manbitna.com")
        now += 3_600_000L
        val restarted = viewModel(api, store)
        restarted.bootstrap()
        advanceUntilIdle()
        val s = restarted.state.value
        assertTrue(s.authenticated)
        assertTrue(s.offline)
        assertEquals(ConnectionIssue.Offline, s.connectionIssue)
        assertEquals("m-teacher", s.activeContext?.membershipId)
        assertEquals(OfflineScope("account:${api.accountId}", "school-sidr", "m-teacher", "teacher"), s.offlineScope)
        assertEquals(tokenFingerprint("tok-1"), s.sessionKey)
        assertNull("no raw exception text", s.errorTitle)

        // Back online: the same scope, verified again.
        api.failure = null
        restarted.retry()
        advanceUntilIdle()
        assertFalse(restarted.state.value.offline)
        assertEquals(s.offlineScope, restarted.state.value.offlineScope)
    }

    @Test
    fun anOutageWithNothingUsableSavedAsksForARetryNotForSignIn() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-1") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        api.failure = SocketTimeoutException("read timed out")
        val vm = viewModel(api, store)
        vm.bootstrap()
        advanceUntilIdle()
        assertFalse(vm.state.value.authenticated)
        assertEquals(ConnectionIssue.Timeout, vm.state.value.connectionIssue)
        assertFalse(vm.state.value.sessionExpired)
        assertEquals("the session is kept", "tok-1", store.readToken())

        // A verified copy older than 72 h is not used either.
        api.failure = null
        vm.retry()
        advanceUntilIdle()
        assertTrue(vm.state.value.authenticated)
        api.failure = UnknownHostException("manbitna.com")
        now += OFFLINE_RETENTION_MS + 1
        val later = viewModel(api, store)
        later.bootstrap()
        advanceUntilIdle()
        assertFalse(later.state.value.authenticated)
        assertEquals(ConnectionIssue.Offline, later.state.value.connectionIssue)
    }

    @Test
    fun aCopyVerifiedForAnotherSessionIsNeverUsedOffline() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-a") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        viewModel(api, store).bootstrap()
        advanceUntilIdle()

        store.saveToken("tok-b") // another sign-in on the phone, not yet verified
        api.failure = UnknownHostException("manbitna.com")
        val vm = viewModel(api, store)
        vm.bootstrap()
        advanceUntilIdle()
        assertFalse(vm.state.value.authenticated)
        assertNull(vm.state.value.activeContext)
        assertEquals(ConnectionIssue.Offline, vm.state.value.connectionIssue)
    }

    @Test
    fun anAccountRefusalDoesNotReopenThePreviouslyVerifiedRoster() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-1") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        val vm = viewModel(api, store)
        vm.bootstrap()
        advanceUntilIdle()
        api.failure = ProblemException(Problem(title = "ممنوع", status = 403, code = "forbidden"))
        vm.retry()
        advanceUntilIdle()
        assertNull(vm.state.value.activeContext)
        assertNull(store.readVerifiedIdentity())
        assertTrue(vm.state.value.showChooser)
        assertFalse(vm.state.value.offline)
    }

    @Test
    fun signingOutAllDevicesRequiresASchoolAnswerButLocalSignOutDoesNot() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-1") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        val vm = viewModel(api, store)
        vm.bootstrap()
        advanceUntilIdle()
        api.failure = UnknownHostException()
        vm.signOut(allDevices = true)
        advanceUntilIdle()
        assertTrue(vm.state.value.signOutAllUnconfirmed)
        assertEquals("tok-1", store.readToken())
        vm.signOut(allDevices = false)
        advanceUntilIdle()
        assertNull(store.readToken())
    }

    @Test
    fun anExpiredSignInGoesToSignInAndKeepsUnsentWork() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-1") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        val work = RecordingOfflineWork().apply { unsent = 3 }
        api.failure = ProblemException(Problem(title = "سجّل الدخول", status = 401, code = "unauthenticated"))
        val vm = viewModel(api, store, work)
        vm.bootstrap()
        advanceUntilIdle()
        assertFalse(vm.state.value.authenticated)
        assertTrue(vm.state.value.sessionExpired)
        assertNull(vm.state.value.connectionIssue)
        assertNull(store.readToken())
        assertFalse("unsent marks are not deleted", work.calls.any { it.startsWith("signedOut") })
    }

    @Test
    fun aRefusedRoleFallsBackToARemainingRoleWithoutARetryState() = runTest {
        val store = OfflineSessionStore().apply {
            saveToken("tok-1")
            saveActiveMembershipId("m-teacher")
        }
        val api = SchoolApi("amina@example.test", listOf(teacher, guardian), refused = setOf("m-teacher"))
        val vm = viewModel(api, store)
        vm.bootstrap()
        advanceUntilIdle()
        // The refused teacher role is not retried; the remaining guardian role opens.
        assertNull(vm.state.value.connectionIssue)
        assertFalse(vm.state.value.offline)
        assertEquals("guardian", vm.state.value.activeContext?.role)
        assertEquals("m-guardian", vm.state.value.offlineScope?.membershipId)
        assertEquals("m-guardian", store.readActiveMembershipId())
    }

    @Test
    fun anotherAccountNeverInheritsThePreviousContext() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-a") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        val work = RecordingOfflineWork()
        val vm = viewModel(api, store, work)
        vm.bootstrap()
        advanceUntilIdle()
        val keyA = "account:${api.accountId}"
        assertEquals(keyA, vm.state.value.offlineScope?.accountKey)

        val seen = mutableListOf<AppContextState>()
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { vm.state.collect { seen += it } }
        val other = sampleMembership("m-other-teacher", "teacher", "sidr")
        // The same address may later belong to someone else.
        api.accountId = "00000000-0000-4000-8000-000000000002"
        api.memberships = listOf(other)
        store.saveToken("tok-b")
        vm.onSignedIn()
        advanceUntilIdle()

        val keyB = "account:${api.accountId}"
        assertEquals("m-other-teacher", vm.state.value.activeContext?.membershipId)
        assertEquals(keyB, vm.state.value.offlineScope?.accountKey)
        assertTrue(work.calls.contains("verified:$keyB:m-other-teacher"))
        assertTrue(
            "B's session never shows A's context or scope",
            seen.filter { it.sessionKey == tokenFingerprint("tok-b") }
                .all { it.activeContext?.membershipId != "m-teacher" && it.offlineScope?.accountKey != keyA },
        )
    }

    @Test
    fun anAddressChangeKeepsTheVerifiedOwnersWorkButALegacySessionIsNotReused() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-a") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        val vm = viewModel(api, store)
        vm.bootstrap()
        advanceUntilIdle()
        val owner = vm.state.value.offlineScope
        api.email = "new-address@example.test"
        store.saveToken("tok-b")
        vm.onSignedIn()
        advanceUntilIdle()
        assertEquals(owner, vm.state.value.offlineScope)

        api.accountId = null
        vm.retry()
        advanceUntilIdle()
        val legacy = vm.state.value.offlineScope
        assertNotNull(legacy)
        assertNotEquals(owner, legacy)
        store.saveToken("tok-c")
        vm.onSignedIn()
        advanceUntilIdle()
        assertNotEquals(legacy, vm.state.value.offlineScope)
    }

    @Test
    fun signOutWithUnsentMarksTriesToSendThenAsksBeforeDeleting() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-1") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        val work = RecordingOfflineWork()
        val vm = viewModel(api, store, work)
        vm.bootstrap()
        advanceUntilIdle()
        val key = "account:${api.accountId}"

        work.unsent = 2
        vm.signOut(allDevices = false)
        advanceUntilIdle()
        assertTrue(work.calls.contains("send:$key"))
        assertEquals(PendingSignOut(allDevices = false, unsentMarks = 2), vm.state.value.signOutPending)
        assertEquals("still signed in", "tok-1", store.readToken())

        vm.cancelSignOut()
        assertNull(vm.state.value.signOutPending)
        assertTrue(vm.state.value.authenticated)

        vm.signOut(allDevices = false)
        advanceUntilIdle()
        vm.confirmSignOut()
        advanceUntilIdle()
        assertTrue(work.calls.contains("signedOut:$key"))
        assertNull(store.readToken())
        assertNull(store.readVerifiedIdentity())
        assertFalse(vm.state.value.authenticated)
        assertEquals(1, api.signedOut)
    }

    @Test
    fun unreadableStorageIsNeverTreatedAsAnEmptyOutboxOnSignOut() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-1") }
        val work = RecordingOfflineWork().apply { readable = false }
        val vm = viewModel(SchoolApi("amina@example.test", listOf(teacher)), store, work)
        vm.bootstrap()
        advanceUntilIdle()
        vm.signOut(allDevices = false)
        advanceUntilIdle()
        assertEquals(PendingSignOut(false, null), vm.state.value.signOutPending)
        vm.cancelSignOut()
        assertEquals("tok-1", store.readToken())
        assertFalse(work.calls.any { it.startsWith("signedOut:") })
    }

    @Test
    fun signOutWithoutUnsentMarksDoesNotAsk() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-1") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        val work = RecordingOfflineWork()
        val vm = viewModel(api, store, work)
        vm.bootstrap()
        advanceUntilIdle()
        vm.signOut(allDevices = false)
        advanceUntilIdle()
        assertNull(vm.state.value.signOutPending)
        assertFalse(vm.state.value.authenticated)
        assertTrue(work.calls.contains("signedOut:account:${api.accountId}"))
    }

    @Test
    fun endedRolesUnsentMarksWaitForAnExplicitDiscard() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-1") }
        val api = SchoolApi("amina@example.test", listOf(guardian))
        val work = RecordingOfflineWork().apply {
            ended = listOf(UnsentWork("m-teacher", "s-1", "الأولى أ", "2026-11-01", 4))
        }
        val vm = viewModel(api, store, work)
        vm.bootstrap()
        advanceUntilIdle()
        assertEquals(4, vm.state.value.unsentForEndedRoles.single().marks)
        vm.discardUnsentForEndedRole("m-teacher")
        advanceUntilIdle()
        assertTrue(work.calls.contains("discard:m-teacher"))
        assertTrue(vm.state.value.unsentForEndedRoles.isEmpty())
    }

    @Test
    fun demoResetPurgesTheOfflineStoreAndTheVerifiedCopy() = runTest {
        val store = OfflineSessionStore().apply { saveToken("tok-1") }
        val api = SchoolApi("amina@example.test", listOf(teacher))
        val work = RecordingOfflineWork()
        val vm = viewModel(api, store, work)
        vm.bootstrap()
        advanceUntilIdle()
        store.clear() // the demo copy ended and its session went with it
        vm.onDemoReset()
        advanceUntilIdle()
        assertTrue(work.calls.contains("purgeAll"))
        assertNull(store.readVerifiedIdentity())
        assertFalse(vm.state.value.authenticated)
    }
}
