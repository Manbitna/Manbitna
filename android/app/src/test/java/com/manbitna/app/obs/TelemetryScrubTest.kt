package com.manbitna.app.obs

import io.sentry.Breadcrumb
import io.sentry.SentryEvent
import io.sentry.protocol.Message
import io.sentry.protocol.Request
import io.sentry.protocol.SentryException
import io.sentry.protocol.User
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** 032 FR-013, FR-017: a marker put into every free-text spot never survives the scrubber. */
class TelemetryScrubTest {
    private val marker = "MARKER-Amina-Benali-0555-01-02-03"

    private fun dirty(): SentryEvent = SentryEvent().apply {
        exceptions = listOf(SentryException().apply { type = "IllegalStateException"; value = "bad $marker" })
        message = Message().apply { formatted = marker }
        user = User().apply { id = "account-1"; email = "someone@example.test"; username = marker; ipAddress = marker; data = mapOf("name" to marker) }
        request = Request().apply { url = "https://example.test/students/$marker" }
        setExtra("note", marker)
        setTag("school", "sidr")
        setTag("role", "teacher")
        setTag("request_id", "req-1")
        setTag("note", marker)
        breadcrumbs = listOf(
            Breadcrumb().apply { category = "screen"; message = marker; setData("screen", "Home"); setData("name", marker) },
            Breadcrumb().apply { category = "api"; setData("route", "/m/:id/students"); setData("status", "500"); setData("url", marker) },
            Breadcrumb().apply { category = "http"; setData("url", marker) },
            Breadcrumb().apply { category = "ui.click"; message = marker },
        )
    }

    @Test
    fun noFieldOfTheReportKeepsTheMarker() {
        val out = TelemetryScrub.event(dirty())
        assertFalse(out.toString().contains(marker))
        assertEquals("account-1", out.user!!.id)
        assertEquals("someone@example.test", out.user!!.email)
        assertNull(out.user!!.username)
        assertNull(out.user!!.data)
        assertNull(out.request)
        assertNull(out.message)
        assertEquals("IllegalStateException", out.exceptions!!.single().type)
        assertNull(out.exceptions!!.single().value)
        val flat = buildString {
            out.tags?.forEach { append(it.key).append(it.value) }
            out.breadcrumbs?.forEach { append(it.message).append(it.data) }
            append(out.extras)
        }
        assertFalse(flat.contains(marker))
    }

    @Test
    fun keepsOnlyListedTagsAndBreadcrumbs() {
        val out = TelemetryScrub.event(dirty())
        assertEquals(mapOf("school" to "sidr", "role" to "teacher", "request_id" to "req-1"), out.tags)
        assertEquals(listOf("screen", "api"), out.breadcrumbs!!.map { it.category })
        assertEquals(mapOf<String, Any?>("route" to "/m/:id/students", "status" to "500"), out.breadcrumbs!![1].data)
        assertTrue(TelemetryScrub.breadcrumb(Breadcrumb().apply { category = "navigation" }) == null)
    }
}
