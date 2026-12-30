package com.manbitna.app.students.progress

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import androidx.compose.foundation.background
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test

/** The class sheet (029 FR-032, FR-036) in Arabic at 390 dp, and at 320 dp with 200% text. Fictional data. */
class RecordingScreensTest {
    @get:Rule
    val paparazzi = Paparazzi(deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false), maxPercentDifference = 1.5)

    private fun snap(name: String, widthDp: Int, fontScale: Float, appearance: MbAppearance = MbAppearance.Light, content: @Composable () -> Unit) {
        paparazzi.unsafeUpdateConfig(
            DeviceConfig.PIXEL_5.copy(
                locale = "ar", softButtons = false, screenWidth = widthDp * 3, screenHeight = 3000,
                density = ResourceDensity.XXHIGH, xdpi = 480, ydpi = 480,
            ),
        )
        paparazzi.snapshot(name = name) {
            val base = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(base.density, fontScale)) {
                MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = appearance, reducedMotion = true) {
                    Box(Modifier.fillMaxSize().background(LocalMbColors.current.bg), Alignment.TopCenter) { content() }
                }
            }
        }
    }

    private fun sheet(): Pair<FakeProgressApi, RecitationViewModel> {
        val api = FakeProgressApi()
        var made = 0
        val vm = RecitationViewModel(api, "g1") { "id-${++made}" }
        runBlocking {
            vm.load()
            vm.drafts.getValue("p1").mark = "17"
            vm.save("p1")
            vm.drafts.getValue("p2").mark = "14"
            api.offline = true
            vm.save("p2")
        }
        return api to vm
    }

    @Test fun classSheet() = sheet().let { (api, vm) -> snap("class_390", 390, 1f) { RecitationContent(vm, api, {}) } }

    @Test fun classSheetDark() = sheet().let { (api, vm) -> snap("class_390_dark", 390, 1f, MbAppearance.Dark) { RecitationContent(vm, api, {}) } }

    @Test fun classSheetSmallAndLarge() = sheet().let { (api, vm) -> snap("class_320_200pct", 320, 2f) { RecitationContent(vm, api, {}) } }
}
