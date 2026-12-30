package com.manbitna.app.followup

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ContactOptionsDto
import com.manbitna.app.api.ContactAttemptStartedDto
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GuardianCallOptionDto
import com.manbitna.app.api.ProblemException
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US6 T136: logs contact attempt BEFORE opening dialer; handles 403 permission refusal. */
class CallSheetViewModelTest {
    @Test
    fun logsAttemptBeforeOpeningDialerAndHandlesPermissionRefusal() = runBlocking {
        val api = FakeAttendanceApi()
        api.contactOptions = ContactOptionsDto(
            guardians = listOf(GuardianCallOptionDto("gd-1", "فاطمة", "mother", 1, true)),
            attempts = emptyList(),
        )
        val vm = CallSheetViewModel(api, uuidGen = { "cid-1" })
        assertTrue(vm.load("p-1"))

        var openedUri: String? = null
        var attemptWasLoggedBeforeDial = false
        assertTrue(
            vm.callGuardian("p-1", "gd-1", "m-1") { uri ->
                openedUri = uri
                attemptWasLoggedBeforeDial = api.startedAttempts.any { it.id == "cid-1" }
            }
        )
        assertTrue("attempt must be persisted before dialer opens", attemptWasLoggedBeforeDial)
        assertEquals("tel:+213555000111", openedUri)

        assertTrue(vm.recordOutcome("cid-1", "no_answer", "لا رد"))
        assertEquals("no_answer", vm.lastAttempt?.outcome)
        assertEquals("the saved call is listed at once (015 FR-027)", listOf("cid-1" to "no_answer"), vm.options?.attempts?.map { it.id to it.outcome })

        // Missing contact_visibility -> 403 forbidden, dialer not opened.
        api.nextProblem = ApiProblem(403, "forbidden", "غير مخوّل")
        var dialCalledOnError = false
        assertFalse(vm.callGuardian("p-1", "gd-1") { dialCalledOnError = true })
        assertFalse(dialCalledOnError)
        assertEquals("forbidden", vm.problem?.code)
    }

    @Test
    fun explicitRetryAfterLostCallResponseReusesTheAttemptId() = runBlocking {
        val api = object : FakeAttendanceApi() {
            val submittedIds = mutableListOf<String>()

            override suspend fun startContactAttempt(
                studentId: String,
                clientId: String,
                guardianId: String,
                purpose: String,
                attendanceMarkId: String?,
                outcome: String?,
                note: String?,
                presenceRequestId: String?,
            ): ContactAttemptStartedDto {
                submittedIds += clientId
                if (submittedIds.size == 1) throw ProblemException(ApiProblem(0, "network_timeout", ""))
                return super.startContactAttempt(studentId, clientId, guardianId, purpose, attendanceMarkId, outcome, note, presenceRequestId)
            }
        }
        var minted = 0
        val vm = CallSheetViewModel(api, uuidGen = { "attempt-${++minted}" })

        assertFalse(vm.callGuardian("pupil", "guardian", "mark"))
        assertTrue(vm.callGuardian("pupil", "guardian", "mark"))
        assertEquals(listOf("attempt-1", "attempt-1"), api.submittedIds)
        assertEquals("mark", vm.lastAttempt?.attendanceMarkId)
    }
}
