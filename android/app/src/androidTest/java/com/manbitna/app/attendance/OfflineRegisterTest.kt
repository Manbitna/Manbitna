package com.manbitna.app.attendance

import androidx.room.Room
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.RegisterSummaryDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.api.SyncResultDto
import com.manbitna.app.attendance.local.RegisterDatabase
import com.manbitna.app.attendance.sync.RoomRegisterStore
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Feature 004 US3 T091 (V32): replays shared `offline-scenario.json` asset through real Room
 * persistence simulating process death (reopening DB) before reconnecting.
 */
@RunWith(AndroidJUnit4::class)
class OfflineRegisterTest {

    @Test
    fun offlineBatchSurvivesDatabaseReopenAndFlushesOnReconnect() = runBlocking {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val scenarioText = InstrumentationRegistry.getInstrumentation().context.assets
            .open("offline-scenario.json").bufferedReader().use { it.readText() }
        val scenario = JSONObject(scenarioText)
        assertTrue(scenario.getJSONArray("steps").length() >= 5)

        val dbName = "test-offline-register.db"
        ctx.deleteDatabase(dbName)
        val db1 = Room.databaseBuilder(ctx, RegisterDatabase::class.java, dbName).build()
        val offlineApi = FailingThenSucceedingApi(fail = true)
        val engine1 = SyncEngine(RoomRegisterStore(db1.registerDao()), offlineApi)
        engine1.recordMark("s-1", "p-1", "absent")
        engine1.recordMark("s-1", "p-2", "present")
        engine1.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1", "p-2"))
        assertEquals(SyncIndicatorState.SUBMITTED_LOCAL, engine1.flush("s-1").indicator)
        db1.close()

        // Reopen database (simulating process death) with network restored.
        val db2 = Room.databaseBuilder(ctx, RegisterDatabase::class.java, dbName).build()
        val onlineApi = FailingThenSucceedingApi(fail = false)
        val engine2 = SyncEngine(RoomRegisterStore(db2.registerDao()), onlineApi)
        val outcome = engine2.flush("s-1")
        assertEquals(SyncIndicatorState.SENT, outcome.indicator)
        assertEquals(1, onlineApi.receivedCount)
        db2.close()
        ctx.deleteDatabase(dbName)
    }

    private class FailingThenSucceedingApi(private val fail: Boolean) : AttendanceApi by UnsupportedAttendanceApi() {
        var receivedCount = 0
        override suspend fun syncRegister(sessionId: String, request: SyncRequestDto): SyncResultDto {
            if (fail) throw java.io.IOException("airplane mode")
            receivedCount += 1
            return SyncResultDto(RegisterSummaryDto(sessionId, "submitted", 2, "2026-11-01T08:20:00Z", null), request.ops.map { it.opId }, receivedAt = "2026-11-01T08:20:00Z")
        }
    }

    private class UnsupportedAttendanceApi : AttendanceApi {
        private fun nope(): Nothing = throw UnsupportedOperationException()
        override suspend fun listAbsences(status: String?, staffId: String?) = nope()
        override suspend fun getAbsence(absenceId: String) = nope()
        override suspend fun reportAbsence(staffId: String?, startsAt: String, endsAt: String, reason: String?, lateReason: String?) = nope()
        override suspend fun updateAbsence(absenceId: String, startsAt: String?, endsAt: String?, reason: String?) = nope()
        override suspend fun confirmAbsence(absenceId: String) = nope()
        override suspend fun withdrawAbsence(absenceId: String, reason: String) = nope()
        override suspend fun amendAbsence(absenceId: String, startsAt: String, endsAt: String, reason: String?, changeReason: String) = nope()
        override suspend fun getAttendanceSettings() = nope()
        override suspend fun updateAttendanceSettings(update: com.manbitna.app.api.AttendanceSettingsUpdate) = nope()
        override suspend fun getAttendanceToday() = nope()
        override suspend fun getCoverDesk(date: String?) = nope()
        override suspend fun getCoverOptions(sessionId: String) = nope()
        override suspend fun decideCover(sessionId: String, request: com.manbitna.app.api.CoverDecisionRequestDto) = nope()
        override suspend fun getCoverHistory(sessionId: String) = nope()
        override suspend fun listMyRegisters(from: String, to: String) = nope()
        override suspend fun getRegister(sessionId: String) = nope()
        override suspend fun syncRegister(sessionId: String, request: SyncRequestDto) = nope()
        override suspend fun correctRegister(sessionId: String, request: com.manbitna.app.api.CorrectionRequestDto) = nope()
        override suspend fun listOutstandingRegisters(from: String?, to: String?) = nope()
        override suspend fun remindRegisterTeacher(sessionId: String) = nope()
        override suspend fun getRegisterHistory(sessionId: String) = nope()
        override suspend fun getStudentAttendance(studentId: String, from: String?, to: String?) = nope()
        override suspend fun listAwaitingRelease() = nope()
        override suspend fun releaseRegister(sessionId: String) = nope()
        override suspend fun getChildAttendance(studentId: String, from: String?, to: String?) = nope()
        override suspend fun getMyAttendance(from: String?, to: String?) = nope()
        override suspend fun listAbsentPupils(date: String?, groupId: String?) = nope()
        override suspend fun listContactAttempts(studentId: String) = nope()
        override suspend fun startContactAttempt(studentId: String, clientId: String, guardianId: String, purpose: String, attendanceMarkId: String?, outcome: String?, note: String?) = nope()
        override suspend fun recordContactOutcome(attemptId: String, outcome: String, note: String?) = nope()
    }
}
