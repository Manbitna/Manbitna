package com.manbitna.app.home

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.layout.height
import com.manbitna.app.R
import com.manbitna.app.api.parseHomeSummary
import com.manbitna.app.ui.components.*
import com.manbitna.app.ui.theme.MbTheme
import org.json.JSONObject
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * The director's home, المزيد and the office side menu, composed as the app draws them (022 FR-016): every control
 * can be pressed with a 48 dp target, says what it does, and still does at 200% text size.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class HomeBlocksAccessibilityTest {
    @get:Rule val rule = createComposeRule()

    private val target = """{"screen":"office_today","webPath":"/s/x/director/today","query":{}}"""
    private val summary = parseHomeSummary(
        JSONObject(
            """
            {"role":"director","date":"2026-12-12","weekday":6,"now":"14:20","refreshSeconds":300,"quickActions":[],"uncoveredNone":false,
             "decisions":{"calm":false,"items":[
               {"id":"uncovered","count":1,"tone":"overdue","primary":true,"first":{"groupName":"B2","start":"14:00","end":"15:00"},"action":$target},
               {"id":"registers","count":2,"tone":"overdue","primary":false,"remindSessionId":"s1",
                "oldest":{"sessionId":"s1","groupName":"A1","date":"2026-12-08","start":"09:00","end":"10:00"},"action":$target},
               {"id":"enrolment","count":3,"tone":"waiting","primary":false,"names":["بلال"],"unverifiedGuardians":1,"action":$target}]},
             "info":[{"id":"notice","noticeId":"n1","families":10,"opened":4,"unread":6,"action":$target},
                     {"id":"contracts","firstName":"سمير","firstEndsOn":"2027-01-05","total":1,"windowDays":120,"action":$target}],
             "attendance":{"present":80,"late":3,"absent":5,"excused":2,"marked":90,"expected":120,"detailsTarget":$target,"absentTarget":$target},
             "timeline":{"now":"14:20","done":4,"doneGroups":["A1"],"upcomingTotal":1,
               "upcoming":[{"start":"16:00","end":"17:00","groupName":"C3","room":null,"teacherName":"x"}],"target":$target},
             "groups":{"total":12,"seatsTaken":140,"seatsTotal":180,"groupsFull":2,"target":$target,
               "tiles":[{"id":"g1","label":"C3","teacherName":null,"enrolled":12,"capacity":12,"full":true,"target":$target}]},
             "lastNotice":{"noticeId":"n1","quote":"q","publishedAt":"2026-12-11T09:00:00+00:00","target":$target},
             "fees":{"outstanding":5000000,"overdue":1200000,"collectedThisMonth":3000000,"overdueCharges":7,"overduePayers":5,
               "recentPayments":[{"payerId":"p1","payerName":"x","kind":"payment","amount":600000,"receivedOn":"2026-12-10","target":$target}],
               "target":$target,"overdueTarget":$target}}
            """.trimIndent(),
        ),
    )

    private fun blocks(fontScale: Float) {
        rule.setContent {
            val base = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(base.density, fontScale)) {
                MbTheme(reducedMotion = true) {
                    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState())) {
                        Box(Modifier.height(900.dp)) {
                            OfficeHomeContent(
                                context = OfficeFixtures.context, summary = OfficeFixtures.summary, sessions = OfficeFixtures.sessions,
                                registers = RegisterCount(0, 6), failure = null, logo = {},
                                allows = SchoolAccess("director", listOf("contact_visibility"))::allows,
                                onRetry = {}, onAccount = {}, onAbsentees = {}, onOpen = {}, onTarget = {},
                            )
                        }
                        Box(Modifier.height(1200.dp)) { SchoolHubScreen(schoolSections(SchoolAccess("director", listOf("tuition"))), favouriteEntries(SchoolAccess("director", listOf("tuition"))), {}, {}) }
                        MbFeesBlock(summary.fees!!, "DZD", {})
                        Box(Modifier.height(1200.dp)) {
                            OfficeDrawerSheet(sheetSections(SchoolAccess("director", listOf("tuition"))), SchoolPage.Home, "x · y", {}, {})
                        }
                    }
                }
            }
        }
    }

    private fun assertEveryControlIsUsable(min: Int = 10) {
        val density = rule.density.density
        val clickable = rule.onRoot().fetchSemanticsNode().let { root ->
            fun walk(n: androidx.compose.ui.semantics.SemanticsNode): List<androidx.compose.ui.semantics.SemanticsNode> =
                (if (n.config.getOrNull(SemanticsActions.OnClick) != null) listOf(n) else emptyList()) + n.children.flatMap(::walk)
            walk(root)
        }
        assertTrue("no controls found", clickable.size > min)
        val failures = clickable.mapNotNull { n ->
            val w = n.size.width / density
            val h = n.size.height / density
            val name = n.config.getOrNull(SemanticsProperties.Text)?.joinToString { it.text }
                ?: n.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString()
                ?: n.children.mapNotNull { it.config.getOrNull(SemanticsProperties.Text)?.joinToString { t -> t.text } }.joinToString(" ")
            when {
                name.isBlank() -> "unnamed control at ${n.positionInRoot}"
                h < 47.5f || w < 47.5f -> "'$name' is ${w}x${h} dp"
                else -> null
            }
        }
        assertTrue(failures.joinToString("\n"), failures.isEmpty())
    }

    @Test fun everyControlIsNamedAndAtLeast48dp() {
        blocks(1f)
        assertEveryControlIsUsable()
    }

    @Test fun sharedControlsAreAtLeast48dp() {
        rule.setContent {
            MbTheme(reducedMotion = true) {
                Column(Modifier.fillMaxWidth()) {
                    MbTopBar(title = "T", onBack = {}, backLabel = "Back", actions = { MbIconButton(R.drawable.ic_printer, "Print", {}) })
                    MbListRow(primary = "Row", secondary = "s", onClick = {})
                    MbSegmented(listOf(MbOption("a", "A"), MbOption("b", "B")), "a", {})
                    MbButton("Go", {})
                    MbButton("Go", {}, variant = MbButtonVariant.Secondary)
                    MbButton("Go", {}, variant = MbButtonVariant.Tinted)
                    MbButton("Go", {}, variant = MbButtonVariant.Danger)
                    MbButton("Wide", {}, size = MbButtonSize.Wide)
                }
            }
        }
        assertEveryControlIsUsable(min = 5)
    }

    @Test fun everyControlStaysUsableAtTwiceTheTextSize() {
        blocks(2f)
        assertEveryControlIsUsable()
    }
}
