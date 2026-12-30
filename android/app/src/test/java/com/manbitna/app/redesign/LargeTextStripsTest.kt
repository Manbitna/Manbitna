package com.manbitna.app.redesign

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbAttendanceMark
import com.manbitna.app.ui.components.MbBottomBar
import com.manbitna.app.ui.components.MbNavItem
import com.manbitna.app.ui.components.MbWeekDay
import com.manbitna.app.ui.components.MbWeekStrip
import com.manbitna.app.ui.components.MbWeekTable
import com.manbitna.app.ui.components.MbWeekTableDay
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test

/** 009 FR-031: the day strips keep whole day names at 150% and 200%, and the bar's icons stay visible under their counts. */
class LargeTextStripsTest {
    @get:Rule
    val paparazzi = Paparazzi(deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false), maxPercentDifference = 1.5)

    private val names = listOf("الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت")

    private fun snap(name: String, scale: Float) {
        paparazzi.unsafeUpdateConfig(DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false, fontScale = scale))
        paparazzi.snapshot(name) {
            MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = MbAppearance.Light, reducedMotion = true) {
                Column(Modifier.fillMaxSize().background(LocalMbColors.current.bg).padding(16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    MbWeekTable(names.mapIndexed { i, n -> MbWeekTableDay(n, dayNumber = "${20 + i}", restDay = i > 4) }, emptyList(), initialDay = 4)
                    MbWeekStrip(names.take(5).mapIndexed { i, n -> MbWeekDay(n, MbAttendanceMark.Present.takeIf { i < 3 }, if (i < 3) "حاضر" else "لم يُنشر", isToday = i == 3) })
                    MbBottomBar(
                        listOf(
                            MbNavItem("h", "الرئيسية", R.drawable.ic_house), MbNavItem("w", "جدولي", R.drawable.ic_calendar_days, badgeCount = 3),
                            MbNavItem("s", "المسح", R.drawable.ic_camera, emphasized = true), MbNavItem("g", "مجموعاتي", R.drawable.ic_users),
                            MbNavItem("m", "الرسائل", R.drawable.ic_message_circle, badgeCount = 12),
                        ),
                        selectedId = "w", onSelect = {},
                    )
                }
            }
        }
    }

    @Test fun normal() = snap("strips_100_ar", 1f)
    @Test fun large() = snap("strips_150_ar", 1.5f)
    @Test fun largest() = snap("strips_200_ar", 2f)
}
