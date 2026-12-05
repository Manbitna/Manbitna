package com.manbitna.app.attendance

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.TeacherOfRecordDto
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.attendance.local.BatchState
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.attendance.sync.prefetchRegisters
import com.manbitna.app.auth.OfflineScope
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 015 FR-031, 004 R7: the API proves no end for a cover assignment, so a substitute's roster is
 * shown only from the school, never from the phone; a refresh that finds the cover ended removes
 * the roster and keeps the marks (blocked) until the teacher discards them. Regular registers,
 * reading teachers and office roles keep their offline copy unchanged.
 */
class SubstituteEligibilityTest {
    private val clock = 1_800_000_000_000L
    private val store = InMemoryRegisterStore()
    private val fetched = mutableListOf<String>()
    private val api = object : FakeAttendanceApi() {
        override suspend fun getRegister(sessionId: String): RegisterViewDto {
            fetched += sessionId
            return super.getRegister(sessionId)
        }
    }

    private fun engine(scope: OfflineScope = TEACHER_A) = SyncEngine(store, api, scope, nowMs = { clock })

    private fun coverView(sessionId: String, canWrite: Boolean = true) =
        registerView(sessionId, pupils("p-1", "p-2"), canWrite = canWrite)
            .copy(teacherOfRecord = TeacherOfRecordDto("st-sub", "خالد", "cover"))

    private fun item(view: RegisterViewDto, cover: Boolean) =
        MyRegisterItemDto(view.session, view.scope, "untouched", view.dueAt, cover, view.roster.size, true)

    @Test
    fun aSubstitutesRosterIsNeverKeptOrShownFromThePhone() = runBlocking {
        val engine = engine()
        engine.cacheView(coverView("s-cover"))
        assertNull(engine.cachedView("s-cover"))
        assertNull("no pupil names kept", store.registers.getValue(Triple(TEACHER_A.accountKey, TEACHER_A.membershipId, "s-cover")).viewJson)

        // Other groups keep what they had: a regular register, a teacher who only reads a covered
        // session, and an office role.
        engine.cacheView(registerView("s-regular", pupils("p-1")))
        assertNotNull(engine.cachedView("s-regular"))
        engine.cacheView(coverView("s-read", canWrite = false))
        assertNotNull(engine.cachedView("s-read"))
        val office = engine(OfflineScope(TEACHER_A.accountKey, TEACHER_A.schoolId, "m-a-admin", "administrator"))
        office.cacheView(coverView("s-cover"))
        assertNotNull(office.cachedView("s-cover"))
    }

    @Test
    fun coverRowsStayOutOfTheOfflineListAndThePrefetch() = runBlocking {
        val cover = coverView("s-cover")
        val regular = registerView("s-regular", pupils("p-1"))
        api.registers["s-cover"] = cover
        api.registers["s-regular"] = regular
        api.myRegisters += item(cover, cover = true)
        api.myRegisters += item(regular, cover = false)
        val engine = engine()
        prefetchRegisters(engine, api, "2026-11-01", "2026-11-02", clock)
        assertEquals(listOf("s-regular"), fetched)
        assertEquals(listOf("s-regular"), engine.cachedList("2026-11-01", "2026-11-02").map { it.session.id })
    }

    @Test
    fun anEndedCoverKeepsTheMarksAndOnlyTheSchoolShowsTheRoster() = runBlocking {
        api.registers["s-cover"] = coverView("s-cover")
        val online = RegisterViewModel(api, engine(), nowMs = { clock })
        assertTrue(online.open("s-cover"))
        online.setMark("p-1", "absent")

        // Restart without a connection: the roster is not served from the phone; the mark is kept.
        api.nextProblem = TransportFailure.Offline.problem()
        val offline = RegisterViewModel(api, engine(), nowMs = { clock })
        assertFalse(offline.open("s-cover"))
        assertNull(offline.register)
        assertEquals("network_unavailable", offline.problem?.code)
        assertEquals("absent", engine().pendingMarks("s-cover")["p-1"])

        // Back online, the cover has ended: no roster, the mark is blocked, nothing is deleted.
        api.nextProblem = ApiProblem(403, "cover_access_ended", "")
        val refused = RegisterViewModel(api, engine(), nowMs = { clock })
        assertFalse(refused.open("s-cover"))
        assertNull(refused.register)
        assertEquals(SyncIndicatorState.NEEDS_DISCARD_CONFIRM, refused.syncState)
        assertEquals(1, refused.unsentMarks)
        assertEquals(listOf(BatchState.BLOCKED), store.batches.values.map { it.state })
        assertEquals(1, store.marks.size)
        assertFalse("never sent again", engine().state("s-cover").retryable)

        // The teacher decides: discarding removes it (the reload is refused again, harmlessly).
        api.nextProblem = ApiProblem(403, "cover_access_ended", "")
        refused.discardUnsent()
        assertTrue(store.marks.isEmpty() && store.batches.isEmpty())
    }
}
