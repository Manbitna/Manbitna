package com.manbitna.app.attendance

import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.HttpAttendanceApi
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.attendance.local.decodeRegisterView
import com.manbitna.app.attendance.local.encodeRegisterView
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncScheduler
import java.net.ServerSocket
import kotlin.concurrent.thread
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 059 FR-007, FR-008, FR-013: a family's announced absence on the teacher's register. Fictional data. */
class AnnouncedRegisterTest {
    private val store = InMemoryRegisterStore()
    private var clock = 1_800_000_000_000L
    private var ids = 0
    private val roster = pupils("p-1", "p-2", "p-3").map { if (it.studentId == "p-2") it.copy(announced = true) else it }

    private fun engine(api: AttendanceApi) = SyncEngine(store, api, TEACHER_A, nowMs = { clock }, newId = { "id-${++ids}" })
    private fun viewModel(api: AttendanceApi) = RegisterViewModel(api, engine(api), SyncScheduler.None, nowMs = { clock })

    @Test
    fun markingTheRestLeavesAnAnnouncedPupilToTheTeacher() = runBlocking {
        val api = FakeAttendanceApi().apply { registers["s-1"] = registerView("s-1", roster) }
        val vm = viewModel(api)
        assertTrue(vm.open("s-1"))
        assertEquals(listOf("p-1", "p-3"), vm.markRemainingPresent())
        assertEquals(null, vm.marks["p-2"])
        // Nothing is marked for them, so the register cannot go until the teacher chooses, and any mark is allowed.
        assertFalse(vm.submit())
        assertEquals(listOf("p-2"), vm.missingStudentIds)
        vm.undoMarkRemaining()
        assertTrue(vm.marks.values.all { it == null })
        vm.setMark("p-2", "present")
        assertEquals("present", vm.marks["p-2"])
    }

    @Test
    fun offlineTheSavedRosterStillSaysItAndTheRestStillSkipsThem() = runBlocking {
        val api = FakeAttendanceApi().apply { registers["s-1"] = registerView("s-1", roster) }
        assertTrue(viewModel(api).open("s-1"))
        // The app restarted without a connection: only the phone's own copy is left.
        val offline = object : AttendanceApi by FakeAttendanceApi() {
            override suspend fun getRegister(sessionId: String) = throw ProblemException(TransportFailure.Offline.problem())
        }
        val vm = viewModel(offline)
        assertTrue(vm.open("s-1"))
        assertEquals(listOf("p-2"), vm.register!!.roster.filter { it.announced }.map { it.studentId })
        assertEquals(listOf("p-1", "p-3"), vm.markRemainingPresent())
        assertEquals(setOf("p-1", "p-3"), engine(offline).pendingMarks("s-1").keys)
    }

    @Test
    fun aRosterSavedBeforeThisVersionStillOpens() {
        val saved = encodeRegisterView(registerView("s-1", roster))
        val older = saved.replace(Regex(""","announced":(true|false)"""), "")
        assertFalse("announced" in older)
        assertEquals(listOf(false, false, false), decodeRegisterView(older)!!.roster.map { it.announced })
        assertEquals(roster, decodeRegisterView(saved)!!.roster)
    }

    /** The school never sends the reason here; were it ever to, the phone still would not keep it. */
    @Test
    fun aReasonInTheAnswerIsNeverKeptOnThePhone() = runBlocking {
        val body = """{"session":{"id":"s-1","group":{"id":"g-1","label":"الأولى أ"},"session_date":"2026-11-01","start_time":"08:00","end_time":"09:00","status":"scheduled"},
            "scope":"session","status":"in_progress","revision":1,"due_at":"2026-11-01T09:15:00Z","overdue":false,
            "teacher_of_record":{"staff_id":"st-a","name":"أمينة","source":"regular"},
            "labels":{"present":"حاضر","absent":"غائب","late":"متأخر","excused":"بعذر"},
            "roster":[{"student_id":"p-2","name":"سلمى","mark":null,"activity":false,"announced":true,"category":"illness"}],
            "correction_window_ends_at":"2030-01-01T00:00:00Z","can":{"write":true,"submit":true,"correct":false,"release":false,"submit_late":false},
            "server_time":"2026-11-01T08:05:00Z"}""".toByteArray()
        ServerSocket(0).use { socket ->
            thread(isDaemon = true) {
                socket.accept().use {
                    val reader = it.getInputStream().bufferedReader()
                    while (!reader.readLine().isNullOrEmpty()) Unit
                    it.getOutputStream().run {
                        write("HTTP/1.1 200 X\r\nContent-Type: application/json\r\nContent-Length: ${body.size}\r\nConnection: close\r\n\r\n".toByteArray())
                        write(body)
                        flush()
                    }
                }
            }
            val vm = viewModel(HttpAttendanceApi("http://127.0.0.1:${socket.localPort}", "m-1", "t"))
            assertTrue(vm.open("s-1"))
            assertTrue(vm.register!!.roster.single().announced)
            assertFalse("illness" in vm.register.toString())
            val saved = store.registers.values.joinToString { it.toString() }
            assertTrue("the roster is saved", "p-2" in saved)
            assertFalse("illness" in saved)
        }
    }
}
