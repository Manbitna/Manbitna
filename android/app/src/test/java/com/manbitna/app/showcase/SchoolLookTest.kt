package com.manbitna.app.showcase

import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.ide.common.rendering.api.SessionParams
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import com.manbitna.app.ui.theme.MbTypefaceId
import org.junit.Rule
import org.junit.Test

/** US1 Paparazzi snapshot tests for school identity vs outside-a-school ink (009 T032, D3, D4). */
class SchoolLookTest {

    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false),
        renderingMode = SessionParams.RenderingMode.SHRINK,
        maxPercentDifference = 1.5,
    )

    @Test
    fun sidrReadexPro() {
        paparazzi.snapshot {
            MbTheme(
                paletteId = "sidr",
                typefaceId = MbTypefaceId.ReadexPro,
                appearance = MbAppearance.Light,
                reducedMotion = true,
            ) {
                SchoolLookShowcase(
                    schoolName = "مدرسة السدر",
                    roleAndPerson = "وليّ الأمر · أحمد بن علي",
                )
            }
        }
    }

    @Test
    fun nourRubik() {
        paparazzi.snapshot {
            MbTheme(
                paletteId = "nour",
                typefaceId = MbTypefaceId.Rubik,
                appearance = MbAppearance.Light,
                reducedMotion = true,
            ) {
                SchoolLookShowcase(
                    schoolName = "مدرسة النور",
                    roleAndPerson = "المعلّمة · خديجة بوزيد",
                )
            }
        }
    }

    @Test
    fun outsideSchoolInk() {
        paparazzi.snapshot {
            MbTheme(
                paletteId = null,
                typefaceId = MbTypefaceId.ReadexPro,
                appearance = MbAppearance.Light,
                reducedMotion = true,
            ) {
                SchoolLookShowcase(
                    schoolName = "منبتنا",
                    roleAndPerson = "مسؤول المنصّة",
                )
            }
        }
    }
}
