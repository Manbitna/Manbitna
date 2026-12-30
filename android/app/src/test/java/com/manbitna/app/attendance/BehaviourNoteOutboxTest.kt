package com.manbitna.app.attendance

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.BehaviourNewNotes
import com.manbitna.app.api.BehaviourNote
import com.manbitna.app.api.BehaviourNoteTarget
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.ProblemException
import com.manbitna.app.attendance.local.BatchState
import com.manbitna.app.attendance.sync.OfflineHousekeeping
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncScheduler
import com.manbitna.app.behaviour.NoteDelivery
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

/** A 040 school that records each note send; [offline] and [refuse] model the edge cases. Fictional data. */
private class FakeNotes(private val school: FakeSchool) : BehaviourNotesApi {
    val sent = mutableListOf<BehaviourNewNotes>()
    /** What the school held when each note arrived: the marks it had received by then. */
    val marksAtArrival = mutableListOf<Map<String, String?>>()
    var offline = false
    var refuse: ApiProblem? = null

    override suspend fun send(notes: BehaviourNewNotes): List<BehaviourNote> {
        if (offline) throw IOException("airplane mode")
        refuse?.let { throw ProblemException(it) }
        // Idempotent per clientNoteId, as the server: a resend is stored once.
        if (sent.none { it.notes == notes.notes }) {
            sent += notes
            marksAtArrival += school.marks()
        }
        return emptyList()
    }

    override suspend fun compose(studentId: String) = error("unused")
    override suspend fun preview(notes: BehaviourNewNotes) = error("unused")
    override suspend fun list(filter: com.manbitna.app.api.BehaviourFilter, cursor: String?) = error("unused")
    override suspend fun detail(noteId: String) = error("unused")
    override suspend fun correct(noteId: String, kind: String, motives: List<String>, text: String?, reason: String, expectedVersion: Int) = error("unused")
    override suspend fun withdraw(noteId: String, reason: String) = error("unused")
    override suspend fun acknowledge(noteId: String) = error("unused")
    override suspend fun forwardPreview(noteId: String) = error("unused")
    override suspend fun forward(noteId: String, guardianIds: List<String>, directionWord: String?, ackRequested: Boolean) = error("unused")
    override suspend fun setFollowUp(noteId: String, on: String?, done: Boolean) = error("unused")
    override suspend fun recordContactOutcome(noteId: String, guardianId: String, outcome: String, note: String?, id: String?) = error("unused")
    override suspend fun lessonCounts(sessionId: String) = error("unused")
    override suspend fun staffMessages(noteId: String) = error("unused")
    override suspend fun sendStaffMessage(noteId: String, id: String, text: String) = error("unused")
    override suspend fun studentNotes(studentId: String) = error("unused")
    override suspend fun export(filter: com.manbitna.app.api.BehaviourFilter, purpose: String) = error("unused")
    override suspend fun familyNote(noticeId: String) = error("unused")
}

/** 040 FR-003 and the spec's edge cases: notes travel after the register's marks, once, and a refusal is kept. */
class BehaviourNoteOutboxTest {
    private val store = InMemoryRegisterStore()
    private val school = FakeSchool(listOf("p-1", "p-2"))
    private val notes = FakeNotes(school)
    private var ids = 0
    private fun engine() = SyncEngine(store, school, TEACHER_A, newId = { "id-${++ids}" }, notesApi = notes)

    private fun note(id: String, pupil: String) =
        BehaviourNewNotes(listOf(BehaviourNoteTarget(id, pupil)), "praise", listOf("praise.participated"), null, "both", "g-1", "s-1")

    @Test
    fun anOfflineNoteLeavesAfterTheMarksAndOnlyOnce() = runBlocking {
        val engine = engine()
        school.offline = true
        notes.offline = true
        engine.recordMark("s-1", "p-1", "absent")
        engine.queueNote("s-1", note("n-1", "p-1"))
        assertTrue("kept for the background job", engine.flush("s-1").retryable)
        assertTrue(notes.sent.isEmpty())

        // The connection returns for the notes first: they still wait for the marks.
        notes.offline = false
        engine.flush("s-1")
        assertTrue("never before the marks written earlier", notes.sent.isEmpty())

        school.offline = false
        val outcome = engine.flush("s-1")
        assertEquals(listOf("n-1"), notes.sent.map { it.notes.single().clientNoteId })
        assertEquals("the school had the mark when the note arrived", "absent", notes.marksAtArrival.single()["p-1"])
        assertTrue(engine.queuedNotes("s-1").isEmpty())
        assertFalse(outcome.retryable)

        // A retried sync sends nothing again.
        engine.flush("s-1")
        assertEquals(1, notes.sent.size)
    }

