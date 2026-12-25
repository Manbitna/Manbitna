package com.manbitna.app.context

import com.manbitna.api.*
import com.manbitna.app.auth.InMemorySessionStore
import com.manbitna.app.auth.StubManbitnaApi
import com.manbitna.app.auth.sampleMembership
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.After
import org.junit.Test
import com.manbitna.app.obs.Obs
import com.manbitna.app.obs.Telemetry

/** Unit tests for context switching, persistence, and revocation fallback (feature 001 T068, US4, US5). */
@OptIn(ExperimentalCoroutinesApi::class)
class ContextViewModelTest {
    private class ScopeLog : Telemetry {
        val calls = mutableListOf<String>()
        override fun breadcrumb(category: String, data: Map<String, String>) = Unit
        override fun captureError(error: Throwable, requestId: String?, clientRequestId: String?) = Unit
        var named: String? = null
        override fun setScope(school: String, role: String, membership: String, account: String?, email: String?) {
            calls += "set:$role"
            named = email
        }
        override fun clearScope() { calls += "clear" }
    }

    @After
    fun resetTelemetry() { Obs.telemetry = com.manbitna.app.obs.NoTelemetry }

    /** 032 FR-012: the report scope follows the active role and is empty after sign-out. */
    @Test
    fun telemetryScopeFollowsTheRoleAndClearsOnSignOut() = runTest {
        val log = ScopeLog().also { Obs.telemetry = it }
        val store = InMemorySessionStore().apply { saveToken("tok") }
        val teacher = sampleMembership("m-sidr-teacher", "teacher", "sidr")
        val api = FakeContextApi(listOf(teacher), mapOf("m-sidr-teacher" to contextFor(teacher)))
        val vm = ContextViewModel(api, store, this)
        vm.bootstrap()
        advanceUntilIdle()
        assertEquals(listOf("set:teacher"), log.calls)
        assertTrue(log.named!!.contains("@")) // 032 FR-042
        vm.signOut(allDevices = false)
        advanceUntilIdle()
        assertEquals(listOf("set:teacher", "clear"), log.calls)
    }

    @Test
    fun switchesContextAndPersistsActiveMembershipAcrossSchools() = runTest {
        val store = InMemorySessionStore().apply { saveToken("tok") }
        val sidrTeacher = sampleMembership("m-sidr-teacher", "teacher", "sidr")
        val nourAdmin = sampleMembership("m-nour-admin", "administrator", "nour")
        val api = FakeContextApi(
            memberships = listOf(sidrTeacher, nourAdmin),
            contexts = mapOf(
                "m-sidr-teacher" to contextFor(sidrTeacher),
                "m-nour-admin" to contextFor(nourAdmin),
            ),
        )
        val vm = ContextViewModel(api, store, this)
        vm.bootstrap()
        advanceUntilIdle()

        // Several memberships with no saved choice -> explicit chooser first.
        assertTrue(vm.state.value.showChooser)
        assertEquals(null, vm.state.value.activeContext)

        vm.switchContext("m-nour-admin")
        advanceUntilIdle()
        assertFalse(vm.state.value.showChooser)
        assertEquals("m-nour-admin", store.readActiveMembershipId())
        assertEquals("nour", vm.state.value.activeContext?.school?.slug)

        vm.switchContext("m-sidr-teacher")
        advanceUntilIdle()
        assertEquals("m-sidr-teacher", store.readActiveMembershipId())
        assertEquals("sidr", vm.state.value.activeContext?.school?.slug)
    }

    @Test
    fun revokedMembershipFallsBackToRemainingRole() = runTest {
        val store = InMemorySessionStore().apply {
            saveToken("tok")
            saveActiveMembershipId("m-ended-teacher")
        }
        val guardian = sampleMembership("m-guardian", "guardian", "sidr")
        val api = FakeContextApi(
            memberships = listOf(guardian),
            contexts = mapOf("m-guardian" to contextFor(guardian)),
        )
        val vm = ContextViewModel(api, store, this)
        vm.bootstrap()
        advanceUntilIdle()

        assertEquals("m-guardian", store.readActiveMembershipId())
        assertEquals("guardian", vm.state.value.activeContext?.role)
    }

    private fun contextFor(m: MembershipSummary) = MembershipContext(
        membershipId = m.membershipId,
        role = m.role,
        personName = m.personName,
        school = m.school,
        settings = DisplaySettings(
            timezone = if (m.school.slug == "sidr") "Africa/Algiers" else "Europe/Paris",
            currency = if (m.school.slug == "sidr") "DZD" else "EUR",
            digitSystem = if (m.school.slug == "sidr") "latn" else "arab",
            monthNames = if (m.school.slug == "sidr") "maghreb" else "mashreq",
            calendarDisplay = "gregorian",
            weekendDays = if (m.school.slug == "sidr") listOf(5, 6) else listOf(6, 7),
            language = "ar",
        ),
        permissions = emptyList(),
        officeWebUrl = "https://manbitna.com/s/${m.school.slug}/${m.role}/",
    )

    private class FakeContextApi(
        private val memberships: List<MembershipSummary>,
        private val contexts: Map<String, MembershipContext>,
    ) : StubManbitnaApi() {
        override suspend fun me() = Me(email = "yusuf@example.test", memberships = memberships)
        override suspend fun context(membershipId: String): MembershipContext =
            contexts[membershipId] ?: throw ProblemException(Problem(title = "ممنوع", status = 403, code = "forbidden"))
    }
}
