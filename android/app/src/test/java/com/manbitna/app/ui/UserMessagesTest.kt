package com.manbitna.app.ui

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.TransportFailure
import java.io.IOException
import java.net.SocketTimeoutException
import java.net.UnknownHostException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * 015 FR-039: a failure reads as what the person can do about it. The school's own localized
 * sentence is shown for a refusal they can fix; status codes, exception text and raw bodies never are.
 */
class UserMessagesTest {
    private fun refused(status: Int, title: String = "") = ProblemException(ApiProblem(status, "code", title))

    @Test
    fun noConnectionATimeoutAndAnUnreadableAnswerAreToldApart() {
        assertEquals(FailureKind.Offline, classifyFailure(UnknownHostException("manbitna.com")))
        assertEquals(FailureKind.Offline, classifyFailure(IOException("connection reset")))
        assertEquals(FailureKind.Timeout, classifyFailure(SocketTimeoutException("timed out")))
        assertEquals(FailureKind.Offline, classifyFailure(ProblemException(TransportFailure.Offline.problem())))
        assertEquals(FailureKind.Timeout, classifyFailure(ProblemException(TransportFailure.Timeout.problem())))
        assertEquals(FailureKind.Unrecognized, classifyFailure(ProblemException(TransportFailure.Unrecognized.problem())))
    }

    @Test
    fun theSchoolsStatusDecidesTheRestAndAnythingElseIsOther() {
        assertEquals(FailureKind.SessionEnded, classifyFailure(refused(401)))
        assertEquals(FailureKind.Denied, classifyFailure(refused(403)))
        assertEquals(FailureKind.Server, classifyFailure(refused(503)))
        assertEquals(FailureKind.Other, classifyFailure(refused(409)))
        assertEquals(FailureKind.Other, classifyFailure(IllegalStateException("boom: raw diagnostic")))
    }

    @Test
    fun onlyAFixableRefusalShowsTheSchoolsOwnSentence() {
        assertEquals("لا يمكن إنهاء هذا الدور", failureTitle(refused(409, " لا يمكن إنهاء هذا الدور ")))
        assertNull("no sentence sent", failureTitle(refused(409)))
        assertNull("sign-in again, not the server's words", failureTitle(refused(401, "Unauthorized")))
        assertNull("denied has its own message", failureTitle(refused(403, "Forbidden")))
        assertNull("a server failure is told in words, not by its title", failureTitle(refused(500, "Internal Server Error")))
        assertNull(failureTitle(UnknownHostException("manbitna.com")))
    }

    @Test
    fun everyKindHasATranslatedMessageAndTheOnesPeopleActOnDifferentlyDiffer() {
        assertFalse(FailureKind.entries.any { failureRes(it) == 0 })
        val acted = listOf(FailureKind.Offline, FailureKind.Timeout, FailureKind.Server, FailureKind.SessionEnded, FailureKind.Denied)
            .map { failureRes(it) }

        assertEquals(acted.size, acted.toSet().size)
    }
}
