package com.manbitna.app.behaviour

import androidx.room.Dao
import androidx.room.Entity
import androidx.room.Index
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.PrimaryKey
import androidx.room.Query
import com.manbitna.app.api.ApiProblem

/**
 * A behaviour note written from a register and not yet acknowledged by the school (040 FR-003, research §6).
 * It lives in the register store under the same owner as the marks (015 FR-031) and is sent by the
 * register's sync after that register's marks. [bodyJson] is the sealed `NewNotes` body for one pupil:
 * it never changes, so a resend carries the same `clientNoteId` and the school keeps one note.
 * A refusal keeps the row with its reason ([state] `blocked`) until the teacher discards it.
 */
@Entity(tableName = "outbox_behaviour_note", indices = [Index(value = ["accountKey", "membershipId", "sessionId"])])
data class OutboxNoteEntity(
    @PrimaryKey val clientNoteId: String,
    val accountKey: String,
    val schoolId: String,
    val membershipId: String,
    val sessionId: String,
    val studentId: String,
    val bodyJson: String,
    val createdAtMs: Long,
    val attempts: Int,
    /** `queued`, `needs_sign_in` or `blocked` ([com.manbitna.app.attendance.local.BatchState]). */
    val state: String,
    val problemCode: String? = null,
    /** The school's localised title of the refusal, shown with the note. */
    val problemTitle: String? = null,
    val problemStatus: Int? = null,
)

@Dao
interface BehaviourNoteDao {
    @Query("SELECT * FROM outbox_behaviour_note WHERE accountKey = :accountKey AND membershipId = :membershipId AND sessionId = :sessionId ORDER BY createdAtMs, clientNoteId")
    suspend fun notes(accountKey: String, membershipId: String, sessionId: String): List<OutboxNoteEntity>

    @Query("SELECT * FROM outbox_behaviour_note ORDER BY createdAtMs, clientNoteId")
    suspend fun allNotes(): List<OutboxNoteEntity>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun putNote(note: OutboxNoteEntity)

    @Query("DELETE FROM outbox_behaviour_note WHERE clientNoteId = :clientNoteId")
    suspend fun deleteNote(clientNoteId: String)

    @Query("DELETE FROM outbox_behaviour_note")
    suspend fun deleteAllNotes()
}

/** What happened to a note the teacher just sent. */
sealed interface NoteDelivery {
    /** The school has it. */
    data object Sent : NoteDelivery

    /** Saved on this phone; it leaves with the register when the connection returns. */
    data object Queued : NoteDelivery

    /** The school refused what was written: the sheet stays open with the reason, nothing is kept. */
    data class Refused(val problem: ApiProblem) : NoteDelivery

    /** The school refused the note (assignment ended…): it stays on this phone with its reason. */
    data class Kept(val problem: ApiProblem) : NoteDelivery
}

/** The refusal stored with a kept note, as the problem the screens already word. */
fun OutboxNoteEntity.problem(): ApiProblem = ApiProblem(problemStatus ?: 0, problemCode ?: "", problemTitle.orEmpty())
