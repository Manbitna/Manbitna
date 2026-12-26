package com.manbitna.app.inbox

import android.app.Application
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34])
class NotificationCategoryRowTest {
    @get:Rule val compose = createComposeRule()

    @Test fun requiredCategoryLocksPushButNotEmail() {
        var email: Boolean? = null
        compose.setContent { NotificationCategoryRow("Essential notices", true, false, false, true, true, {}) { email = it } }
        compose.onNodeWithContentDescription("Push, Essential notices, Required").assertIsOn().assertIsNotEnabled()
        compose.onNodeWithContentDescription("Email, Essential notices").assertIsOff().performClick()
        assertEquals(true, email)
    }

    @Test fun emailSwitchIsDisabledWithoutAVerifiedAddress() {
        compose.setContent { NotificationCategoryRow("School notices", false, true, false, true, false, {}) {} }
        compose.onNodeWithContentDescription("Email, School notices").assertIsNotEnabled()
        compose.onNodeWithContentDescription("Push, School notices").assertIsOn().assertIsEnabled()
    }
}
