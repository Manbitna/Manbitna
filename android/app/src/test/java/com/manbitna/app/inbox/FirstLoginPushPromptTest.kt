package com.manbitna.app.inbox

import android.app.Application
import android.content.Context
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.KtorManbitnaApi
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34])
class FirstLoginPushPromptTest {
    @get:Rule val compose = createComposeRule()

    @Before fun reset() {
        ApplicationProvider.getApplicationContext<Context>()
            .getSharedPreferences("push_onboarding", Context.MODE_PRIVATE).edit().clear().commit()
    }

    @Test fun declineStaysDismissedAfterTheSchoolContextIsRecreated() {
        val api = KtorManbitnaApi("https://example.test/api/v1", MockEngine { respond("{}") }, { null })
        val shown = mutableStateOf(true)
        compose.setContent { if (shown.value) FirstLoginPushPrompt(api, "fictional-role", "fictional-session", false) }
        compose.onNodeWithText("Later").assertIsDisplayed().performClick()
        compose.runOnIdle { shown.value = false }
        compose.runOnIdle { shown.value = true }
        compose.onNodeWithText("Later").assertDoesNotExist()
    }
}
