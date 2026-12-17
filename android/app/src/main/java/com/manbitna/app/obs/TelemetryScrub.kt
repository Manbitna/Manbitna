package com.manbitna.app.obs

import io.sentry.Breadcrumb
import io.sentry.SentryEvent

/** The phone-side scrubber (data-model "Scrubber lists"): anything not listed here never leaves the phone. */
object TelemetryScrub {
    val breadcrumbCategories = setOf("screen", "action", "api")
    val breadcrumbDataKeys = setOf("screen", "action", "route", "status")
    val tagKeys = setOf("school", "role", "request_id", "client_request_id")
    private val contextKeys = setOf("device", "os", "app", "runtime")

    fun breadcrumb(source: Breadcrumb): Breadcrumb? {
        val category = source.category ?: return null
        if (category !in breadcrumbCategories) return null
        return Breadcrumb(source.timestamp).also { out ->
            out.category = category
            out.level = source.level
            source.data.forEach { (key, value) -> if (key in breadcrumbDataKeys) out.setData(key, value) }
        }
    }

    fun event(event: SentryEvent): SentryEvent {
        event.user = null
        event.request = null
        event.message = null
        event.serverName = null
        event.transaction = null
        event.setExtras(null)
        event.exceptions?.forEach { it.value = null }
        event.breadcrumbs = event.breadcrumbs?.mapNotNull(::breadcrumb)
        event.tags = event.tags?.filterKeys { it in tagKeys }
        event.contexts.keys().toList().filterNot { it in contextKeys }.forEach { event.contexts.remove(it) }
        event.contexts.device?.let { it.name = null; it.id = null }
        return event
    }
}
