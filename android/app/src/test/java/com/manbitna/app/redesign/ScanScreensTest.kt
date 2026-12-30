package com.manbitna.app.redesign

import androidx.compose.runtime.Composable
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.app.api.RecentScanDto
import com.manbitna.app.api.ScanTargetDto
import com.manbitna.app.checkin.CameraProblem
import com.manbitna.app.checkin.CheckInState
import com.manbitna.app.checkin.ScanContent
import com.manbitna.app.checkin.ScanContext
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test

/** 028 M05: the entrance and class scanners at 390 dp, Arabic, light. The camera slot is empty. Fictional data. */
class ScanScreensTest {
    @get:Rule
    val paparazzi = Paparazzi(deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false), maxPercentDifference = 1.5)

    private val phone = DeviceConfig.PIXEL_5.copy(
        locale = "ar", softButtons = false, screenWidth = 1170, screenHeight = 2532,
        density = ResourceDensity.XXHIGH, xdpi = 480, ydpi = 480,
    )

    private val recent = listOf(
        RecentScanDto("آدم منصور", "الفجر", "سلمى ناصر", "2026-12-15T16:02:00+01:00", null),
        RecentScanDto("مريم أمين", "الفجر", "سلمى ناصر", "2026-12-15T15:58:00+01:00", null),
    )

    private fun snap(name: String, content: @Composable () -> Unit) {
        paparazzi.unsafeUpdateConfig(phone)
        paparazzi.snapshot(name = name) { MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = MbAppearance.Light, reducedMotion = true) { content() } }
    }

    @Composable
    private fun Screen(entrance: Boolean, state: CheckInState, context: ScanContext? = null, problem: CameraProblem? = null) = ScanContent(
        entrance, context, state, recent, 12, problem, twoCameras = true, onBack = {}, onSwitchCamera = {}, onRetryCamera = {},
        onOpenSettings = {}, onManual = {},
        onChoose = {}, onDismiss = {}, onReconcile = {}, camera = {},
    )

    @Test fun entranceAccepted() = snap("scan_entrance_390_ar_light") {
        Screen(true, CheckInState.Answered("accepted", "آدم منصور", ScanTargetDto("s1", "الفجر", "قاعة 1", "a", "b")))
    }

    @Test fun classLateNoAlert() = snap("scan_class_late_390_ar_light") {
        Screen(
            false, CheckInState.Answered("not_on_roster", null),
            ScanContext("الفجر", "الثلاثاء 15 ديسمبر · 14:00–16:00", "قاعة 1", "انتهت الحصة عند 16:00. المسح ما زال يسجّل الحضور، لكن لن يُرسل تنبيه الوصول."),
        )
    }

    @Test fun cameraDeniedInAClass() = snap("scan_class_denied_390_ar_light") {
        Screen(false, CheckInState.Ready, ScanContext("الفجر", "الثلاثاء 15 ديسمبر · 14:00–16:00", "قاعة 1", null), problem = CameraProblem.Denied)
    }

    @Test fun cameraDenied() = snap("scan_denied_390_ar_light") { Screen(true, CheckInState.Ready, problem = CameraProblem.Denied) }
}
