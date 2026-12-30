package com.manbitna.app.attendance

import android.app.Application
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.MarkOpDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.attendance.local.MIGRATION_1_3
import com.manbitna.app.attendance.local.MIGRATION_2_3
import com.manbitna.app.attendance.local.MIGRATION_3_4
import com.manbitna.app.attendance.local.MIGRATION_4_5
import com.manbitna.app.attendance.local.RegisterDatabase
import com.manbitna.app.attendance.local.encodeSyncRequest
import com.manbitna.app.attendance.sync.RoomRegisterStore
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.lang.reflect.Proxy

/** Store version 1 exactly as Room created it for the 004 entities. */
internal val V1_SCHEMA = listOf(
    "CREATE TABLE IF NOT EXISTS `local_register` (`sessionId` TEXT NOT NULL, `membershipId` TEXT NOT NULL, `scope` TEXT NOT NULL, " +
        "`groupLabel` TEXT NOT NULL, `sessionDate` TEXT NOT NULL, `startTime` TEXT NOT NULL, `endTime` TEXT NOT NULL, `status` TEXT NOT NULL, " +
        "`revision` INTEGER NOT NULL, `rosterJson` TEXT NOT NULL, `fetchedAtMs` INTEGER NOT NULL, PRIMARY KEY(`sessionId`))",
    "CREATE TABLE IF NOT EXISTS `local_mark` (`sessionId` TEXT NOT NULL, `studentId` TEXT NOT NULL, `mark` TEXT, `markedAtIso` TEXT NOT NULL, " +
        "`opId` TEXT NOT NULL, `dirty` INTEGER NOT NULL, PRIMARY KEY(`sessionId`, `studentId`))",
    "CREATE TABLE IF NOT EXISTS `outbox_batch` (`batchId` TEXT NOT NULL, `sessionId` TEXT NOT NULL, `kind` TEXT NOT NULL, " +
        "`sealedBodyJson` TEXT NOT NULL, `isSubmit` INTEGER NOT NULL, `createdAtMs` INTEGER NOT NULL, `attempts` INTEGER NOT NULL, " +
        "`state` TEXT NOT NULL, PRIMARY KEY(`batchId`))",
)

/** Fictional version 1 batches: ops, a submission without ops, and a body that is not JSON. */
internal val V1_BATCHES = listOf(
    Triple("b-ops", "{\"batch_id\":\"b-ops\",\"ops\":[{\"op_id\":\"op-3\",\"student_id\":\"p-3\",\"mark\":\"late\",\"marked_at\":\"2026-11-01T08:03:00Z\"}]}", false),
    Triple("b-submit-only", "{\"batch_id\":\"b-submit-only\",\"ops\":[],\"submit\":{\"submitted_at\":\"2026-11-01T08:04:00Z\",\"student_ids\":[\"p-1\",\"p-2\"]}}", true),
    Triple("b-unknown", "\u0000not json {", false),
)

internal fun writeVersion1(file: java.io.File) {
    file.parentFile?.mkdirs()
    SQLiteDatabase.openOrCreateDatabase(file, null).use { db ->
        V1_SCHEMA.forEach(db::execSQL)
        db.execSQL(
            "INSERT INTO local_register VALUES ('s-1','m-old','session','الأولى أ','2026-11-01','08:00','09:00','in_progress',1," +
                "'[{\"student_id\":\"p-1\",\"name\":\"أمين بن صالح\"}]',0)",
        )
        db.execSQL("INSERT INTO local_mark VALUES ('s-1','p-1','absent','2026-11-01T08:01:00Z','op-1',1)")
        db.execSQL("INSERT INTO local_mark VALUES ('s-1','p-2','present','2026-11-01T08:02:00Z','op-2',0)")
        V1_BATCHES.forEachIndexed { i, (id, body, submit) ->
            db.execSQL(
                "INSERT INTO outbox_batch VALUES (?, 's-1', 'marks', ?, ?, ?, 0, 'saved_local')",
                arrayOf<Any>(id, body, if (submit) 1 else 0, i + 1),
            )
        }
        db.version = 1
    }
}

