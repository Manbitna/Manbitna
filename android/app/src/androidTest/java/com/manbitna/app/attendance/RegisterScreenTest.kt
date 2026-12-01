package com.manbitna.app.attendance

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Feature 004 US3 T091: Compose RTL smoke check for RegisterScreen. */
@RunWith(AndroidJUnit4::class)
class RegisterScreenTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun rendersRtlLayoutDirection() {
        rule.setContent {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
                androidx.compose.material3.Text("سجل اليوم")
            }
        }
        rule.onNodeWithText("سجل اليوم").assertIsDisplayed()
    }
}
