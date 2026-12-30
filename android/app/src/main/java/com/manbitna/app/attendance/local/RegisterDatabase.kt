package com.manbitna.app.attendance.local

import androidx.room.Dao
import androidx.room.Database
import androidx.room.Delete
import androidx.room.Entity
import androidx.room.Index
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.PrimaryKey
import androidx.room.Query
import androidx.room.RoomDatabase

/*
 * The on-phone register store (004 R4), scoped by owner since 015 (FR-031): every row carries the
 * account key, school and membership it belongs to, and every read names all three. A row is
 * never read under another account, school or role.
 */

/** One register cached for one owner: names and marks only, no contact data (004 R4). */
@Entity(tableName = "local_register", primaryKeys = ["accountKey", "membershipId", "sessionId"])
data class LocalRegisterEntity(
    val accountKey: String,
    val schoolId: String,
    val membershipId: String,
    val sessionId: String,
    val groupLabel: String,
    val sessionDate: String,
    val startTime: String,
    /** The "my registers" row; null when only the register itself was fetched. */
    val itemJson: String?,
    /** The register with its roster (names, marks); null when not fetched or no longer allowed. */
    val viewJson: String?,
    val fetchedAtMs: Long,
    /** Not shown after this instant: 72 h after fetching, and never past the correction window. */
    val usableUntilMs: Long,
    /** The register's status in the school's last acknowledgment of this phone's marks (015 FR-024). */
    val schoolStatus: String? = null,
    /** The school's `received_at` for that acknowledgment. */
    val receivedAtIso: String? = null,
    /** Changes the school refused that the person has not dealt with yet: they stop a submission (004 FR-026). */
    val conflictsJson: String? = null,
)

/**
 * A mark this phone holds that the school has not acknowledged. [batchId] is null while the mark
 * waits for the next batch and names the sealed batch carrying it afterwards. The row is deleted
 * only when the school acknowledges that batch, or after the owner confirms a discard.
 */
@Entity(tableName = "local_mark", primaryKeys = ["accountKey", "membershipId", "sessionId", "studentId"])
data class LocalMarkEntity(
    val accountKey: String,
    val schoolId: String,
    val membershipId: String,
    val sessionId: String,
    val studentId: String,
    val mark: String?,
    val markedAtIso: String,
    val opId: String,
    val batchId: String?,
    /** The mark this tap replaces, null when the pupil was unmarked (004 FR-026). */
    val fromMark: String? = null,
)

/** A sealed batch (004 R3): its body never changes once sealed; retries resend it as is. */
@Entity(tableName = "outbox_batch", indices = [Index(value = ["accountKey", "membershipId", "sessionId"])])
data class OutboxBatchEntity(
    @PrimaryKey val batchId: String,
    val accountKey: String,
    val schoolId: String,
    val membershipId: String,
    val sessionId: String,
    val sealedBodyJson: String,
    val isSubmit: Boolean,
    val createdAtMs: Long,
    val attempts: Int,
    /** One of [BatchState]. */
    val state: String,
    /** The school's problem code for a refused batch. */
    val problemCode: String? = null,
)

/*
 * The quarantine of store version 1 (015 FR-031). Version 1 rows have no account, school or
 * membership, so they can be neither shown nor sent safely. They are kept exactly as version 1
 * stored them (sealed bodies byte for byte, whatever they contain), outside every read, merge
 * and send path: the app only asks whether the quarantine is empty. Kept until the school
 * decides on retention. Version 1's cached rosters (pupil names) are not kept.
 */

/** A version 1 `local_mark` row, unchanged. */
@Entity(tableName = "legacy_v1_mark", primaryKeys = ["sessionId", "studentId"])
data class LegacyV1MarkEntity(
    val sessionId: String,
    val studentId: String,
    val mark: String?,
    val markedAtIso: String,
    val opId: String,
    val dirty: Boolean,
)

/** A version 1 `outbox_batch` row, unchanged; [sealedBodyJson] is opaque and never parsed. */
@Entity(tableName = "legacy_v1_batch")
data class LegacyV1BatchEntity(
    @PrimaryKey val batchId: String,
    val sessionId: String,
    val kind: String,
    val sealedBodyJson: String,
    val isSubmit: Boolean,
    val createdAtMs: Long,
    val attempts: Int,
    val state: String,
)

