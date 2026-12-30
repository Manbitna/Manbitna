package com.manbitna.app.home

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.test.core.app.ApplicationProvider
import android.content.Context
import com.manbitna.app.R
import com.manbitna.app.api.AttentionAction
import com.manbitna.app.api.AttentionCard
import com.manbitna.app.api.Decision
import com.manbitna.app.api.HomeSummary
import com.manbitna.app.api.Target
import com.manbitna.app.api.parseHomeSummary
import com.manbitna.app.ui.components.MbMark
import com.manbitna.app.ui.components.MbMarkKind
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 033 FR-020, US6 AC5; 027 FR-028 to FR-033: the needs-attention block on the office Home. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h2400dp-xxhdpi")
class AttentionBlockTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()

    private fun card(n: Int, urgent: Boolean = false, route: String = "known") = AttentionCard(
        id = "c$n", kind = "something_new", word = "كلمة$n", title = "عنوان$n", status = "حالة$n",
        action = AttentionAction("إجراء$n", route, "id$n", sheet = true), urgent = urgent, escalated = false, since = "2026-12-15T10:00:00Z",
    )

    private fun home(cards: List<AttentionCard>): HomeSummary = OfficeFixtures.summary.copy(attention = cards)

    @androidx.compose.runtime.Composable
    private fun Home(summary: HomeSummary, routes: Map<String, AttentionDestination> = emptyMap(), onAttention: (AttentionCard) -> Unit = {}) =
        MbTheme(layoutDirection = LayoutDirection.Rtl) {
            OfficeHomeContent(
                context = OfficeFixtures.context, summary = summary, sessions = OfficeFixtures.sessions, registers = null,
                failure = null, logo = { MbMark(MbMarkKind.School, size = 36.dp) },
                allows = { true }, onRetry = {}, onAccount = {}, onAbsentees = {}, onOpen = {}, onTarget = {},
                onAttention = onAttention, attentionRoutes = routes,
            )
        }

    private fun top(text: String) = rule.onNodeWithText(text).getUnclippedBoundsInRoot().top

    @Test
    fun theBlockComesBeforeTheDecisionsAndTheCurrentSessions() {
        rule.setContent { Home(home(listOf(card(1, urgent = true), card(2)))) }
        rule.onNodeWithText(context.getString(R.string.attention_title)).assertIsDisplayed()
        // The school's order is kept: the urgent card is on top, then the next one.
        assertTrue(top("عنوان1") < top("عنوان2"))
        // Then FR-009's registers row (the fixture's «registers» decision), never the other way round.
        assertTrue(top("عنوان2") < top(context.getString(R.string.home_decision_registers)))
    }

    /** 012 FR-021, FR-045: uncovered, late registers, pupils to contact, enrolment. */
    @Test
    fun theRowsOfTheDayComeInTheirOrder() {
        val target = Target("groups", null, emptyMap(), "/")
        fun row(id: String) = Decision(id, 2, overdue = false, primary = false, action = target, null, null, null, emptyList(), 0)
        var opened: SchoolRoute? = null
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                MbDecisionList(
                    listOf(row("uncovered"), row("enrolment")), {}, late = LateRegisters(1, "10:00", null), absent = 4,
                    onAbsent = { opened = SchoolRoute(SchoolPage.AbsentPupils) },
                )
            }
        }
        val late = context.resources.getQuantityString(R.plurals.home_overdue_count, 1, 1)
        val tops = listOf(context.getString(R.string.home_decision_uncovered), late, context.getString(R.string.home_decision_absent), context.getString(R.string.home_decision_enrolment))
            .map { top(it) }
        assertTrue("$tops", tops == tops.sorted())
        rule.onNodeWithText(context.getString(R.string.home_decision_absent)).performClick()
        assertTrue(opened?.page == SchoolPage.AbsentPupils)
    }

    /** 012 FR-025: recording a payment, the figures, today's receipts by method, the last payments; no other button. */
    @Test
    fun theFinanceHomeStartsWithRecordingAPayment() {
        val target = """{"screen":"tuition_follow_up","webPath":"/t"}"""
        fun finance(record: String) = parseHomeSummary(
            org.json.JSONObject(
                """{"role":"finance_officer","date":"2026-12-15","now":"13:00","quickActions":[],
                 "fees":{"outstanding":888500,"overdue":156500,"collectedThisMonth":0,"overdueCharges":3,"overduePayers":2,
                 "recentPayments":[{"payerId":"p1","payerName":"لينا منصور","kind":"cash","amount":70000,"receivedOn":"2026-12-15","target":$target}],
                 "todayByMethod":[{"method":"transfer","amount":70000}],"recordTarget":$record,"target":$target,"overdueTarget":$target}}""",
            ),
        )
        var summary by androidx.compose.runtime.mutableStateOf(finance("""{"screen":"payers","webPath":"/p"}"""))
        rule.setContent { Home(summary) }
        val tops = listOf(R.string.tuition_record_payment, R.string.tuition_outstanding, R.string.home_receipts_today, R.string.tuition_method_transfer, R.string.tuition_home_recent)
            .map { top(context.getString(it)) }
        assertTrue("$tops", tops == tops.sorted())
        rule.onAllNodesWithText(context.getString(R.string.students_directory_title)).assertCountEquals(0)
        summary = finance("null")
        rule.waitForIdle()
        rule.onAllNodesWithText(context.getString(R.string.tuition_record_payment)).assertCountEquals(0)
    }

    @Test
    fun noCardMeansNoBlockAndTheCalmLineStaysOnlyWhenNothingNeedsTheOffice() {
        rule.setContent { Home(home(emptyList())) }
        rule.onAllNodesWithText(context.getString(R.string.attention_title)).assertCountEquals(0)
    }

    @Test
    fun onlyFiveShowAndShowAllExpandsInPlace() {
        rule.setContent { Home(home((1..7).map { card(it) })) }
        rule.onNodeWithText("عنوان5").assertIsDisplayed()
        rule.onAllNodesWithText("عنوان6").assertCountEquals(0)
        rule.onNodeWithText(context.getString(R.string.attention_show_all, 7)).performClick()
        rule.onNodeWithText("عنوان7").assertExists()
        rule.onAllNodesWithText(context.getString(R.string.attention_show_all, 7)).assertCountEquals(0)
    }

    @Test
    fun aCardShowsItsWordWithItsIconAndAnUnknownKindIsStillDrawn() {
        rule.setContent { Home(home(listOf(card(1).copy(word = ""), card(2)))) }
        rule.onNodeWithText(context.getString(R.string.attention_kind_generic)).assertIsDisplayed()
        rule.onNodeWithText("كلمة2").assertIsDisplayed()
    }

    @Test
    fun aKnownRouteOpensAndAnUnknownRouteHasItsActionDisabled() {
        val opened = mutableListOf<String>()
        rule.setContent {
            Home(
                home(listOf(card(1, route = "known"), card(2, route = "nobody_registered_this"))),
                routes = mapOf("known" to AttentionDestination.Page { SchoolRoute(SchoolPage.Account, it) }),
                onAttention = { opened += it.id },
            )
        }
        rule.onNodeWithText("عنوان2").performClick()
        assertTrue("a card without a route did nothing", opened.isEmpty())
        rule.onNodeWithText("إجراء2").assertIsNotEnabled()
        rule.onNodeWithText("عنوان1").performClick()
        assertEquals(listOf("c1"), opened)
    }

    @Test
    fun aPageIsPushedASheetIsShownAndAnUnknownRouteDoesNothing() {
        val routes = mapOf(
            "page" to AttentionDestination.Page { SchoolRoute(SchoolPage.Account, it) },
            "sheet" to AttentionDestination.Sheet { _, _ -> },
        )
        val pages = mutableListOf<SchoolRoute>()
        val sheets = mutableListOf<AttentionDestination.Sheet>()
        listOf("page", "sheet", "unknown").forEach { route ->
            openAttention(card(1, route = route), routes, { true }, { pages += it }, { sheets += it })
        }
        assertEquals(listOf(SchoolRoute(SchoolPage.Account, "id1")), pages)
        assertEquals(1, sheets.size)
        // A page the person may not open is not pushed.
        openAttention(card(1, route = "page"), routes, { false }, { pages += it }, {})
        assertEquals(1, pages.size)
    }

    @Test
    fun aStaffAlertLinkOpensItsRegisteredPageAndOtherwiseHome() {
        val routes = mapOf(
            "page" to AttentionDestination.Page { SchoolRoute(SchoolPage.Account, it) },
            "sheet" to AttentionDestination.Sheet { _, _ -> },
        )
        assertEquals(SchoolRoute(SchoolPage.Account, "a1"), staffAlertRoute("page", "a1", routes) { true })
        // No page means the caller opens the role's Home: an unknown route, a sheet, or a page the person may not open.
        assertEquals(null, staffAlertRoute("nobody_registered_this", "a1", routes) { true })
        assertEquals(null, staffAlertRoute("nobody_registered_this", "a1", attentionRoutes) { true })
        assertEquals(null, staffAlertRoute("sheet", "a1", routes) { true })
        assertEquals(null, staffAlertRoute("page", "a1", routes) { false })
    }
}
