package com.manbitna.app.attendance.local

import androidx.room.Dao
import androidx.room.Database
import androidx.room.Entity
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.PrimaryKey
import androidx.room.Query
import androidx.room.RoomDatabase
import androidx.room.Transaction

/** Cached roster metadata for one session (names & marks only; no contact/DOB data; research R4). */
@Entity(tableName = "local_register")
data class LocalRegisterEntity(
    @PrimaryKey val sessionId: String,
    val membershipId: String,
    val scope: String,
    val groupLabel: String,
    val sessionDate: String,
    val startTime: String,
    val endTime: String,
    val status: String,
    val revision: Int,
    val rosterJson: String,
    val fetchedAtMs: Long,
)

/** Per-pupil draft mark cached locally on the phone. */
@Entity(tableName = "local_mark", primaryKeys = ["sessionId", "studentId"])
data class LocalMarkEntity(
    val sessionId: String,
    val studentId: String,
    val mark: String?,
    val markedAtIso: String,
    val opId: String,
    val dirty: Boolean,
)

/** Sealed batch waiting to reach the server (never mutated once sealed; research R3, R4). */
@Entity(tableName = "outbox_batch")
data class OutboxBatchEntity(
    @PrimaryKey val batchId: String,
    val sessionId: String,
    val kind: String,
    val sealedBodyJson: String,
    val isSubmit: Boolean,
    val createdAtMs: Long,
    val attempts: Int,
    val state: String, // saved_local | sending | failed | needs_sign_in | needs_discard_confirm
)

@Dao
interface RegisterDao {
    @Query("SELECT * FROM local_register WHERE sessionId = :sessionId")
    suspend fun getRegister(sessionId: String): LocalRegisterEntity?

    @Query("SELECT * FROM local_register WHERE membershipId = :membershipId ORDER BY sessionDate, startTime")
    suspend fun listRegisters(membershipId: String): List<LocalRegisterEntity>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertRegister(entity: LocalRegisterEntity)

    @Query("SELECT * FROM local_mark WHERE sessionId = :sessionId")
    suspend fun getMarks(sessionId: String): List<LocalMarkEntity>

    @Query("SELECT * FROM local_mark WHERE sessionId = :sessionId AND dirty = 1")
    suspend fun getDirtyMarks(sessionId: String): List<LocalMarkEntity>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertMarks(marks: List<LocalMarkEntity>)

    @Query("UPDATE local_mark SET dirty = 0 WHERE sessionId = :sessionId AND studentId IN (:studentIds)")
    suspend fun clearDirty(sessionId: String, studentIds: List<String>)

    @Query("SELECT * FROM outbox_batch WHERE sessionId = :sessionId ORDER BY createdAtMs ASC")
    suspend fun getBatches(sessionId: String): List<OutboxBatchEntity>

    @Query("SELECT * FROM outbox_batch ORDER BY createdAtMs ASC")
    suspend fun getAllBatches(): List<OutboxBatchEntity>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertBatch(batch: OutboxBatchEntity)

    @Query("DELETE FROM outbox_batch WHERE batchId = :batchId")
    suspend fun deleteBatch(batchId: String)

    @Query("DELETE FROM local_register WHERE fetchedAtMs < :cutoffMs AND sessionId NOT IN (SELECT DISTINCT sessionId FROM outbox_batch)")
    suspend fun purgeExpiredRostersWithoutUnsent(cutoffMs: Long): Int

    @Query("DELETE FROM local_mark WHERE sessionId NOT IN (SELECT sessionId FROM local_register) AND sessionId NOT IN (SELECT DISTINCT sessionId FROM outbox_batch)")
    suspend fun purgeOrphanMarks()

    @Query("DELETE FROM local_register")
    suspend fun deleteAllRegisters()

    @Query("DELETE FROM local_mark")
    suspend fun deleteAllMarks()

    @Query("DELETE FROM outbox_batch")
    suspend fun deleteAllBatches()

    @Transaction
    suspend fun markAndPersist(marks: List<LocalMarkEntity>) {
        upsertMarks(marks)
    }

    @Transaction
    suspend fun sealBatchTransaction(batch: OutboxBatchEntity, studentIds: List<String>) {
        upsertBatch(batch)
        if (studentIds.isNotEmpty()) clearDirty(batch.sessionId, studentIds)
    }

    @Transaction
    suspend fun purgeExpired(cutoffMs: Long): Int {
        val removed = purgeExpiredRostersWithoutUnsent(cutoffMs)
        purgeOrphanMarks()
        return removed
    }

    @Transaction
    suspend fun purgeOnSignOut() {
        deleteAllBatches()
        deleteAllMarks()
        deleteAllRegisters()
    }
}

@Database(
    entities = [LocalRegisterEntity::class, LocalMarkEntity::class, OutboxBatchEntity::class],
    version = 1,
    exportSchema = false,
)
abstract class RegisterDatabase : RoomDatabase() {
    abstract fun registerDao(): RegisterDao
}
