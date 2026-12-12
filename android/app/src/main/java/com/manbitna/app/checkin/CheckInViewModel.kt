package com.manbitna.app.checkin

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.ProblemException
import java.util.UUID

sealed interface CheckInState {
    data object Ready : CheckInState
    data object Sending : CheckInState
    data object Unavailable : CheckInState
    data class Answered(val outcome: String, val studentName: String?) : CheckInState
    data class Failed(val problem: ApiProblem) : CheckInState
}

class CheckInViewModel(
    private val api: AttendanceApi,
    private val sessionId: String,
    private val onSignInExpired: () -> Unit = {},
) {
    var state by mutableStateOf<CheckInState>(CheckInState.Ready)
        private set

    fun unavailable() {
        state = CheckInState.Unavailable
    }

    suspend fun scanned(code: String) {
        if (state == CheckInState.Sending) return
        state = CheckInState.Sending
        try {
            val result = api.checkIn(UUID.randomUUID().toString(), sessionId, code)
            state = CheckInState.Answered(result.outcome, result.studentName)
        } catch (e: ProblemException) {
            state = CheckInState.Failed(e.problem)
            if (e.problem.status == 401) onSignInExpired()
        }
    }
}
