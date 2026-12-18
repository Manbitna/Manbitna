package com.manbitna.app.obs

/** Debug-only, so a debug build run with the staging DSN can prove SC-002 (T031). Not in release or demo. */
object TestReports {
    fun crash(): Nothing = throw IllegalStateException("manbitna test crash")

    fun error() = Obs.telemetry.captureError(IllegalStateException("manbitna test error"))
}
