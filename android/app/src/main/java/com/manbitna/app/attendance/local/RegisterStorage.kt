package com.manbitna.app.attendance.local

import android.content.Context
import androidx.room.Room

/** The one on-device register store (004 R3, R4), opened on first use. */
object RegisterStorage {
    @Volatile
    private var instance: RegisterDatabase? = null

    fun database(context: Context): RegisterDatabase = instance ?: synchronized(this) {
        instance ?: Room.databaseBuilder(context.applicationContext, RegisterDatabase::class.java, "registers.db")
            // Upgrades keep every unacknowledged mark: version 1 work without an owner goes to the
            // quarantine (015 FR-031); there is no destructive fallback.
            .addMigrations(MIGRATION_1_3, MIGRATION_2_3, MIGRATION_3_4) // 040 behaviour notes: 3 → 4
            .build()
            .also { instance = it }
    }
}
