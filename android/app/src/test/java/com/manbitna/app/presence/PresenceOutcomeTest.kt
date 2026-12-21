package com.manbitna.app.presence

import android.content.Context
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.inbox.generated.models.ChildItem
import com.manbitna.app.R
import com.manbitna.app.inbox.ChildItemsSection
import com.manbitna.app.inbox.ChildItemsSource
import com.manbitna.app.ui.theme.MbTheme
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 038 FR-019 (outcome on the child's page) and FR-022 (the pupil record's banner). Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class PresenceOutcomeTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val api = FakePresenceApi()
    private val zone = ZoneId.of("Africa/Algiers")

    private fun item(id: String, type: String = PRESENCE_ITEM_TYPE) = ChildItem(
        noticeId = id, studentId = "s1", itemType = type, urgent = true, state = ChildItem.State.CLOSED, title = "طلب حضور عاجل",
        sentAt = "2026-12-20T08:00:00Z", closedAt = "2026-12-20T09:30:00Z", acknowledgementRequested = false, acknowledged = false,
    )

    private fun section(vararg items: ChildItem) = rule.setContent {
        MbTheme(layoutDirection = LayoutDirection.Rtl) {
            ChildItemsSection(ChildItemsSource("Africa/Algiers", outcome = { rememberPresenceOutcome(api, it, zone) }) { items.toList() }, "s1", {})
        }
    }

    @Test fun aPastRequestSaysWhoCollectedTheChild() {
        api.detail = guardianDetail(state = "handedOver").copy(handover = PresenceHandover("زينب خليفي", "2026-12-20T09:30:00Z", "سمير بوشامة"))
        section(item("r1"))
        rule.waitUntil(5_000) { rule.onAllNodesWithText("زينب خليفي", substring = true).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText(context.getString(R.string.presence_app_child_title)).assertCountEquals(1)
    }

    @Test fun aCancelledRequestSaysSoAndAnAnsweredOneShowsTheAnswer() {
        api.detail = guardianDetail(state = "cancelled").copy(stateLabel = "أُلغي الطلب")
        section(item("r1"))
        rule.waitUntil(5_000) { rule.onAllNodesWithText("أُلغي الطلب", substring = true).fetchSemanticsNodes().isNotEmpty() }
    }

    @Test fun anotherItemTypeKeepsItsLine() {
        section(item("n1", "unknown_future_type"))
        rule.waitUntil(5_000) { rule.onAllNodesWithText(context.getString(R.string.child_items_title)).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText("أُلغي", substring = true).assertCountEquals(0)
    }

    @Test fun theRecordBannerOpensTheRunningRequestOfThatPupilOnly() {
        api.detail = officeDetail()
        api.rows = listOf(
            PresenceTrackingRow("r0", null, "s2", "مريم", true, null, "noAnswer", "", null, 3, false, false),
            PresenceTrackingRow("r1", null, "s1", "إلياس", true, null, "coming", "", null, 3, true, false),
        )
        val opened = mutableListOf<String>()
        rule.setContent { MbTheme(layoutDirection = LayoutDirection.Rtl) { PresenceRecordBanner(api, "s1") { opened += it } } }
        val replies = context.getString(R.string.presence_replies, 2, 3)
        rule.waitUntil(5_000) { rule.onAllNodesWithText(replies).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText(replies).performClick()
        assertEquals(listOf("r1"), opened)
    }

    @Test fun noBannerWithoutARunningRequest() {
        rule.setContent { MbTheme(layoutDirection = LayoutDirection.Rtl) { PresenceRecordBanner(api, "s1") {} } }
        rule.waitForIdle()
        rule.onAllNodesWithText(context.getString(R.string.presence_app_tracking_title)).assertCountEquals(0)
    }
}
