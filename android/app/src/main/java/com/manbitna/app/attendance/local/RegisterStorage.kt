package com.manbitna.app.attendance.local

import android.content.Context
import androidx.room.Room

/** The one on-device register store (004 research R3), opened on first use. */
object RegisterStorage {
    @Volatile
    private var instance: RegisterDatabase? = null

    fun database(context: Context): RegisterDatabase = instance ?: synchronized(this) {
        instance ?: Room.databaseBuilder(context.applicationContext, RegisterDatabase::class.java, "registers.db")
            .build()
            .also { instance = it }
    }
}
