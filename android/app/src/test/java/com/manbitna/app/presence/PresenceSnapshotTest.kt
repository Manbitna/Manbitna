package com.manbitna.app.presence

import androidx.compose.runtime.Composable
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import java.time.ZoneId
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test

/** 038 T072: compose, tracking and the guardian's detail at 390 dp, Arabic RTL, light. Fictional data. */
class PresenceSnapshotTest {
    @get:Rule
    val paparazzi = Paparazzi(deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false), maxPercentDifference = 1.5)

    private val phone = DeviceConfig.PIXEL_5.copy(
        locale = "ar", softButtons = false, screenWidth = 1170, screenHeight = 2532,
        density = ResourceDensity.XXHIGH, xdpi = 480, ydpi = 480,
    )
    private val zone = ZoneId.of("Africa/Algiers")
    private val api = FakePresenceApi()

    private fun snap(name: String, content: @Composable () -> Unit) {
        paparazzi.unsafeUpdateConfig(phone)
        paparazzi.snapshot(name = name) { MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = MbAppearance.Light, reducedMotion = true) { content() } }
    }

    @Test fun guardianScreen() = snap("presence_guardian_390_ar_light") {
        val vm = GuardianRequestViewModel(api, "r1").apply { eta = 30 }
        GuardianRequestContent(vm, guardianDetail(), zone, onReplyPrivately = null)
    }

    @Test fun composeScreen() = snap("presence_compose_390_ar_light") {
        val vm = OfficeComposeViewModel(api, "s1").apply { runBlocking { load() }; reason = "medicalEmergency" }
        OfficeComposeContent(vm, api.recipients, zone, onSent = {}, onOpenRequest = {})
    }

    @Test fun trackingScreen() = snap("presence_tracking_390_ar_light") {
        OfficeTrackingContent(OfficeTrackingViewModel(api, "r1"), officeDetail(), zone, onOpenGroup = {})
    }
}
