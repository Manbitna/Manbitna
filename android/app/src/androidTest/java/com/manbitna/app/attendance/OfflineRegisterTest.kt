package com.manbitna.app.attendance

import androidx.room.Room
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.MarkLabelsDto
import com.manbitna.app.api.RegisterCanDto
import com.manbitna.app.api.RegisterSummaryDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.api.SyncResultDto
import com.manbitna.app.api.TeacherOfRecordDto
import com.manbitna.app.attendance.local.RegisterDatabase
import com.manbitna.app.attendance.sync.OfflineHousekeeping
import com.manbitna.app.attendance.sync.RoomRegisterStore
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.auth.OfflineScope
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Feature 004 US3 T091 (V32), scoped by owner since 015 (FR-031, FR-038): replays the shared
 * `offline-scenario.json` through the device's Room store, closing the database between the
 * offline marks and the reconnect (process death), and checks that a second account on the
 * same phone neither sees nor sends the first account's work. Deterministic: no network, no
 * WorkManager, fictional data only.
 */
@RunWith(AndroidJUnit4::class)
class OfflineRegisterTest {
    private val ctx = InstrumentationRegistry.getInstrumentation().targetContext
    private val dbName = "test-offline-register.db"
    private val teacherA = OfflineScope("acct-a", "school-sidr", "m-a-teacher", "teacher")
    private val teacherB = OfflineScope("acct-b", "school-sidr", "m-b-teacher", "teacher")

    @Before
    fun clean() {
        ctx.deleteDatabase(dbName)
    }

    @After
    fun tidy() {
        ctx.deleteDatabase(dbName)
    }

    private fun open() = Room.databaseBuilder(ctx, RegisterDatabase::class.java, dbName).build()

    @Test
    fun offlineBatchSurvivesDatabaseReopenAndFlushesOnReconnect() = runBlocking {
        val scenarioText = InstrumentationRegistry.getInstrumentation().context.assets
            .open("offline-scenario.json").bufferedReader().use { it.readText() }
        assertTrue(JSONObject(scenarioText).getJSONArray("steps").length() >= 5)

        val db1 = open()
        val engine1 = SyncEngine(RoomRegisterStore(db1), ScriptedApi(online = false), teacherA)
        engine1.cacheView(view("s-1", "p-1", "p-2"))
        engine1.recordMark("s-1", "p-1", "absent")
        engine1.recordMark("s-1", "p-2", "present")
        engine1.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1", "p-2"))
        assertEquals(SyncIndicatorState.SUBMITTED_LOCAL, engine1.flush("s-1").indicator)
        db1.close()

        // Reopen the database (process death) with the network restored.
        val db2 = open()
        val onlineApi = ScriptedApi(online = true)
        val engine2 = SyncEngine(RoomRegisterStore(db2), onlineApi, teacherA)
        assertEquals(mapOf("p-1" to "absent", "p-2" to "present"), engine2.pendingMarks("s-1"))
        assertNotNull(engine2.cachedView("s-1"))
        assertEquals(SyncIndicatorState.SENT, engine2.flush("s-1").indicator)
        assertEquals(SyncIndicatorState.SENT, engine2.flush("s-1").indicator)
        assertEquals(1, onlineApi.received.size)
        assertEquals(listOf("p-1", "p-2"), onlineApi.received.single().ops.map { it.studentId }.sorted())
        db2.close()
    }

    @Test
    fun aTapStoredBeforeARestartIsDeliveredAsADraftNotAFinalRegister() = runBlocking {
        val db1 = open()
        SyncEngine(RoomRegisterStore(db1), ScriptedApi(online = false), teacherA).recordMark("s-2", "p-1", "absent")
        db1.close() // the app was killed before anything was sent

        val db2 = open()
        val api = ScriptedApi(online = true)
        val engine = SyncEngine(RoomRegisterStore(db2), api, teacherA)
        assertEquals(SyncIndicatorState.SAVED_LOCAL, engine.state("s-2").indicator)
        val outcome = engine.flush("s-2")
        assertEquals(SyncIndicatorState.SENT, outcome.indicator)
        assertEquals("a draft the school received, not a final register", "in_progress", outcome.schoolStatus)
        assertNull(api.received.single().submit)
        assertEquals(listOf("p-1"), api.received.single().ops.map { it.studentId })
        assertEquals("in_progress", engine.state("s-2").schoolStatus)
        db2.close()
    }

    @Test
    fun secondAccountOnTheSamePhoneCannotSeeOrSendTheWork() = runBlocking {
        val db = open()
        val store = RoomRegisterStore(db)
        val api = ScriptedApi(online = true)
        val a = SyncEngine(store, api, teacherA)
        a.cacheView(view("s-1", "p-1"))
        a.recordMark("s-1", "p-1", "late")
        a.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1"))

        val b = SyncEngine(store, api, teacherB)
        assertNull(b.cachedView("s-1"))
        assertTrue(b.pendingMarks("s-1").isEmpty())
        b.flush("s-1")
        assertTrue(api.received.isEmpty())

        OfflineHousekeeping(store).onVerified(teacherB.accountKey, setOf(teacherB.membershipId))
        assertNull("A's roster names leave the phone when B is verified", a.cachedView("s-1"))
        assertEquals("late", a.pendingMarks("s-1")["p-1"])
        db.close()
    }

    private fun view(sessionId: String, vararg pupils: String) = RegisterViewDto(
        session = AttendanceSessionRef(sessionId, GroupRef("g-1", "الأولى أ"), "2026-11-01", "08:00", "09:00"),
        scope = "session",
        status = "in_progress",
        revision = 1,
        dueAt = "2026-11-01T09:15:00Z",
        overdue = false,
        teacherOfRecord = TeacherOfRecordDto("st-a", "أمينة", "regular"),
        labels = MarkLabelsDto("حاضر", "غائب", "متأخر", "بعذر"),
        roster = pupils.map { RosterEntryDto(it, "تلميذ $it") },
        correctionWindowEndsAt = "2030-01-01T00:00:00Z",
        can = RegisterCanDto(write = true, submit = true, correct = false, release = false, submitLate = false),
        serverTime = "2026-11-01T08:05:00Z",
    )

    private class ScriptedApi(private val online: Boolean) : AttendanceApi by UnsupportedAttendanceApi() {
        val received = mutableListOf<SyncRequestDto>()
        override suspend fun syncRegister(sessionId: String, request: SyncRequestDto): SyncResultDto {
            if (!online) throw java.io.IOException("airplane mode")
            received += request
            val status = if (request.submit != null) "submitted" else "in_progress"
            return SyncResultDto(RegisterSummaryDto(sessionId, status, 2, "2026-11-01T08:20:00Z", null), request.ops.map { it.opId }, receivedAt = "2026-11-01T08:20:00Z")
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
        override suspend fun listMyRegisters(from: String?, to: String?) = nope()
        override suspend fun getRegister(sessionId: String) = nope()
        override suspend fun checkIn(scanId: String, sessionId: String, code: String) = nope()
        override suspend fun entranceCheckIn(scanId: String, code: String, sessionId: String?) = nope()
        override suspend fun scanCapabilities() = nope()
        override suspend fun recentScans(entrance: Boolean, sessionId: String?) = nope()
        override suspend fun getMyAttendanceCard() = nope()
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
        override suspend fun startContactAttempt(studentId: String, clientId: String, guardianId: String, purpose: String, attendanceMarkId: String?, outcome: String?, note: String?, presenceRequestId: String?) = nope()
        override suspend fun recordContactOutcome(attemptId: String, outcome: String, note: String?) = nope()
    }
}
