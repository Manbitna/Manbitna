package com.manbitna.app.showcase

import androidx.compose.runtime.Composable
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.ide.common.rendering.api.SessionParams
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test

/**
 * US2 Paparazzi visual regression suite across all component groups (009 T043, D6).
 * Covers the Waha style × {light, dark} × {sidr, layl, khuzama}; names are `<palette>_<style>_<mode>` (012 T051).
 */
class ComponentsTest {

    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false),
        renderingMode = SessionParams.RenderingMode.SHRINK,
        maxPercentDifference = 1.5,
    )

    private data class MatrixCombo(
        val name: String,
        val palette: String,
        val style: MbStyle,
        val appearance: MbAppearance,
    )

    // Both modes and the three boundary palettes (sidr, layl, khuzama); Daftar joins in M3.
    private val combos = listOf(
        MatrixCombo("sidr_waha_light", "sidr", MbStyle.Waha, MbAppearance.Light),
        MatrixCombo("layl_waha_dark", "layl", MbStyle.Waha, MbAppearance.Dark),
        MatrixCombo("khuzama_waha_light", "khuzama", MbStyle.Waha, MbAppearance.Light),
    )

    private fun snapshotGroup(group: String, content: @Composable () -> Unit) {
        combos.forEach { c ->
            paparazzi.snapshot(name = "${group}_${c.name}") {
                MbTheme(
                    paletteId = c.palette,
                    style = c.style,
                    appearance = c.appearance,
                    reducedMotion = true,
                ) {
                    content()
                }
            }
        }
    }

    @Test fun brand() = snapshotGroup("brand") { BrandShowcase() }
    @Test fun actions() = snapshotGroup("actions") { ActionsShowcase() }
    @Test fun inputs() = snapshotGroup("inputs") { InputsShowcase() }
    @Test fun choices() = snapshotGroup("choices") { ChoicesShowcase() }
    @Test fun date() = snapshotGroup("date") { DateShowcase() }
    @Test fun attendance() = snapshotGroup("attendance") { AttendanceShowcase() }
    @Test fun branding() = snapshotGroup("branding") { BrandingShowcase() }
    @Test fun navigation() = snapshotGroup("navigation") { NavigationShowcase() }
    @Test fun content() = snapshotGroup("content") { ContentShowcase() }
    @Test fun messages() = snapshotGroup("messages") { MessagesShowcase() }
    @Test fun feedback() = snapshotGroup("feedback") { FeedbackShowcase() }
}
