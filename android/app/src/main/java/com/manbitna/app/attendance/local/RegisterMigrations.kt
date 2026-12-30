package com.manbitna.app.attendance.local

import androidx.room.migration.Migration
import androidx.sqlite.db.SupportSQLiteDatabase

/*
 * Upgrades of the on-phone register store (015 FR-031). The CREATE statements are the ones Room
 * generates for version 3 (`RegisterDatabase_Impl.createAllTables`); keep them in step with the
 * entities, or opening an upgraded store fails Room's schema check.
 */

private const val CREATE_LOCAL_REGISTER =
    "CREATE TABLE IF NOT EXISTS `local_register` (`accountKey` TEXT NOT NULL, `schoolId` TEXT NOT NULL, " +
        "`membershipId` TEXT NOT NULL, `sessionId` TEXT NOT NULL, `groupLabel` TEXT NOT NULL, `sessionDate` TEXT NOT NULL, " +
        "`startTime` TEXT NOT NULL, `itemJson` TEXT, `viewJson` TEXT, `fetchedAtMs` INTEGER NOT NULL, " +
        "`usableUntilMs` INTEGER NOT NULL, `schoolStatus` TEXT, `receivedAtIso` TEXT, " +
        "PRIMARY KEY(`accountKey`, `membershipId`, `sessionId`))"

private const val CREATE_LOCAL_MARK =
    "CREATE TABLE IF NOT EXISTS `local_mark` (`accountKey` TEXT NOT NULL, `schoolId` TEXT NOT NULL, " +
        "`membershipId` TEXT NOT NULL, `sessionId` TEXT NOT NULL, `studentId` TEXT NOT NULL, `mark` TEXT, " +
        "`markedAtIso` TEXT NOT NULL, `opId` TEXT NOT NULL, `batchId` TEXT, " +
        "PRIMARY KEY(`accountKey`, `membershipId`, `sessionId`, `studentId`))"

private const val CREATE_OUTBOX_BATCH =
    "CREATE TABLE IF NOT EXISTS `outbox_batch` (`batchId` TEXT NOT NULL, `accountKey` TEXT NOT NULL, " +
        "`schoolId` TEXT NOT NULL, `membershipId` TEXT NOT NULL, `sessionId` TEXT NOT NULL, `sealedBodyJson` TEXT NOT NULL, " +
        "`isSubmit` INTEGER NOT NULL, `createdAtMs` INTEGER NOT NULL, `attempts` INTEGER NOT NULL, `state` TEXT NOT NULL, " +
        "`problemCode` TEXT, PRIMARY KEY(`batchId`))"

private const val CREATE_OUTBOX_INDEX =
    "CREATE INDEX IF NOT EXISTS `index_outbox_batch_accountKey_membershipId_sessionId` " +
        "ON `outbox_batch` (`accountKey`, `membershipId`, `sessionId`)"

private const val CREATE_LEGACY_V1_MARK =
    "CREATE TABLE IF NOT EXISTS `legacy_v1_mark` (`sessionId` TEXT NOT NULL, `studentId` TEXT NOT NULL, `mark` TEXT, " +
        "`markedAtIso` TEXT NOT NULL, `opId` TEXT NOT NULL, `dirty` INTEGER NOT NULL, PRIMARY KEY(`sessionId`, `studentId`))"

private const val CREATE_LEGACY_V1_BATCH =
    "CREATE TABLE IF NOT EXISTS `legacy_v1_batch` (`batchId` TEXT NOT NULL, `sessionId` TEXT NOT NULL, `kind` TEXT NOT NULL, " +
        "`sealedBodyJson` TEXT NOT NULL, `isSubmit` INTEGER NOT NULL, `createdAtMs` INTEGER NOT NULL, " +
        "`attempts` INTEGER NOT NULL, `state` TEXT NOT NULL, PRIMARY KEY(`batchId`))"

/** Version 2 → 3: the school's last receipt per register, and the (empty) version 1 quarantine. */
val MIGRATION_2_3: Migration = object : Migration(2, 3) {
    override fun migrate(db: SupportSQLiteDatabase) {
        db.execSQL("ALTER TABLE `local_register` ADD COLUMN `schoolStatus` TEXT")
        db.execSQL("ALTER TABLE `local_register` ADD COLUMN `receivedAtIso` TEXT")
        db.execSQL(CREATE_LEGACY_V1_MARK)
        db.execSQL(CREATE_LEGACY_V1_BATCH)
    }
}

