package com.manbitna.app.obs

import android.content.Context

/** App-side crash and error reporting (032 FR-011..FR-017). Nothing here may carry free text or a person id. */
interface Telemetry {
    /** [category] is one of `screen`, `action`, `api`; [data] keys outside the scrubber's list are dropped. */
    fun breadcrumb(category: String, data: Map<String, String> = emptyMap())
    fun captureError(error: Throwable, requestId: String? = null, clientRequestId: String? = null)
    fun setScope(school: String, role: String)
    fun clearScope()
}

object NoTelemetry : Telemetry {
    override fun breadcrumb(category: String, data: Map<String, String>) = Unit
    override fun captureError(error: Throwable, requestId: String?, clientRequestId: String?) = Unit
    override fun setScope(school: String, role: String) = Unit
    override fun clearScope() = Unit
}

fun Telemetry.screen(name: String) = breadcrumb("screen", mapOf("screen" to name))
fun Telemetry.action(name: String) = breadcrumb("action", mapOf("action" to name))

/** `com.manbitna.app@<version>+<build>` (FR-015). */
fun releaseString(versionName: String, versionCode: Int) = "com.manbitna.app@$versionName+$versionCode"

/** A build without a DSN (every demo build, and any build nobody gave one) reports nothing. */
fun telemetryFor(dsn: String, build: () -> Telemetry): Telemetry = if (dsn.isBlank()) NoTelemetry else build()

object Obs {
    @Volatile
    var telemetry: Telemetry = NoTelemetry

    fun start(context: Context, dsn: String, versionName: String, versionCode: Int) {
        telemetry = telemetryFor(dsn) { SentryTelemetry(context, dsn, releaseString(versionName, versionCode)) }
    }
}

/** A 5xx answer, reported as handled. 4xx are refusals the person sees, not faults. */
class ApiServerError : RuntimeException()

val apiObserver = com.manbitna.api.ApiObserver { route, status, requestId, clientRequestId ->
    Obs.telemetry.breadcrumb("api", mapOf("route" to route, "status" to status.toString()))
    if (status >= 500) Obs.telemetry.captureError(ApiServerError(), requestId, clientRequestId)
}
