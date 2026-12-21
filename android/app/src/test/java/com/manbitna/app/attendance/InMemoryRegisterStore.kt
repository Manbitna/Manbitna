package com.manbitna.app.attendance

import com.manbitna.app.attendance.local.LocalMarkEntity
import com.manbitna.app.attendance.local.LocalRegisterEntity
import com.manbitna.app.attendance.local.OutboxBatchEntity
import com.manbitna.app.attendance.sync.LocalRegisterStore
import com.manbitna.app.auth.OfflineScope
import com.manbitna.app.behaviour.OutboxNoteEntity

/**
 * In-memory [LocalRegisterStore] for JVM tests, keyed exactly like the Room tables: registers by
 * (account, membership, session), marks by (account, membership, session, student).
 */
internal class InMemoryRegisterStore : LocalRegisterStore {
    val registers = linkedMapOf<Triple<String, String, String>, LocalRegisterEntity>()
    val marks = linkedMapOf<List<String>, LocalMarkEntity>()
    val batches = linkedMapOf<String, OutboxBatchEntity>()
    /** Tests run one coroutine at a time, so a transaction is the block itself. */
    override suspend fun <T> transaction(block: suspend () -> T): T = block()

    private fun key(r: LocalRegisterEntity) = Triple(r.accountKey, r.membershipId, r.sessionId)
    private fun key(m: LocalMarkEntity) = listOf(m.accountKey, m.membershipId, m.sessionId, m.studentId)

    override suspend fun register(scope: OfflineScope, sessionId: String) = registers[Triple(scope.accountKey, scope.membershipId, sessionId)]
    override suspend fun registers(scope: OfflineScope) = registers.values
        .filter { it.accountKey == scope.accountKey && it.membershipId == scope.membershipId }
        .sortedWith(compareBy({ it.sessionDate }, { it.startTime }))
    override suspend fun marks(scope: OfflineScope, sessionId: String) = marks.values
        .filter { it.accountKey == scope.accountKey && it.membershipId == scope.membershipId && it.sessionId == sessionId }
    override suspend fun batches(scope: OfflineScope, sessionId: String) = batches.values
        .filter { it.accountKey == scope.accountKey && it.membershipId == scope.membershipId && it.sessionId == sessionId }
        .sortedWith(compareBy({ it.createdAtMs }, { it.batchId }))
    override suspend fun allRegisters() = registers.values.toList()
    override suspend fun allMarks() = marks.values.toList()
    override suspend fun allBatches() = batches.values.sortedWith(compareBy({ it.createdAtMs }, { it.batchId }))
    override suspend fun putRegister(entity: LocalRegisterEntity) { registers[key(entity)] = entity }
    override suspend fun putMarks(marks: List<LocalMarkEntity>) { marks.forEach { this.marks[key(it)] = it } }
    override suspend fun putBatch(batch: OutboxBatchEntity) { batches[batch.batchId] = batch }
    override suspend fun deleteRegisters(entities: List<LocalRegisterEntity>) { entities.forEach { registers.remove(key(it)) } }
    override suspend fun deleteMarks(marks: List<LocalMarkEntity>) { marks.forEach { this.marks.remove(key(it)) } }
    override suspend fun deleteBatch(batchId: String) { batches.remove(batchId) }
    override suspend fun deleteAll() { registers.clear(); marks.clear(); batches.clear(); notes.clear() }

    /** Set by tests that model a phone upgraded from store version 1. */
    var legacy = false
    override suspend fun hasLegacyUnsent() = legacy

    // 040 behaviour notes
    val notes = linkedMapOf<String, OutboxNoteEntity>()
    override suspend fun notes(scope: OfflineScope, sessionId: String) = notes.values
        .filter { it.accountKey == scope.accountKey && it.membershipId == scope.membershipId && it.sessionId == sessionId }
        .sortedWith(compareBy({ it.createdAtMs }, { it.clientNoteId }))
    override suspend fun allNotes() = notes.values.sortedWith(compareBy({ it.createdAtMs }, { it.clientNoteId }))
    override suspend fun putNote(note: OutboxNoteEntity) { notes[note.clientNoteId] = note }
    override suspend fun deleteNote(clientNoteId: String) { notes.remove(clientNoteId) }
}