/**
 * Version 1 → 3. Version 1 rows have no account, school or membership, so nothing in them can be
 * shown or sent safely, and the app cannot tell which of them the school already has. Every mark
 * row and every sealed batch is copied unchanged into the quarantine (bodies are not parsed: a
 * submission without ops or an unreadable body is kept the same); only the cached rosters (pupil
 * names) are dropped. The owned version 3 tables start empty, so nothing is replayed.
 */
val MIGRATION_1_3: Migration = object : Migration(1, 3) {
    override fun migrate(db: SupportSQLiteDatabase) {
        db.execSQL(CREATE_LEGACY_V1_MARK)
        db.execSQL(CREATE_LEGACY_V1_BATCH)
        if (tableExists(db, "local_mark")) {
            db.execSQL(
                "INSERT INTO `legacy_v1_mark` (`sessionId`, `studentId`, `mark`, `markedAtIso`, `opId`, `dirty`) " +
                    "SELECT `sessionId`, `studentId`, `mark`, `markedAtIso`, `opId`, `dirty` FROM `local_mark`",
            )
        }
        if (tableExists(db, "outbox_batch")) {
            db.execSQL(
                "INSERT INTO `legacy_v1_batch` (`batchId`, `sessionId`, `kind`, `sealedBodyJson`, `isSubmit`, `createdAtMs`, `attempts`, `state`) " +
                    "SELECT `batchId`, `sessionId`, `kind`, `sealedBodyJson`, `isSubmit`, `createdAtMs`, `attempts`, `state` FROM `outbox_batch`",
            )
        }
        db.execSQL("DROP TABLE IF EXISTS `local_register`")
        db.execSQL("DROP TABLE IF EXISTS `local_mark`")
        db.execSQL("DROP TABLE IF EXISTS `outbox_batch`")
        db.execSQL(CREATE_LOCAL_REGISTER)
        db.execSQL(CREATE_LOCAL_MARK)
        db.execSQL(CREATE_OUTBOX_BATCH)
        db.execSQL(CREATE_OUTBOX_INDEX)
    }
}

private fun tableExists(db: SupportSQLiteDatabase, name: String): Boolean =
    db.query("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?", arrayOf(name)).use { it.moveToFirst() }

// 040 behaviour notes: the notes outbox (version 4). Same text as Room's `createAllTables` for version 4.
internal const val CREATE_OUTBOX_BEHAVIOUR_NOTE =
    "CREATE TABLE IF NOT EXISTS `outbox_behaviour_note` (`clientNoteId` TEXT NOT NULL, `accountKey` TEXT NOT NULL, " +
        "`schoolId` TEXT NOT NULL, `membershipId` TEXT NOT NULL, `sessionId` TEXT NOT NULL, `studentId` TEXT NOT NULL, " +
        "`bodyJson` TEXT NOT NULL, `createdAtMs` INTEGER NOT NULL, `attempts` INTEGER NOT NULL, `state` TEXT NOT NULL, " +
        "`problemCode` TEXT, `problemTitle` TEXT, `problemStatus` INTEGER, PRIMARY KEY(`clientNoteId`))"

internal const val CREATE_OUTBOX_BEHAVIOUR_NOTE_INDEX =
    "CREATE INDEX IF NOT EXISTS `index_outbox_behaviour_note_accountKey_membershipId_sessionId` " +
        "ON `outbox_behaviour_note` (`accountKey`, `membershipId`, `sessionId`)"

/** Version 4 → 5 (004 FR-026): what each tap replaces, and refused changes; marks and batches stay as they are. */
val MIGRATION_4_5: Migration = object : Migration(4, 5) {
    override fun migrate(db: SupportSQLiteDatabase) {
        db.execSQL("ALTER TABLE `local_mark` ADD COLUMN `fromMark` TEXT")
        db.execSQL("ALTER TABLE `local_register` ADD COLUMN `conflictsJson` TEXT")
    }
}

/** Version 3 → 4 (040): adds the empty behaviour notes outbox; every mark and batch stays as it is. */
val MIGRATION_3_4: Migration = object : Migration(3, 4) {
    override fun migrate(db: SupportSQLiteDatabase) {
        db.execSQL(CREATE_OUTBOX_BEHAVIOUR_NOTE)
        db.execSQL(CREATE_OUTBOX_BEHAVIOUR_NOTE_INDEX)
    }
}
