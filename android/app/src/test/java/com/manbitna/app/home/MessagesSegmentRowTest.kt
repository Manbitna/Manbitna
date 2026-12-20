package com.manbitna.app.home

import android.app.Application
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34])
class MessagesSegmentRowTest {
    @get:Rule val compose = createComposeRule()

    @Test fun teacherCanSelectAnnouncementsFromConversations() {
        var opened: SchoolPage? = null
        compose.setContent {
            MessagesSegmentRow(SchoolAccess("teacher", emptyList(), suggestionBox = true),
                MessagesSummary(), SchoolPage.Conversations, { opened = it })
        }
        compose.onNodeWithText("Conversations").assertIsSelected()
        compose.onNodeWithText("Announcements").performClick()
        compose.runOnIdle { assertEquals(SchoolPage.Inbox, opened) }
    }
}
