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
}

/**
 * Version 2 (015) adds the owner to every row. Version 1 rows carry no account or membership, so
 * they can be neither shown nor sent safely to anyone; [RegisterStorage] drops them on upgrade.
 */
@Database(
    entities = [LocalRegisterEntity::class, LocalMarkEntity::class, OutboxBatchEntity::class],
    version = 2,
    exportSchema = false,
)
abstract class RegisterDatabase : RoomDatabase() {
    abstract fun registerDao(): RegisterDao
}
