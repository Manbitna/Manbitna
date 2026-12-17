package com.manbitna.app.obs

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

/** 032 FR-017: the demo never reports, and an empty DSN means no telemetry at all. */
class DemoTelemetryTest {
    @Test
    fun emptyDsnResolvesToNoTelemetryAndNeverBuilds() {
        assertSame(NoTelemetry, telemetryFor("") { error("must not build") })
        assertSame(NoTelemetry, telemetryFor("  ") { error("must not build") })
    }

    @Test
    fun demoBuildTypeFixesTheDsnToEmptyWhateverTheProperty() {
        val script = File("build.gradle.kts").readText()
        val demo = script.substringAfter("create(\"demo\")").substringBefore("for (edition")
        assertEquals(true, demo.contains("buildConfigField(\"String\", \"SENTRY_DSN\", \"\\\"\\\"\")"))
        assertEquals(false, demo.contains("sentryDsn()"))
        // the property-driven value is only wired into debug and release
        assertEquals(true, script.substringAfter("for (edition").contains("sentryDsn()"))
    }

    @Test
    fun releaseStringHasVersionAndBuild() {
        assertEquals("com.manbitna.app@0.1.0+7", releaseString("0.1.0", 7))
    }
}
