package com.manbitna.app.inbox

import android.app.Application
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34])
class NotificationCategoryRowTest {
    @get:Rule val compose = createComposeRule()

    @Test fun requiredCategoryIsAlwaysOnAndCannotBeChanged() {
        compose.setContent { NotificationCategoryRow("Essential notices", true, false, true) {} }
        compose.onNodeWithContentDescription("Essential notices, Required").assertIsOn().assertIsNotEnabled()
    }
}
