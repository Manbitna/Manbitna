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

    @Test fun trackingWithoutAGuardian() = snap("presence_tracking_no_guardian_390_ar_light") {
        OfficeTrackingContent(
            OfficeTrackingViewModel(api, "r1", justSent = true), officeDetail().copy(recipients = emptyList(), counts = null, noGuardian = true),
            zone, onOpenGroup = {},
        )
    }

    @Test fun groupScreen() = snap("presence_group_390_ar_light") {
        GroupTrackingContent(
            PresenceGroup(
                "g1", "الأولى أ · 08:00", "مكتب الإدارة", PresenceCounts(1, 0, 0, 1, 0, 0, 1, 3, noGuardian = 1), "ردود الأولياء 1/3", null, emptyList(), canCall = true,
            ),
            api, com.manbitna.app.api.FakeAttendanceApi(), onOpenRequest = {},
            preview = org.json.JSONObject(
                """{"items":[{"requestId":"r1","studentName":"آدم منصور","firstGuardian":"لينا منصور","sinceLabel":"14 دقيقة","state":"noAnswer","stateLabel":"لا رد","answerLabel":null,"answered":false},
                {"requestId":"r2","studentName":"مريم أمين","firstGuardian":"زكرياء أمين","sinceLabel":"14 دقيقة","state":"coming","stateLabel":"قادم","answerLabel":"سيأتي","answered":true},
                {"requestId":"r3","studentId":"s3","studentName":"سارة بوزيد","firstGuardian":null,"sinceLabel":"14 دقيقة","state":"notReached","noGuardian":true,"stateLabel":"بلا وليّ أمر موثّق","answerLabel":null,"answered":false}],
                "views":[{"key":"noanswer","count":1},{"key":"coming","count":1},{"key":"all","count":3}],"total":3,"next_cursor":null}""",
            ),
        )
    }
}
