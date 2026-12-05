package com.manbitna.app.attendance

import android.app.Application
import android.content.Context
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.RegisterSummaryDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.api.SyncResultDto
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.attendance.local.RegisterDatabase
import com.manbitna.app.attendance.sync.OfflineHousekeeping
import com.manbitna.app.attendance.sync.RoomRegisterStore
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * 015 FR-031/FR-038 on the real Room schema (JVM, Robolectric): marks made without a connection
 * survive closing and reopening the database (process death) and reach the school once, and the
 * scoped queries never return another account's rows. The device run of the same journey is
 * `androidTest/.../OfflineRegisterTest`.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34])
class RegisterRoomStoreTest {
    private val context: Context = ApplicationProvider.getApplicationContext()
    private val dbName = "registers-room-test.db"

    @Before
    fun clean() {
        context.deleteDatabase(dbName)
    }

    @After
    fun tidy() {
        context.deleteDatabase(dbName)
    }

    private fun open() = Room.databaseBuilder(context, RegisterDatabase::class.java, dbName).build()

    @Test
    fun offlineMarksSurviveARestartAndReachTheSchoolOnce() = runBlocking {
        val first = open()
        val offline = FakeAttendanceApi()
        val engine = SyncEngine(RoomRegisterStore(first), offline, TEACHER_A)
        engine.cacheView(registerView("s-1", pupils("p-1", "p-2")))
        engine.recordMark("s-1", "p-1", "absent")
        engine.recordMark("s-1", "p-2", "present")
        engine.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1", "p-2"), baseRevision = 1)
        offline.nextProblem = TransportFailure.Offline.problem()
        assertEquals(SyncIndicatorState.SUBMITTED_LOCAL, engine.flush("s-1").indicator)
        first.close()

        val second = open()
        val online = FakeAttendanceApi()
        val received = mutableListOf<SyncRequestDto>()
        online.syncHandler = { sid, req ->
            received += req
            SyncResultDto(RegisterSummaryDto(sid, "submitted", 2, "2026-11-01T08:20:00Z"), req.ops.map { it.opId }, receivedAt = "2026-11-01T08:20:00Z")
        }
        val restarted = SyncEngine(RoomRegisterStore(second), online, TEACHER_A)
        assertEquals(mapOf("p-1" to "absent", "p-2" to "present"), restarted.pendingMarks("s-1"))
        assertNotNull("the roster opens offline after the restart", restarted.cachedView("s-1"))
        assertEquals(SyncIndicatorState.SUBMITTED_LOCAL, restarted.state("s-1").indicator)

        assertEquals(SyncIndicatorState.SENT, restarted.flush("s-1").indicator)
        assertEquals(SyncIndicatorState.SENT, restarted.flush("s-1").indicator)
        assertEquals("sent once", 1, received.size)
        assertEquals(mapOf("p-1" to "absent", "p-2" to "present"), received.single().ops.associate { it.studentId to it.mark })
        assertTrue(second.registerDao().allMarks().isEmpty())
        assertTrue(second.registerDao().allBatches().isEmpty())
        second.close()
    }

    @Test
    fun anotherAccountOnTheSamePhoneNeitherSeesNorSendsTheWork() = runBlocking {
        val db = open()
        val store = RoomRegisterStore(db)
        val api = FakeAttendanceApi()
        val received = mutableListOf<SyncRequestDto>()
        api.syncHandler = { sid, req ->
            received += req
            SyncResultDto(RegisterSummaryDto(sid, "in_progress", 2), req.ops.map { it.opId }, receivedAt = "2026-11-01T08:20:00Z")
        }
        val a = SyncEngine(store, api, TEACHER_A)
        a.cacheView(registerView("s-1", pupils("p-1", "p-2")))
        a.recordMark("s-1", "p-1", "absent")
        a.recordMark("s-1", "p-2", "late")
        a.sealCurrentBatch("s-1")

        val b = SyncEngine(store, api, TEACHER_B)
        assertNull(b.cachedView("s-1"))
        assertTrue(b.pendingMarks("s-1").isEmpty())
        assertTrue(b.cachedList("2026-11-01", "2026-11-02").isEmpty())
        b.flush("s-1")
        assertTrue(received.isEmpty())

        // B is verified on the phone: A's roster names leave it, A's unsent marks stay for A.
        val housekeeping = OfflineHousekeeping(store)
        housekeeping.onVerified(TEACHER_B.accountKey, setOf(TEACHER_B.membershipId))
        assertNull(a.cachedView("s-1"))
        assertEquals(2, housekeeping.unsentMarks(TEACHER_A.accountKey))
        assertEquals(0, housekeeping.unsentMarks(TEACHER_B.accountKey))
        housekeeping.deleteAccount(TEACHER_B.accountKey)
        assertEquals(2, housekeeping.unsentMarks(TEACHER_A.accountKey))

        // A's explicit sign-out (after confirming) removes everything of A.
        housekeeping.deleteAccount(TEACHER_A.accountKey)
        assertTrue(db.registerDao().allRegisters().isEmpty())
        assertTrue(db.registerDao().allMarks().isEmpty())
        assertTrue(db.registerDao().allBatches().isEmpty())
        db.close()
    }
}
