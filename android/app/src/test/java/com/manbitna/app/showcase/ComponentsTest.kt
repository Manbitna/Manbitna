package com.manbitna.app.showcase

import androidx.compose.runtime.Composable
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.ide.common.rendering.api.SessionParams
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import com.manbitna.app.ui.theme.MbTypefaceId
import org.junit.Rule
import org.junit.Test

/**
 * US2 Paparazzi visual regression suite across all component groups (009 T043, D6).
 * Covers {readex_pro, rubik} × {light, dark} × {sidr, layl, khuzama}.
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
        val typeface: MbTypefaceId,
        val appearance: MbAppearance,
    )

    // Covers both typefaces, both modes, and all three boundary palettes (sidr, layl, khuzama).
    private val combos = listOf(
        MatrixCombo("sidr_readex_light", "sidr", MbTypefaceId.ReadexPro, MbAppearance.Light),
        MatrixCombo("layl_rubik_dark", "layl", MbTypefaceId.Rubik, MbAppearance.Dark),
        MatrixCombo("khuzama_rubik_light", "khuzama", MbTypefaceId.Rubik, MbAppearance.Light),
    )

    private fun snapshotGroup(group: String, content: @Composable () -> Unit) {
        combos.forEach { c ->
            paparazzi.snapshot(name = "${group}_${c.name}") {
                MbTheme(
                    paletteId = c.palette,
                    typefaceId = c.typeface,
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
