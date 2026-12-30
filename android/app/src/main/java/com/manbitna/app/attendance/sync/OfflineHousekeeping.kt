package com.manbitna.app.attendance.sync

import com.manbitna.app.attendance.local.BatchState
import com.manbitna.app.attendance.local.LocalRegisterEntity
import com.manbitna.app.context.UnsentWork

/**
 * Account-wide rules for the on-phone register store (004 R4; 015 FR-031), free of Android so
 * they run in JVM tests:
 *
 * - a mark row exists until the school acknowledges it or its owner confirms a discard, so
 *   "unsent" is simply every mark row of the account;
 * - rosters (names) are kept only for the verified account's current roles and only while
 *   usable (72 h, correction window); unsent marks outlive them, without names;
 * - work of another account is never shown, sent or deleted without that account's decision.
 */
class OfflineHousekeeping(
    private val store: LocalRegisterStore,
    private val nowMs: () -> Long = { System.currentTimeMillis() },
) {
    /** Batches the verified account may send now, by membership and register. */
    data class Verified(val toSend: List<Pair<String, String>>, val endedRoles: List<UnsentWork>)

    suspend fun unsentMarks(accountKey: String): Int = store.allMarks().count { it.accountKey == accountKey } +
        store.allNotes().count { it.accountKey == accountKey } // 040 behaviour notes: a note is unsent work too

    /** Of those, marks of registers sent elsewhere that differ from the school's: they cannot be sent any more (004 FR-030). */
    suspend fun differingMarks(accountKey: String): Int {
        val superseded = store.allBatches().filter { it.state == BatchState.SUPERSEDED }.mapTo(mutableSetOf()) { it.batchId }
        return store.allMarks().count { it.accountKey == accountKey && it.batchId in superseded }
    }

    /**
     * The school verified [accountKey] holding [membershipIds]: drops rosters of other accounts,
     * of ended roles and past their limit (keeping unsent marks), re-queues marks an expired
     * sign-in held back, and lists what may be sent and what waits for a discard.
     */
    suspend fun onVerified(accountKey: String, membershipIds: Set<String>): Verified = store.transaction {
        val now = nowMs()
        val marks = store.allMarks()
        val batches = store.allBatches()
        val notes = store.allNotes() // 040 behaviour notes
        fun unsent(r: LocalRegisterEntity) =
            marks.any { it.accountKey == r.accountKey && it.membershipId == r.membershipId && it.sessionId == r.sessionId } ||
                batches.any { it.accountKey == r.accountKey && it.membershipId == r.membershipId && it.sessionId == r.sessionId } ||
                notes.any { it.accountKey == r.accountKey && it.membershipId == r.membershipId && it.sessionId == r.sessionId }

        val gone = mutableListOf<LocalRegisterEntity>()
        for (r in store.allRegisters()) {
            val shown = r.accountKey == accountKey && r.membershipId in membershipIds && r.usableUntilMs > now
            if (shown) continue
            when {
                !unsent(r) -> gone += r
                r.viewJson != null || r.itemJson != null -> store.putRegister(r.copy(viewJson = null, itemJson = null, usableUntilMs = 0))
            }
        }
        store.deleteRegisters(gone)

        val known = batches.mapTo(mutableSetOf()) { it.batchId }
        // A mark whose batch is gone was never acknowledged with it: it waits again.
        store.putMarks(marks.filter { it.batchId != null && it.batchId !in known }.map { it.copy(batchId = null) })
        batches
            .filter { it.accountKey == accountKey && it.membershipId in membershipIds && it.state == BatchState.NEEDS_SIGN_IN }
            .forEach { store.putBatch(it.copy(state = BatchState.QUEUED, attempts = 0)) }
        // 040 behaviour notes: notes an expired sign-in held back wait again too.
        store.allNotes()
            .filter { it.accountKey == accountKey && it.membershipId in membershipIds && it.state == BatchState.NEEDS_SIGN_IN }
            .forEach { store.putNote(it.copy(state = BatchState.QUEUED, attempts = 0)) }

        Verified(queued(accountKey, membershipIds), endedRoles(accountKey, membershipIds))
    }

    /**
     * Registers of the account's current roles with something to send: queued batches, or marks
     * still waiting for a batch (taps made before a restart). Sent when the app is verified or
     * comes to the foreground, so nothing waits on the phone for a submission.
     */
    suspend fun queued(accountKey: String, membershipIds: Set<String>): List<Pair<String, String>> {
        val batches = store.allBatches()
            .filter { it.accountKey == accountKey && it.membershipId in membershipIds && it.state == BatchState.QUEUED }
            .map { it.membershipId to it.sessionId }
        val waiting = store.allMarks()
            .filter { it.accountKey == accountKey && it.membershipId in membershipIds && it.batchId == null }
            .map { it.membershipId to it.sessionId }
        // 040 behaviour notes: a register whose marks are sent may still have notes to send.
        val notes = store.allNotes()
            .filter { it.accountKey == accountKey && it.membershipId in membershipIds && it.state == BatchState.QUEUED }
            .map { it.membershipId to it.sessionId }
        return (batches + waiting + notes).distinct()
    }

    /** Whether the version 1 quarantine holds anything (015 FR-031); never its content. */
    suspend fun hasLegacyUnsent(): Boolean = store.hasLegacyUnsent()

    /** Unsent marks of [accountKey] under memberships it no longer holds, per register. */
    suspend fun endedRoles(accountKey: String, membershipIds: Set<String>): List<UnsentWork> {
        val registers = store.allRegisters().filter { it.accountKey == accountKey }
            .associateBy { it.membershipId to it.sessionId }
        // 040 behaviour notes: notes of an ended role wait for the same decision as its marks.
        val keys = store.allMarks().filter { it.accountKey == accountKey && it.membershipId !in membershipIds }
            .map { it.membershipId to it.sessionId } +
            store.allNotes().filter { it.accountKey == accountKey && it.membershipId !in membershipIds }
                .map { it.membershipId to it.sessionId }
        return keys
            .groupingBy { it }.eachCount()
            .map { (key, count) ->
                val r = registers[key]
                UnsentWork(key.first, key.second, r?.groupLabel.orEmpty(), r?.sessionDate.orEmpty(), count)
            }
            .sortedWith(compareBy({ it.sessionDate }, { it.groupLabel }))
    }

    /** Explicit sign-out (after confirmation): nothing of the account stays on the phone. */
    suspend fun deleteAccount(accountKey: String) = deleteWhere { a, _ -> a == accountKey }

    /** The person confirmed deleting what an ended role left on the phone. */
    suspend fun deleteMembership(accountKey: String, membershipId: String) =
        deleteWhere { a, m -> a == accountKey && m == membershipId }

    private suspend fun deleteWhere(match: (accountKey: String, membershipId: String) -> Boolean) {
        store.transaction {
            store.allBatches().filter { match(it.accountKey, it.membershipId) }.forEach { store.deleteBatch(it.batchId) }
            store.deleteMarks(store.allMarks().filter { match(it.accountKey, it.membershipId) })
            store.deleteRegisters(store.allRegisters().filter { match(it.accountKey, it.membershipId) })
            // 040 behaviour notes: note text about minors never outlives the account or role on the phone.
            store.allNotes().filter { match(it.accountKey, it.membershipId) }.forEach { store.deleteNote(it.clientNoteId) }
        }
    }
}
