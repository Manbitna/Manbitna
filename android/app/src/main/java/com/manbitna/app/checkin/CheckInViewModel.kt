package com.manbitna.app.checkin

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.ServerClock
import java.time.Instant
import java.util.UUID

sealed interface CheckInState {
    data object Ready : CheckInState
    data object Sending : CheckInState

    /** Stored on the phone, waiting for a connection. */
    data object Queued : CheckInState
    data class Answered(val outcome: String, val groupLabel: String? = null) : CheckInState
    data class Failed(val problem: ApiProblem) : CheckInState

    /** No scanner on this phone (no Play services). */
    data object Unavailable : CheckInState
}

class CheckInViewModel(
    private val api: AttendanceApi,
    private val store: ScanStore,
    private val membershipId: String,
    private val onQueued: () -> Unit = {},
    private val nowMs: () -> Long = { System.currentTimeMillis() },
    private val serverOffsetMs: () -> Long? = { ServerClock.offsetMs },
) {
    var state by mutableStateOf<CheckInState>(CheckInState.Ready)
        private set

    /** Sends what is still waiting, and says what became of an earlier scan. */
    suspend fun open() {
        serverOffsetMs()?.let { store.offsetMs = it }
        store.answer(membershipId)?.let {
            state = CheckInState.Answered(it)
            store.saveAnswer(membershipId, null)
        }
        for (scan in store.pending().filter { it.membershipId == membershipId }) send(scan)
    }

    /** The camera read [code]: it is stamped now, on the school's clock, stored, then sent. */
    suspend fun scanned(code: String) {
        val offset = serverOffsetMs()?.also { store.offsetMs = it } ?: store.offsetMs
        val scan = PendingScan(UUID.randomUUID().toString(), membershipId, code.take(256), Instant.ofEpochMilli(nowMs() + offset).toString())
        store.add(scan)
        send(scan)
    }

    fun unavailable() {
        state = CheckInState.Unavailable
    }

    private suspend fun send(scan: PendingScan) {
        state = CheckInState.Sending
        try {
            state = when (val sent = sendScan(store, api, scan)) {
                is Sent.Answered -> CheckInState.Answered(sent.result.outcome, sent.result.groupLabel)
                Sent.Kept -> CheckInState.Queued
                is Sent.Refused -> CheckInState.Failed(sent.problem.problem)
            }
        } finally {
            // Still stored: no connection, or the student left the screen while it was being sent.
            if (store.pending().any { it.scanId == scan.scanId }) onQueued()
        }
    }
}