/** States of a sealed batch. Only [QUEUED] is sent by the background job. */
object BatchState {
    /** Waiting to reach the school; retried with back-off. */
    const val QUEUED = "queued"

    /** The sign-in expired (401): sent again after the same account signs in. */
    const val NEEDS_SIGN_IN = "needs_sign_in"

    /** Refused for good (403, cancelled session, closed window): kept until the owner discards it. */
    const val BLOCKED = "blocked"

    /** Someone else submitted the register first (409): the marks become proposed corrections. */
    const val SUPERSEDED = "superseded"
}

@Dao
interface RegisterDao {
    @Query("SELECT * FROM local_register WHERE accountKey = :accountKey AND membershipId = :membershipId AND sessionId = :sessionId")
    suspend fun register(accountKey: String, membershipId: String, sessionId: String): LocalRegisterEntity?

    @Query("SELECT * FROM local_register WHERE accountKey = :accountKey AND membershipId = :membershipId ORDER BY sessionDate, startTime")
    suspend fun registers(accountKey: String, membershipId: String): List<LocalRegisterEntity>

    @Query("SELECT * FROM local_mark WHERE accountKey = :accountKey AND membershipId = :membershipId AND sessionId = :sessionId")
    suspend fun marks(accountKey: String, membershipId: String, sessionId: String): List<LocalMarkEntity>

    @Query("SELECT * FROM outbox_batch WHERE accountKey = :accountKey AND membershipId = :membershipId AND sessionId = :sessionId ORDER BY createdAtMs, batchId")
    suspend fun batches(accountKey: String, membershipId: String, sessionId: String): List<OutboxBatchEntity>

    @Query("SELECT * FROM local_register")
    suspend fun allRegisters(): List<LocalRegisterEntity>

    @Query("SELECT * FROM local_mark")
    suspend fun allMarks(): List<LocalMarkEntity>

    @Query("SELECT * FROM outbox_batch ORDER BY createdAtMs, batchId")
    suspend fun allBatches(): List<OutboxBatchEntity>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun putRegister(entity: LocalRegisterEntity)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun putMarks(marks: List<LocalMarkEntity>)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun putBatch(batch: OutboxBatchEntity)

    @Delete
    suspend fun deleteRegisters(entities: List<LocalRegisterEntity>)

    @Delete
    suspend fun deleteMarks(marks: List<LocalMarkEntity>)

    @Query("DELETE FROM outbox_batch WHERE batchId = :batchId")
    suspend fun deleteBatch(batchId: String)

    @Query("DELETE FROM local_register")
    suspend fun deleteAllRegisters()

    @Query("DELETE FROM local_mark")
    suspend fun deleteAllMarks()

    @Query("DELETE FROM outbox_batch")
    suspend fun deleteAllBatches()

    /** Only whether the version 1 quarantine holds anything; its content is never read by the app. */
    @Query("SELECT EXISTS(SELECT 1 FROM legacy_v1_mark) OR EXISTS(SELECT 1 FROM legacy_v1_batch)")
    suspend fun hasLegacyUnsent(): Boolean
}

/**
 * Version 2 (015) adds the owner to every row; version 3 the school's last receipt and the
 * quarantine of version 1 work ([LegacyV1MarkEntity], [LegacyV1BatchEntity]; [MIGRATION_1_3]); version 4
 * the behaviour notes outbox (040); version 5 the mark each tap replaces and the refused changes (004 FR-026).
 */
@Database(
    entities = [
        LocalRegisterEntity::class,
        LocalMarkEntity::class,
        OutboxBatchEntity::class,
        LegacyV1MarkEntity::class,
        LegacyV1BatchEntity::class,
        // 040 behaviour notes: the notes outbox (version 4, [MIGRATION_3_4]).
        com.manbitna.app.behaviour.OutboxNoteEntity::class,
    ],
    version = 5,
    exportSchema = false,
)
abstract class RegisterDatabase : RoomDatabase() {
    abstract fun registerDao(): RegisterDao

    // 040 behaviour notes
    abstract fun behaviourNoteDao(): com.manbitna.app.behaviour.BehaviourNoteDao
}
