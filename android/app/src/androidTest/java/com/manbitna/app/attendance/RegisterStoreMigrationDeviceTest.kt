package com.manbitna.app.attendance

import android.database.sqlite.SQLiteDatabase
import androidx.room.Room
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.attendance.local.MIGRATION_1_3
import com.manbitna.app.attendance.local.MIGRATION_2_3
import com.manbitna.app.attendance.local.MIGRATION_3_4
import com.manbitna.app.attendance.local.MIGRATION_4_5
import com.manbitna.app.attendance.local.RegisterDatabase
import com.manbitna.app.attendance.sync.RoomRegisterStore
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.auth.OfflineScope
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.lang.reflect.Proxy

/**
 * 015 FR-031 on the device's SQLite: upgrading a version 1 register store keeps every version 1
 * mark and sealed batch unchanged in the quarantine (a submission without ops and a body that is
 * not JSON included), drops the cached roster with pupil names, and gives nothing to any owner to
 * show or send. Deterministic: fictional rows, no network, no WorkManager.
 */
@RunWith(AndroidJUnit4::class)
class RegisterStoreMigrationDeviceTest {
    private val ctx = InstrumentationRegistry.getInstrumentation().targetContext
    private val name = "test-register-migration.db"

    private val batches = listOf(
        Triple("b-ops", "{\"batch_id\":\"b-ops\",\"ops\":[{\"op_id\":\"op-3\",\"student_id\":\"p-3\",\"mark\":\"late\",\"marked_at\":\"2026-11-01T08:03:00Z\"}]}", false),
        Triple("b-submit-only", "{\"batch_id\":\"b-submit-only\",\"ops\":[],\"submit\":{\"submitted_at\":\"2026-11-01T08:04:00Z\",\"student_ids\":[\"p-1\",\"p-2\"]}}", true),
        Triple("b-unknown", "not json {", false),
    )

    @Before
    fun clean() {
        ctx.deleteDatabase(name)
    }

    @After
    fun tidy() {
        ctx.deleteDatabase(name)
    }

    private fun writeVersion1() {
        val file = ctx.getDatabasePath(name).apply { parentFile?.mkdirs() }
        SQLiteDatabase.openOrCreateDatabase(file, null).use { db ->
            db.execSQL(
                "CREATE TABLE IF NOT EXISTS `local_register` (`sessionId` TEXT NOT NULL, `membershipId` TEXT NOT NULL, `scope` TEXT NOT NULL, " +
                    "`groupLabel` TEXT NOT NULL, `sessionDate` TEXT NOT NULL, `startTime` TEXT NOT NULL, `endTime` TEXT NOT NULL, `status` TEXT NOT NULL, " +
                    "`revision` INTEGER NOT NULL, `rosterJson` TEXT NOT NULL, `fetchedAtMs` INTEGER NOT NULL, PRIMARY KEY(`sessionId`))",
            )
            db.execSQL(
                "CREATE TABLE IF NOT EXISTS `local_mark` (`sessionId` TEXT NOT NULL, `studentId` TEXT NOT NULL, `mark` TEXT, `markedAtIso` TEXT NOT NULL, " +
                    "`opId` TEXT NOT NULL, `dirty` INTEGER NOT NULL, PRIMARY KEY(`sessionId`, `studentId`))",
            )
            db.execSQL(
                "CREATE TABLE IF NOT EXISTS `outbox_batch` (`batchId` TEXT NOT NULL, `sessionId` TEXT NOT NULL, `kind` TEXT NOT NULL, " +
                    "`sealedBodyJson` TEXT NOT NULL, `isSubmit` INTEGER NOT NULL, `createdAtMs` INTEGER NOT NULL, `attempts` INTEGER NOT NULL, " +
                    "`state` TEXT NOT NULL, PRIMARY KEY(`batchId`))",
            )
            db.execSQL(
                "INSERT INTO local_register VALUES ('s-1','m-old','session','الأولى أ','2026-11-01','08:00','09:00','in_progress',1," +
                    "'[{\"student_id\":\"p-1\",\"name\":\"أمين بن صالح\"}]',0)",
            )
            db.execSQL("INSERT INTO local_mark VALUES ('s-1','p-1','absent','2026-11-01T08:01:00Z','op-1',1)")
            db.execSQL("INSERT INTO local_mark VALUES ('s-1','p-2','present','2026-11-01T08:02:00Z','op-2',0)")
            batches.forEachIndexed { i, (id, body, submit) ->
                db.execSQL(
                    "INSERT INTO outbox_batch VALUES (?, 's-1', 'marks', ?, ?, ?, 0, 'saved_local')",
                    arrayOf<Any>(id, body, if (submit) 1 else 0, i + 1),
                )
            }
            db.version = 1
        }
    }

    @Test
    fun versionOneWorkIsQuarantinedUnchangedAndNeverReplayed() = runBlocking {
        writeVersion1()
        val db = Room.databaseBuilder(ctx, RegisterDatabase::class.java, name).addMigrations(MIGRATION_1_3, MIGRATION_2_3, MIGRATION_3_4, MIGRATION_4_5).build()
        val store = RoomRegisterStore(db)
        assertTrue(store.hasLegacyUnsent())
        val dao = db.registerDao()
        assertTrue(dao.allRegisters().isEmpty() && dao.allMarks().isEmpty() && dao.allBatches().isEmpty())

        val sqlite = db.openHelper.readableDatabase
        val kept = sqlite.query("SELECT batchId, sealedBodyJson, isSubmit FROM legacy_v1_batch ORDER BY createdAtMs").use { c ->
            buildList { while (c.moveToNext()) add(Triple(c.getString(0), c.getString(1), c.getInt(2) == 1)) }
        }
        assertEquals("every sealed body kept byte for byte", batches, kept)
        assertEquals(2, sqlite.query("SELECT COUNT(*) FROM legacy_v1_mark").use { it.moveToFirst(); it.getInt(0) })
        assertEquals("no cached pupil names", 0, sqlite.query("SELECT COUNT(*) FROM local_register").use { it.moveToFirst(); it.getInt(0) })

        val never = Proxy.newProxyInstance(AttendanceApi::class.java.classLoader, arrayOf(AttendanceApi::class.java)) { _, method, _ ->
            throw AssertionError("quarantined data reached the API: ${method.name}")
        } as AttendanceApi
        for (scope in listOf(
            OfflineScope("acct-a", "school-sidr", "m-a-teacher", "teacher"),
            OfflineScope("acct-b", "school-sidr", "m-old", "teacher"),
        )) {
            val engine = SyncEngine(store, never, scope)
            assertEquals(SyncIndicatorState.SENT, engine.flush("s-1").indicator)
            assertTrue(engine.pendingMarks("s-1").isEmpty())
            assertNull(engine.cachedView("s-1"))
        }
        db.close()
    }
}
