package com.manbitna.app.inbox

import android.content.Context
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.inbox.generated.models.ChildItem
import com.manbitna.app.R
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 005 FR-033: the guardian's generic Home card and the child's-page list. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class ChildItemViewsTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()

    private fun item(id: String, state: ChildItem.State, urgent: Boolean = false) = ChildItem(
        noticeId = id, studentId = "s1", itemType = "test_item", urgent = urgent, state = state, title = "عنوان $id",
        sentAt = "2026-12-20T08:00:00Z", closedAt = null, acknowledgementRequested = false, acknowledged = false,
    )

    @Test
    fun theHomeCardNamesTheChildAndOpensTheItem() {
        val opened = mutableListOf<Unit>()
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                ChildItemCard(item("n1", ChildItem.State.OPEN, urgent = true), "ياسين", { opened += Unit })
            }
        }
        rule.onNodeWithText("عنوان n1").assertIsDisplayed()
        rule.onNodeWithText(context.getString(R.string.child_items_urgent) + " · ياسين").assertIsDisplayed()
        rule.onNodeWithText(context.getString(R.string.child_items_open)).performClick()
        assertEquals(1, opened.size)
    }

    @Test
    fun theChildsPageListsOpenItemsThenPastOnesAndNothingWhenThereAreNone() {
        val opened = mutableListOf<String>()
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                ChildItemsSection(
                    ChildItemsSource("Africa/Algiers") { listOf(item("a", ChildItem.State.OPEN), item("b", ChildItem.State.CLOSED)) },
                    "s1", { opened += it },
                )
            }
        }
        rule.waitUntil(5_000) { rule.onAllNodesWithText(context.getString(R.string.child_items_title)).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText(context.getString(R.string.child_items_current)).assertIsDisplayed()
        rule.onNodeWithText(context.getString(R.string.child_items_past)).assertIsDisplayed()
        rule.onNodeWithText("عنوان b").performClick()
        assertEquals(listOf("b"), opened)
    }

    @Test
    fun aChildWithoutItemsHasNoSection() {
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) { ChildItemsSection(ChildItemsSource("Africa/Algiers") { emptyList() }, "s1", {}) }
        }
        rule.waitForIdle()
        rule.onAllNodesWithText(context.getString(R.string.child_items_title)).assertCountEquals(0)
    }
}
