package com.manbitna.app.showcase

import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.ide.common.rendering.api.SessionParams
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import com.manbitna.app.ui.theme.MbTypefaceId
import org.junit.Rule
import org.junit.Test

/** US3 Paparazzi tests at 200% font scale for attendance, notice and inputs (009 T066, D8). */
class TextScaleTest {

    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(
            locale = "ar",
            fontScale = 2.0f,
            softButtons = false,
        ),
        renderingMode = SessionParams.RenderingMode.SHRINK,
        maxPercentDifference = 1.5,
    )

    @Test
    fun attendanceAt200Percent() {
        paparazzi.snapshot {
            MbTheme(
                paletteId = "sidr",
                typefaceId = MbTypefaceId.ReadexPro,
                appearance = MbAppearance.Light,
                reducedMotion = true,
            ) {
                AttendanceShowcase()
            }
        }
    }

    @Test
    fun messagesAt200Percent() {
        paparazzi.snapshot {
            MbTheme(
                paletteId = "nour",
                typefaceId = MbTypefaceId.Rubik,
                appearance = MbAppearance.Light,
                reducedMotion = true,
            ) {
                MessagesShowcase()
            }
        }
    }

    @Test
    fun inputsAt200Percent() {
        paparazzi.snapshot {
            MbTheme(
                paletteId = "sidr",
                typefaceId = MbTypefaceId.ReadexPro,
                appearance = MbAppearance.Light,
                reducedMotion = true,
            ) {
                InputsShowcase()
            }
        }
    }
}
