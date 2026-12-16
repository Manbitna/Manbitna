package com.manbitna.app.redesign

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.app.R
import com.manbitna.app.home.MoreScreen
import com.manbitna.app.home.OfficeFixtures
import com.manbitna.app.home.OfficeHomeContent
import com.manbitna.app.home.RegisterCount
import com.manbitna.app.home.SchoolAccess
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.moreSections
import com.manbitna.app.home.officeTabs
import com.manbitna.app.ui.components.MbBottomBar
import com.manbitna.app.ui.components.MbMark
import com.manbitna.app.ui.components.MbMarkKind
import com.manbitna.app.ui.components.MbNavItem
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test

/** 028 office Home and المزيد with the bottom bar at 390 dp, Arabic, light, dark and at 200% text. Fictional data. */
class OfficeHomeScreensTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false),
        maxPercentDifference = 1.5,
    )

    private val phone = DeviceConfig.PIXEL_5.copy(
        locale = "ar", softButtons = false, screenWidth = 1170, screenHeight = 2532,
        density = ResourceDensity.XXHIGH, xdpi = 480, ydpi = 480,
    )

    private val access = SchoolAccess("director", listOf("manage_roles", "tuition", "contact_visibility"))

    private fun snap(name: String, tab: SchoolPage, appearance: MbAppearance, fontScale: Float = 1f, height: Int = 2532, content: @Composable () -> Unit) {
        paparazzi.unsafeUpdateConfig(phone.copy(screenHeight = height))
        paparazzi.snapshot(name = name) {
            val base = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(base.density, fontScale)) {
                MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = appearance, reducedMotion = true) {
                    Column(Modifier.fillMaxSize()) {
                        Box(Modifier.weight(1f)) { content() }
                        MbBottomBar(officeTabs(access).map { MbNavItem(it.page.name, stringResource(it.label), it.icon) }, tab.name, {})
                    }
                }
            }
        }
    }

    @Composable
    private fun Home() = OfficeHomeContent(
        context = OfficeFixtures.context,
        summary = OfficeFixtures.summary,
        sessions = OfficeFixtures.sessions,
        registers = RegisterCount(0, 6),
        failure = null,
        logo = { MbMark(MbMarkKind.School, size = 36.dp) },
        allows = access::allows,
        onRetry = {}, onAccount = {}, onAbsentees = {}, onOpen = {}, onTarget = {},
    )

    @Composable
    private fun More() = Column(Modifier.fillMaxSize()) {
        MbTopBar(title = stringResource(R.string.nav_more))
        MoreScreen(moreSections(access), {}, {})
    }

    @Test fun homeLight() = snap("office_home_390_light", SchoolPage.Home, MbAppearance.Light) { Home() }
    /** The whole page, to see the actions below the fold. */
    @Test fun homeFull() = snap("office_home_390_full", SchoolPage.Home, MbAppearance.Light, height = 3200) { Home() }
    @Test fun homeDark() = snap("office_home_390_dark", SchoolPage.Home, MbAppearance.Dark) { Home() }
    @Test fun homeAt200Percent() = snap("office_home_390_light_200", SchoolPage.Home, MbAppearance.Light, 2f) { Home() }
    @Test fun moreLight() = snap("office_more_390_light", SchoolPage.More, MbAppearance.Light) { More() }
}
