package com.manbitna.api

import java.util.concurrent.atomic.AtomicLong

/**
 * Counts the changes the app sent to the school that succeeded (028 FR-036): every HTTP client calls [record] once
 * per answer, and a kept screen loads again on return when the count moved since its last load.
 */
object DataRevision {
    private val count = AtomicLong()

    val value: Long get() = count.get()

    fun record(method: String, status: Int) {
        if (status in 200..299 && !method.equals("GET", ignoreCase = true) && !method.equals("HEAD", ignoreCase = true)) {
            count.incrementAndGet()
        }
    }
}