    @Test
    fun aLostAnswerIsResentWithTheSameIdAndStoredOnce() = runBlocking {
        val engine = engine()
        engine.queueNote("s-1", note("n-2", "p-2"))
        engine.queueNote("s-1", note("n-2", "p-2")) // a double tap keeps one row
        assertEquals(1, store.notes.size)
        val sealed = store.notes.getValue("n-2").bodyJson
        notes.offline = true
        engine.flush("s-1")
        assertEquals(sealed, store.notes.getValue("n-2").bodyJson)
        assertEquals(1, store.notes.getValue("n-2").attempts)
        notes.offline = false
        engine.flush("s-1")
        assertEquals(1, notes.sent.size)
    }

    @Test
    fun aRefusalKeepsTheNoteWithItsReasonUntilTheTeacherDiscardsIt() = runBlocking {
        val engine = engine()
        engine.queueNote("s-1", note("n-3", "p-1"))
        engine.queueNote("s-1", note("n-4", "p-2"))
        notes.refuse = ApiProblem(403, "forbidden", "لم تعد تدرّس هذا التلميذ.")
        val outcome = engine.flush("s-1")
        val kept = engine.queuedNotes("s-1")
        assertEquals(listOf(BatchState.BLOCKED, BatchState.BLOCKED), kept.map { it.state })
        assertEquals("forbidden", kept.first().problemCode)
        assertEquals(403, kept.first().problemStatus)
        assertFalse("a refusal is not retried", outcome.retryable)
        engine.discardNote("n-3")
        assertEquals(listOf("n-4"), engine.queuedNotes("s-1").map { it.clientNoteId })
    }

    @Test
    fun theRowCountsNotesSentOrWaitingButNotARefusedText() = runBlocking {
        school.registers["s-1"] = registerView("s-1", pupils("p-1", "p-2"))
        val vm = RegisterViewModel(school, engine(), SyncScheduler.None)
        assertTrue(vm.open("s-1"))
        val unused: suspend (BehaviourNewNotes) -> Unit = { error("the register sends through its outbox") }
        assertEquals(NoteDelivery.Sent, vm.sendBehaviourNotes(note("n-1", "p-1"), unused))
        assertEquals(1, vm.noteCount("p-1"))

        notes.refuse = ApiProblem(422, "validation_failed", "")
        assertTrue(vm.sendBehaviourNotes(note("n-2", "p-1"), unused) is NoteDelivery.Refused)
        assertEquals("a text the school refused is neither kept nor counted", 1, vm.noteCount("p-1"))
        assertTrue(store.notes.isEmpty())

        notes.refuse = null
        notes.offline = true
        assertEquals(NoteDelivery.Queued, vm.sendBehaviourNotes(note("n-3", "p-2"), unused))
        assertEquals(1, vm.noteCount("p-2"))
    }

    @Test
    fun signingOutLeavesNoNoteTextOnThePhone() = runBlocking {
        val engine = engine()
        notes.offline = true
        engine.queueNote("s-1", note("n-5", "p-1"))
        val housekeeping = OfflineHousekeeping(store)
        assertEquals(listOf(TEACHER_A.membershipId to "s-1"), housekeeping.queued(TEACHER_A.accountKey, setOf(TEACHER_A.membershipId)))
        assertEquals("the sign-out warning counts the note", 1, housekeeping.unsentMarks(TEACHER_A.accountKey))
        housekeeping.deleteAccount(TEACHER_A.accountKey)
        assertTrue(store.notes.isEmpty())
    }

    @Test
    fun aNoteOfAnEndedRoleWaitsForTheOwnersDecision() = runBlocking {
        notes.offline = true
        engine().queueNote("s-1", note("n-6", "p-1"))
        val housekeeping = OfflineHousekeeping(store)
        val ended = housekeeping.endedRoles(TEACHER_A.accountKey, emptySet())
        assertEquals(listOf(TEACHER_A.membershipId to "s-1"), ended.map { it.membershipId to it.sessionId })
        assertTrue("never sent under an ended role", housekeeping.queued(TEACHER_A.accountKey, emptySet()).isEmpty())
        housekeeping.deleteMembership(TEACHER_A.accountKey, TEACHER_A.membershipId)
        assertTrue(store.notes.isEmpty())
    }
}
