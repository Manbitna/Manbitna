package com.manbitna.app.followup

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ContactOptionsDto
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GuardianCallOptionDto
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

        // Missing contact_visibility -> 403 forbidden, dialer not opened.
        api.nextProblem = ApiProblem(403, "forbidden", "غير مخوّل")
        var dialCalledOnError = false
        assertFalse(vm.callGuardian("p-1", "gd-1") { dialCalledOnError = true })
        assertFalse(dialCalledOnError)
        assertEquals("forbidden", vm.problem?.code)
    }
}
