package com.manbitna.app.attendance.local

import android.content.Context
import androidx.room.Room

/** The one on-device register store (004 R3, R4), opened on first use. */
object RegisterStorage {
    @Volatile
    private var instance: RegisterDatabase? = null

    fun database(context: Context): RegisterDatabase = instance ?: synchronized(this) {
        instance ?: Room.databaseBuilder(context.applicationContext, RegisterDatabase::class.java, "registers.db")
            // Version 1 rows have no owner (015 FR-031): they cannot be attributed to an account,
            // so they are neither shown nor sent; the upgrade drops them.
            .fallbackToDestructiveMigrationFrom(1)
            .build()
            .also { instance = it }
    }
}
