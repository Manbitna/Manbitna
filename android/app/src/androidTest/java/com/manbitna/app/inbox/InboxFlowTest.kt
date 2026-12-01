package com.manbitna.app.inbox

import android.content.res.Configuration
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.app.R
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import java.util.Locale
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicReference
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class InboxFlowTest {
    @get:Rule val compose = createComposeRule()

    @Test
    fun arabicNoticeCanBeOpenedBeforeItCanBeAcknowledged() {
        val receipts = CopyOnWriteArrayList<String>()
        val engine = MockEngine { request ->
            val route = request.url.encodedPath
            if (route.endsWith("/opened")) receipts += "opened"
            if (route.endsWith("/acknowledgements")) receipts += "acknowledged"
            val state = receipts.lastOrNull() ?: "not_opened"
            val body = if (route.endsWith("/notice")) notice(state)
            else """{"sequence":1,"state":"$state"}"""
            respond(body, HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json"))
        }
        val membership = KtorManbitnaApi("https://manbitna.com/api/v1", engine, { "fictional-test-token" })
            .inbox.forMembership("guardian")
        val app = InstrumentationRegistry.getInstrumentation().targetContext
        val config = Configuration(app.resources.configuration).apply { setLocale(Locale.forLanguageTag("ar")) }
        val arabic = app.createConfigurationContext(config)
        val opened = arabic.getString(R.string.inbox_mark_opened)
        val acknowledge = arabic.getString(R.string.inbox_acknowledge)
        val acknowledged = arabic.getString(R.string.inbox_acknowledged)

        compose.setContent {
            CompositionLocalProvider(LocalContext provides arabic, LocalConfiguration provides config) {
                MbTheme(layoutDirection = LayoutDirection.Rtl) {
                    NoticeScreen(membership, "notice", "Africa/Algiers", Modifier, {}, {}, {}, {})
                }
            }
        }
        awaitText(opened)
        compose.onNodeWithText(exampleBody).assertIsDisplayed()
        compose.onNodeWithText(acknowledge).assertDoesNotExist()
        assertTrue(receipts.isEmpty())
        compose.onNodeWithText(opened).performScrollTo().performClick()
        awaitText(acknowledge)
        assertEquals(listOf("opened"), receipts.toList())
        compose.onNodeWithText(acknowledge).performScrollTo().performClick()
        awaitText(acknowledged)
        assertEquals(listOf("opened", "acknowledged"), receipts.toList())
    }

    @Test
    fun signedInLinkHandsTheExactAddressedRoleToNavigation() {
        val target = AtomicReference<Pair<String, String>?>()
        val engine = MockEngine { request ->
            assertEquals("Bearer guardian-session", request.headers[HttpHeaders.Authorization])
            assertEquals("/api/v1/inbox/links/$locator", request.url.encodedPath)
            respond(
                """{"membershipId":"$membershipId","noticeId":"$noticeId"}""",
                HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json"),
            )
        }
        val api = KtorManbitnaApi("https://manbitna.com/api/v1", engine, { "guardian-session" }).inbox
        compose.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                InboxLinkGate(api, locator, { member, notice -> target.set(member to notice) }, {}, {})
            }
        }
        compose.waitUntil(5_000) { target.get() != null }
        assertEquals(membershipId to noticeId, target.get())
    }

    private fun awaitText(text: String) {
        compose.waitUntil(5_000) { compose.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    }

    private fun notice(state: String) = """
        {
          "item":{"id":"$noticeId","sequence":1,"publishedAt":"2026-12-01T08:30:00Z",
            "summary":"$exampleBody","attribution":{"kind":"teacher","label":"أمينة بوزيد"},
            "flags":{"important":true,"requestAcknowledgement":true,"pinUntil":null},
            "classLabels":["الفوج B2"],"state":"$state","archived":false,"pinned":false,
            "correctedAt":null,"lastRemindedAt":null},
          "body":"$exampleBody","canOpen":${state == "not_opened"},"canAcknowledge":${state == "opened"},
          "replyChildren":[],"canReplyToOfficeWithoutChild":false
        }
    """.trimIndent()

    private companion object {
        const val exampleBody = "درس تجريبي 14:30 في الغرفة B2"
        const val membershipId = "00000000-0000-4000-8000-000000000001"
        const val noticeId = "00000000-0000-4000-8000-000000000002"
        const val locator = "AAAAAAAAQACAAAAAAAAAAQAAAAAAAEAAgAAAAAAAAAI"
    }
}