/** An attendance client that fails the test if anything is ever sent. */
internal fun neverCalledApi(): AttendanceApi = Proxy.newProxyInstance(
    AttendanceApi::class.java.classLoader,
    arrayOf(AttendanceApi::class.java),
) { _, method, _ -> throw AssertionError("quarantined data reached the API: ${method.name}") } as AttendanceApi

/**
 * 015 FR-031 store upgrades on the real Room schema (JVM, Robolectric). Version 1 rows have no
 * owner: every mark and sealed batch is kept unchanged in the quarantine (a submission without
 * ops and an unreadable body too), the cached roster with pupil names is dropped, and nothing is
 * shown or sent. Version 2 rows keep their owner and are still delivered.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34])
class RegisterStoreMigrationTest {
    private val context: Context = ApplicationProvider.getApplicationContext()
    private val name = "registers-migration-test.db"

    @Before
    fun clean() {
        context.deleteDatabase(name)
    }

    @After
    fun tidy() {
        context.deleteDatabase(name)
    }

    private fun open() = Room.databaseBuilder(context, RegisterDatabase::class.java, name)
        .addMigrations(MIGRATION_1_3, MIGRATION_2_3, MIGRATION_3_4, MIGRATION_4_5)
        .build()

    @Test
    fun versionOneWorkIsQuarantinedUnchangedAndNeverReplayed() = runBlocking {
        writeVersion1(context.getDatabasePath(name))
        val db = open()
        val store = RoomRegisterStore(db)
        assertTrue(store.hasLegacyUnsent())
        val dao = db.registerDao()
        assertTrue("nothing of version 1 is owned", dao.allRegisters().isEmpty() && dao.allMarks().isEmpty() && dao.allBatches().isEmpty())

        val batches = db.openHelper.readableDatabase
            .query("SELECT batchId, sealedBodyJson, isSubmit FROM legacy_v1_batch ORDER BY createdAtMs").use { c ->
                buildList { while (c.moveToNext()) add(Triple(c.getString(0), c.getString(1), c.getInt(2) == 1)) }
            }
        assertEquals("every sealed body kept byte for byte", V1_BATCHES, batches)
        val marks = db.openHelper.readableDatabase
            .query("SELECT studentId, mark, opId, dirty FROM legacy_v1_mark ORDER BY studentId").use { c ->
                buildList { while (c.moveToNext()) add(listOf(c.getString(0), c.getString(1), c.getString(2), c.getInt(3).toString())) }
            }
        assertEquals(listOf(listOf("p-1", "absent", "op-1", "1"), listOf("p-2", "present", "op-2", "0")), marks)
        val names = db.openHelper.readableDatabase.query("SELECT COUNT(*) FROM local_register").use { it.moveToFirst(); it.getInt(0) }
        assertEquals("the cached roster with pupil names is gone", 0, names)

        for (scope in listOf(TEACHER_A, TEACHER_B)) {
            val engine = SyncEngine(store, neverCalledApi(), scope)
            assertEquals(SyncIndicatorState.SENT, engine.flush("s-1").indicator)
            assertTrue(engine.pendingMarks("s-1").isEmpty())
            assertNull(engine.cachedView("s-1"))
        }
        db.close()
    }

    @Test
    fun versionTwoWorkKeepsItsOwnerAndIsStillDelivered() = runBlocking {
        val file = context.getDatabasePath(name).apply { parentFile?.mkdirs() }
        val sealed = encodeSyncRequest(SyncRequestDto("b-2", null, listOf(MarkOpDto("op-9", "p-1", "absent", "2026-11-01T07:00:00Z"))))
        SQLiteDatabase.openOrCreateDatabase(file, null).use { db ->
            db.execSQL(
                "CREATE TABLE IF NOT EXISTS `local_register` (`accountKey` TEXT NOT NULL, `schoolId` TEXT NOT NULL, `membershipId` TEXT NOT NULL, " +
                    "`sessionId` TEXT NOT NULL, `groupLabel` TEXT NOT NULL, `sessionDate` TEXT NOT NULL, `startTime` TEXT NOT NULL, `itemJson` TEXT, " +
                    "`viewJson` TEXT, `fetchedAtMs` INTEGER NOT NULL, `usableUntilMs` INTEGER NOT NULL, PRIMARY KEY(`accountKey`, `membershipId`, `sessionId`))",
            )
            db.execSQL(
                "CREATE TABLE IF NOT EXISTS `local_mark` (`accountKey` TEXT NOT NULL, `schoolId` TEXT NOT NULL, `membershipId` TEXT NOT NULL, " +
                    "`sessionId` TEXT NOT NULL, `studentId` TEXT NOT NULL, `mark` TEXT, `markedAtIso` TEXT NOT NULL, `opId` TEXT NOT NULL, " +
                    "`batchId` TEXT, PRIMARY KEY(`accountKey`, `membershipId`, `sessionId`, `studentId`))",
            )
            db.execSQL(
                "CREATE TABLE IF NOT EXISTS `outbox_batch` (`batchId` TEXT NOT NULL, `accountKey` TEXT NOT NULL, `schoolId` TEXT NOT NULL, " +
                    "`membershipId` TEXT NOT NULL, `sessionId` TEXT NOT NULL, `sealedBodyJson` TEXT NOT NULL, `isSubmit` INTEGER NOT NULL, " +
                    "`createdAtMs` INTEGER NOT NULL, `attempts` INTEGER NOT NULL, `state` TEXT NOT NULL, `problemCode` TEXT, PRIMARY KEY(`batchId`))",
            )
            db.execSQL(
                "CREATE INDEX IF NOT EXISTS `index_outbox_batch_accountKey_membershipId_sessionId` ON `outbox_batch` (`accountKey`, `membershipId`, `sessionId`)",
            )
            db.execSQL("CREATE TABLE IF NOT EXISTS room_master_table (id INTEGER PRIMARY KEY,identity_hash TEXT)")
            db.execSQL("INSERT OR REPLACE INTO room_master_table (id,identity_hash) VALUES(42, '52c0de0138e6575b7f2cddeb736c1f09')")
            val a = TEACHER_A
            db.execSQL(
                "INSERT INTO local_mark VALUES (?, ?, ?, 's-1', 'p-1', 'absent', '2026-11-01T07:00:00Z', 'op-9', 'b-2')",
                arrayOf<Any>(a.accountKey, a.schoolId, a.membershipId),
            )
            db.execSQL(
                "INSERT INTO local_mark VALUES (?, ?, ?, 's-1', 'p-2', 'late', '2026-11-01T07:01:00Z', 'op-10', NULL)",
                arrayOf<Any>(a.accountKey, a.schoolId, a.membershipId),
            )
            db.execSQL(
                "INSERT INTO outbox_batch VALUES ('b-2', ?, ?, ?, 's-1', ?, 0, 1, 0, 'queued', NULL)",
                arrayOf<Any>(a.accountKey, a.schoolId, a.membershipId, sealed),
            )
            db.version = 2
        }
        val db = open()
        val store = RoomRegisterStore(db)
        assertFalse(store.hasLegacyUnsent())
        assertTrue("040: the notes outbox exists after 2 → 3 → 4, empty", store.allNotes().isEmpty())
        val school = FakeSchool(listOf("p-1", "p-2"))
        val engine = SyncEngine(store, school, TEACHER_A)
        assertEquals(mapOf("p-1" to "absent", "p-2" to "late"), engine.pendingMarks("s-1"))
        assertEquals(SyncIndicatorState.SENT, engine.flush("s-1").indicator)
        assertEquals("the sealed batch first, with its own op id", listOf("b-2"), school.arrivals.take(1).map { it.batchId })
        assertEquals(setOf("op-9", "op-10"), school.appliedOps.toSet())
        assertEquals(mapOf("p-1" to "absent", "p-2" to "late"), school.marks())
        db.close()
    }
}
