package com.manbitna.app.followup

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.AbsentPupilItemDto
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.AwaitingReleaseItemDto
import com.manbitna.app.api.ContactAttemptDto
import com.manbitna.app.api.ContactOptionsDto
import com.manbitna.app.api.OutstandingItemDto
import com.manbitna.app.api.OutstandingTotalsDto
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.StudentAttendanceDto
import com.manbitna.app.api.isRetryable
import java.time.LocalDate
import java.util.UUID

/** The days a register stays listed as missing: today and the six before, as on the web home. `to` is exclusive. */
internal fun overdueWindow(today: LocalDate): Pair<String, String> =
    today.minusDays(6).toString() to today.plusDays(1).toString()

/** US4 T121 + US6 T143: pupil attendance history + separate contact attempts. */
class PupilAttendanceViewModel(private val api: AttendanceApi, private val loadContactAttempts: Boolean = true) {
    var attendance by mutableStateOf<StudentAttendanceDto?>(null)
        private set
    var contactAttempts by mutableStateOf<List<ContactAttemptDto>>(emptyList())
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    suspend fun load(studentId: String, from: String? = null, to: String? = null): Boolean {
        problem = null
        return try {
            attendance = api.getStudentAttendance(studentId, from, to)
            if (loadContactAttempts) {
                contactAttempts = try {
                    api.listContactAttempts(studentId).attempts
                } catch (_: ProblemException) {
                    emptyList()
                }
            }
            true
        } catch (e: ProblemException) {
            problem = e.problem
            false
        }
    }
}

/** US6 T143: call sheet — logs attempt BEFORE opening dialer; handles contact_visibility 403. */
class CallSheetViewModel(
    private val api: AttendanceApi,
    private val uuidGen: () -> String = { UUID.randomUUID().toString() },
) {
    private val pendingClientIds = mutableMapOf<Triple<String, String, String?>, String>()

    var options by mutableStateOf<ContactOptionsDto?>(null)
        private set
    var lastDialUri by mutableStateOf<String?>(null)
        private set
    var lastAttempt by mutableStateOf<ContactAttemptDto?>(null)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    suspend fun load(studentId: String): Boolean = runCatchingProblem {
        options = api.listContactAttempts(studentId)
    }

    /** Logs the contact attempt first and invokes [onOpenDialer] with the returned `tel:` URI. */
    suspend fun callGuardian(
        studentId: String,
        guardianId: String,
        attendanceMarkId: String? = null,
        /** The pickup request the call is about (038 FR-065), instead of an attendance entry. */
        presenceRequestId: String? = null,
        onOpenDialer: (String) -> Unit = {},
    ): Boolean {
        val target = Triple(studentId, guardianId, presenceRequestId ?: attendanceMarkId)
        val clientId = pendingClientIds.getOrPut(target, uuidGen)
        val accepted = runCatchingProblem {
            val purpose = if (presenceRequestId == null) "absence_follow_up" else "presence_request"
            val started = api.startContactAttempt(studentId, clientId, guardianId, purpose, attendanceMarkId, presenceRequestId = presenceRequestId)
            lastAttempt = started.attempt
            lastDialUri = started.tel
            started.tel?.let(onOpenDialer)
        }
        if (accepted || problem?.isRetryable != true) pendingClientIds.remove(target)
        return accepted
    }

    suspend fun recordOutcome(attemptId: String, outcome: String, note: String? = null): Boolean = runCatchingProblem {
        val saved = api.recordContactOutcome(attemptId, outcome, note)
        lastAttempt = saved
        options = options?.let { o -> o.copy(attempts = listOf(saved) + o.attempts.filter { it.id != saved.id }) }
    }

    private suspend fun runCatchingProblem(block: suspend () -> Unit): Boolean {
        problem = null
        return try { block(); true } catch (e: ProblemException) { problem = e.problem; false }
    }
}
