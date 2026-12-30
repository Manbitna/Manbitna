package com.manbitna.app.inbox

import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import java.util.concurrent.CopyOnWriteArrayList
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 037 T054 (FR-021): the link gate hands a staff alert to the registry, and notice links stay as they were. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class StaffAlertLinkTest {
    @get:Rule
    val rule = createComposeRule()

    private val opened = CopyOnWriteArrayList<String>()

    private fun gate(body: String) {
        val api = KtorManbitnaApi(
            "https://manbitna.com/api/v1",
            MockEngine { respond(body, HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json")) },
            { "fictional-test-token" },
        ).inbox.withSession("t")
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                InboxLinkGate(
                    api, "locator", { m, route -> opened += "notice:$m:${route.id}:${route.page}" }, {}, {},
                    onOpenStaffAlert = { m, route, id -> opened += "alert:$m:$route:$id" },
                )
            }
        }
        rule.waitUntil(5_000) { opened.isNotEmpty() }
    }

    @Test
    fun aStaffAlertLinkWithoutNoticeIdGoesToTheRegistryWithItsRouteAndId() {
        gate("""{"membershipId":"m1","staffAlert":{"route":"some_route","id":"a1"}}""")
        assertEquals(listOf("alert:m1:some_route:a1"), opened.toList())
    }

    @Test
    fun aNoticeLinkIsUnchanged() {
        gate("""{"membershipId":"m1","noticeId":"n1","childItem":null}""")
        // A normal notice opens in the inbox.
        assertEquals(listOf("notice:m1:n1:Inbox"), opened.toList())
    }

    @Test
    fun aChildItemLinkStillOpensOutsideTheInbox() {
        gate("""{"membershipId":"m1","noticeId":"n1","childItem":{"studentId":"s1","itemType":"test_item"}}""")
        assertEquals(listOf("notice:m1:n1:ChildItem"), opened.toList())
    }

    @Test
    fun anotherMembershipWaitsForConfirmationBeforeSwitching() {
        val api = KtorManbitnaApi(
            "https://manbitna.com/api/v1",
            MockEngine {
                respond(
                    """{"membershipId":"m2","noticeId":"n1","childItem":null}""",
                    HttpStatusCode.OK,
                    headersOf(HttpHeaders.ContentType, "application/json"),
                )
            },
            { "fictional-test-token" },
        ).inbox.withSession("t")
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                InboxLinkGate(
                    api, "locator", { m, route -> opened += "notice:$m:${route.id}:${route.page}" }, {}, {},
                    activeMembershipId = "m1",
                )
            }
        }
        rule.waitForIdle()
        assertEquals(emptyList<String>(), opened.toList())
    }
}
