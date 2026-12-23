package com.manbitna.app.showcase

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density
import com.manbitna.app.ui.components.FilterFields
import com.manbitna.app.ui.components.FilterFooter
import com.manbitna.app.ui.components.MbBottomSheetSurface
import com.manbitna.app.ui.components.MbRowMenu
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test

/** 046 T012: every state of the data view at 390 dp, Arabic, at the default and the largest text size. */
class DataViewShotsTest {

    private fun phone(fontScale: Float) = DeviceConfig.PIXEL_5.copy(
        locale = "ar", softButtons = false, screenWidth = 1170, screenHeight = 2400,
        density = Density.XXHIGH, xdpi = 480, ydpi = 480, fontScale = fontScale,
    )

    @get:Rule
    val paparazzi = Paparazzi(deviceConfig = phone(1f), maxPercentDifference = 0.1)

    private fun snap(name: String, content: @Composable () -> Unit) {
        listOf("" to 1f, "_200pct" to 2f).forEach { (suffix, scale) ->
            paparazzi.unsafeUpdateConfig(deviceConfig = phone(scale))
            paparazzi.snapshot(name = "data_view_$name$suffix") {
                MbTheme(appearance = MbAppearance.Light, reducedMotion = true) { content() }
            }
        }
    }

    private fun state(demo: DataViewDemo) = snap(demo.name.lowercase()) { DataViewDemoScreen(demo) }

    @Test fun directory() = state(DataViewDemo.Directory)
    @Test fun queue() = state(DataViewDemo.Queue)
    @Test fun days() = state(DataViewDemo.Days)
    @Test fun filtered() = state(DataViewDemo.Filtered)
    @Test fun selecting() = state(DataViewDemo.Selecting)
    @Test fun selectedAll() = state(DataViewDemo.SelectedAll)
    @Test fun empty() = state(DataViewDemo.Empty)
    @Test fun noMatch() = state(DataViewDemo.NoMatch)
    @Test fun loading() = state(DataViewDemo.Loading)
    @Test fun failed() = state(DataViewDemo.Failed)
    @Test fun drafts() = state(DataViewDemo.Drafts)

    @Test fun menuSheet() = snap("menu_sheet") {
        val row = demoRows(DataViewDemo.Directory).first()
        MbBottomSheetSurface(title = row.title, modifier = Modifier.background(LocalMbColors.current.bg)) { MbRowMenu(row) {} }
    }

    @Test fun filterSheet() = snap("filter_sheet") {
        Column {
            MbBottomSheetSurface(title = "تصفية وترتيب", footer = { FilterFooter(24, {}, {}) }) {
                FilterFields(DataViewDemo.Filtered.state, demoFilters, demoSorts) {}
            }
        }
    }
}
