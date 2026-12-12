package com.manbitna.app.redesign

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.ide.common.rendering.api.SessionParams
import com.manbitna.app.api.parseHomeSummary
import com.manbitna.app.home.MbDecisionList
import com.manbitna.app.home.MbFeesBlock
import com.manbitna.app.home.MbGroupTiles
import com.manbitna.app.home.MbInfoLine
import com.manbitna.app.home.MbLastNotice
import com.manbitna.app.home.MbTimeline
import com.manbitna.app.home.MbTodayMarks
import com.manbitna.app.home.OfficeDrawerSheet
import com.manbitna.app.home.SchoolAccess
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.officeDrawer
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import org.json.JSONObject
import org.junit.Rule
import org.junit.Test

/**
 * 022 office home blocks and the drawer in Waha with the السدر palette, light, dark and at 200% text (FR-016, FR-017).
 * Fictional data only.
 */
class OfficeHomeScreensTest {
    @get:Rule
    val paparazzi = Paparazzi(
        deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false, screenHeight = 5600),
        renderingMode = SessionParams.RenderingMode.NORMAL,
        maxPercentDifference = 1.5,
    )

    private val target = """{"screen":"office_today","webPath":"/s/x/director/today","query":{}}"""
    private val summary = parseHomeSummary(
        JSONObject(
            """
            {"role":"director","date":"2026-12-12","weekday":6,"now":"14:20","refreshSeconds":300,"quickActions":[],"uncoveredNone":false,
             "decisions":{"calm":false,"items":[
               {"id":"uncovered","count":1,"tone":"overdue","primary":true,"first":{"groupName":"B2","start":"14:00","end":"15:00"},"action":$target},
               {"id":"registers","count":2,"tone":"overdue","primary":false,"remindSessionId":"s1",
                "oldest":{"sessionId":"s1","groupName":"A1","date":"2026-12-08","start":"09:00","end":"10:00"},"action":$target},
               {"id":"enrolment","count":3,"tone":"waiting","primary":false,"names":["بلال","رياض"],"unverifiedGuardians":1,"action":$target}]},
             "info":[{"id":"notice","noticeId":"n1","families":76,"opened":61,"unread":15,"action":$target},
                     {"id":"contracts","firstName":"سمير","firstEndsOn":"2027-01-05","total":1,"windowDays":120,"action":$target}],
             "attendance":{"present":80,"late":3,"absent":5,"excused":2,"marked":90,"expected":120,"detailsTarget":$target,"absentTarget":$target},
             "timeline":{"now":"14:20","done":4,"doneGroups":["A1","A2"],"upcomingTotal":1,
               "upcoming":[{"start":"16:00","end":"17:00","groupName":"C3","room":"قاعة 2","teacherName":"أمينة بوزيد"}],"target":$target},
             "groups":{"total":12,"seatsTaken":140,"seatsTotal":180,"groupsFull":2,"target":$target,
               "tiles":[{"id":"g1","label":"C3","teacherName":null,"enrolled":12,"capacity":12,"full":true,"target":$target},
                        {"id":"g2","label":"A1","teacherName":null,"enrolled":9,"capacity":15,"full":false,"target":$target}]},
             "lastNotice":{"noticeId":"n1","quote":"سيُقام حفل نهاية الفصل يوم الخميس","publishedAt":"2026-12-11T09:00:00+00:00","target":$target},
             "fees":{"outstanding":8885000,"overdue":1560000,"collectedThisMonth":0,"overdueCharges":4,"overduePayers":2,
               "recentPayments":[{"payerId":"p1","payerName":"شيماء بن يحيى","kind":"payment","amount":1600000,"receivedOn":"2026-12-10","target":$target}],
               "target":$target,"overdueTarget":$target}}
            """.trimIndent(),
        ),
    )

    private fun snap(name: String, appearance: MbAppearance, fontScale: Float = 1f, content: @Composable () -> Unit) {
        paparazzi.snapshot(name = name) {
            val base = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(base.density, fontScale)) {
                MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = appearance, reducedMotion = true) {
                    androidx.compose.foundation.layout.Box(Modifier.background(com.manbitna.app.ui.theme.LocalMbColors.current.bg)) { content() }
                }
            }
        }
    }

    @Composable
    private fun Blocks() {
        Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = androidx.compose.foundation.layout.Arrangement.spacedBy(12.dp)) {
            MbDecisionList(summary.decisions!!, false, {}, {})
            summary.info.forEach { MbInfoLine(it, {}) }
            MbTodayMarks(summary.attendance!!, {})
            MbTimeline(summary.timeline!!, {})
            MbGroupTiles(summary.groups!!, {})
            MbLastNotice(summary.lastNotice!!, {})
            MbFeesBlock(summary.fees!!, "DZD", {})
        }
    }

    @Test fun blocksLight() = snap("office_blocks_sidr_waha_light", MbAppearance.Light) { Blocks() }
    @Test fun blocksDark() = snap("office_blocks_sidr_waha_dark", MbAppearance.Dark) { Blocks() }
    @Test fun blocksAt200Percent() = snap("office_blocks_sidr_waha_light_200", MbAppearance.Light, 2f) { Blocks() }

    @Test fun drawerLight() = snap("office_drawer_sidr_waha_light", MbAppearance.Light) {
        OfficeDrawerSheet(officeDrawer(SchoolAccess("director", listOf("tuition"))), SchoolPage.Home, "مدرسة النور النموذجية · المديرة", {}, {})
    }
    @Test fun drawerDark() = snap("office_drawer_sidr_waha_dark", MbAppearance.Dark) {
        OfficeDrawerSheet(officeDrawer(SchoolAccess("finance_officer", listOf("tuition"))), SchoolPage.Tuition, "مدرسة النور النموذجية · مسؤولة المالية", {}, {})
    }
}
