package com.manbitna.app.inbox

import android.content.Context
import android.content.res.Configuration
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.inbox.InboxApi
import com.manbitna.app.BuildConfig
import com.manbitna.app.R
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import java.util.Locale
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference
import kotlinx.coroutines.awaitCancellation
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class InboxFlowTest {
    @get:Rule val compose = createComposeRule()

    @Test
    fun notificationCategoryChoiceIsSavedAndMandatoryHasNoSwitch() {
        val enabled = AtomicBoolean(true)
        val writes = AtomicInteger()
        val engine = MockEngine { request ->
            val path = request.url.encodedPath
            val body = if (path.endsWith("/notification-preferences")) {
                if (request.method.value == "PUT") {
                    enabled.set(false)
                    writes.incrementAndGet()
                }
                """{"categories":[{"category":"essential_notices","mandatory":true,"enabled":true,"emailEnabled":false},{"category":"school_notices","mandatory":false,"enabled":${enabled.get()},"emailEnabled":false}],"emailAvailable":true}"""
            } else {
                """{"emailEnabled":false,"pushRegistered":false,"webPushPublicKey":null,"demo":${BuildConfig.INBOX_DEMO}}"""
            }
            respond(body, HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json"))
        }
        val arabic = arabicContext()
        val optional = arabic.getString(R.string.notification_category_school_notices)
        val required = arabic.getString(R.string.notification_category_essential_notices)
        compose.setContent {
            val registryOwner = requireNotNull(LocalActivityResultRegistryOwner.current)
            CompositionLocalProvider(
                LocalContext provides arabic,
                LocalConfiguration provides arabic.resources.configuration,
                LocalActivityResultRegistryOwner provides registryOwner,
            ) {
                MbTheme(layoutDirection = LayoutDirection.Rtl) {
                    NotificationPreferencesScreen(membership(engine), "guardian", "fictional-test-token", Modifier) {}
                }
            }
        }
        awaitText(optional)
        compose.onNodeWithText(required).assertIsDisplayed()
        val push = arabic.getString(R.string.notification_channel_push)
        val requiredMark = arabic.getString(R.string.notification_category_required)
        compose.onNodeWithContentDescription("$push, $required, $requiredMark").assertIsNotEnabled()
        compose.onNodeWithContentDescription("$push, $optional").performScrollTo().performClick()
        compose.waitUntil(5_000) { writes.get() == 1 }
        assertEquals(false, enabled.get())
    }


    /**
     * 015 FR-026. Looking at a notice is what records that it was opened: no tap, and nothing on
     * the screen offers one. Acknowledging stays a separate, deliberate tap that is recorded once.
     */
    @Test
    fun arabicNoticeIsOpenedByViewingItAndAcknowledgedByOneExplicitTap() {
        val receipts = CopyOnWriteArrayList<String>()
        val reads = AtomicInteger()
        val arabic = arabicContext()
        val acknowledge = arabic.getString(R.string.inbox_acknowledge)
        val acknowledged = arabic.getString(R.string.inbox_acknowledged)

        compose.setContent { arabicNotice(arabic, membership(noticeServer(receipts, "not_opened", reads = reads))) }

        // The opening is recorded by viewing; the second read is the reload that follows its receipt.
        compose.waitUntil(5_000) { reads.get() >= 2 }
        compose.waitForIdle()
        compose.onNodeWithText(exampleBody).assertIsDisplayed()
        assertEquals("opened once, without a tap", listOf("opened"), receipts.toList())
        compose.onNodeWithText(acknowledged).assertDoesNotExist()

        awaitText(acknowledge)
        compose.onNodeWithText(acknowledge).performScrollTo().performClick()
        awaitText(acknowledged)
        assertEquals("one acknowledgement after the opening", listOf("opened", "acknowledged"), receipts.toList())
        compose.onNodeWithText(acknowledge).assertDoesNotExist()
    }

    @Test
    fun anAlreadyOpenedNoticeIsNotOpenedAgainAndAcknowledgesInOneTap() {
        val receipts = CopyOnWriteArrayList<String>()
        val sent = AtomicInteger()
        val arabic = arabicContext()
        val acknowledge = arabic.getString(R.string.inbox_acknowledge)
        val acknowledged = arabic.getString(R.string.inbox_acknowledged)

        compose.setContent { arabicNotice(arabic, membership(noticeServer(receipts, "opened", openingRequests = sent))) }

        awaitText(acknowledge)
        // Bounded wait for an opening request that must not come: the school already has the opening.
        val repeated = runCatching { compose.waitUntil(1_000) { sent.get() > 0 } }
        assertTrue("an opening was sent for a notice that is already opened", repeated.isFailure)
        compose.onNodeWithText(acknowledge).performScrollTo().performClick()
        awaitText(acknowledged)
        assertEquals(listOf("acknowledged"), receipts.toList())
    }

    @Test
    fun aNoticeThatDoesNotAskForAcknowledgementIsOpenedAndOffersNone() {
        val receipts = CopyOnWriteArrayList<String>()
        val reads = AtomicInteger()
        val arabic = arabicContext()
        val acknowledge = arabic.getString(R.string.inbox_acknowledge)

        compose.setContent {
            arabicNotice(arabic, membership(noticeServer(receipts, "not_opened", asksAcknowledgement = false, reads = reads)))
        }

        // The second read is the reload that follows the confirmed opening.
        compose.waitUntil(5_000) { reads.get() >= 2 }
        compose.waitForIdle()
        assertEquals(listOf("opened"), receipts.toList())
        compose.onNodeWithText(exampleBody).assertIsDisplayed()
        compose.onNodeWithText(acknowledge).assertDoesNotExist()
    }

    /**
     * A rotation, or the process coming back, shows the same notice again. An opening the school
     * already confirmed is not sent again, even while the notice still reads "not opened".
     */
    @Test
    fun recreatingTheScreenDoesNotSendAConfirmedOpeningAgain() {
        val receipts = CopyOnWriteArrayList<String>()
        val reads = AtomicInteger()
        val sent = AtomicInteger()
        val arabic = arabicContext()
        // A read model that is slow to show the opening: the notice still reads "not opened" after the receipt.
        val membership = membership(
            noticeServer(receipts, "not_opened", followsReceipts = false, reads = reads, openingRequests = sent),
        )
        val restoration = StateRestorationTester(compose)

        restoration.setContent { arabicNotice(arabic, membership) }
        // The second read is the reload that follows a confirmed receipt: the opening is committed.
        compose.waitUntil(5_000) { reads.get() >= 2 }
        assertEquals("opened once", 1, sent.get())

        restoration.emulateSavedInstanceStateRestore()
        // The recreated screen reads the notice again; it still says "not opened".
        compose.waitUntil(5_000) { reads.get() >= 3 }
        compose.waitForIdle()
        // Bounded wait for a second request that must not come.
        val repeated = runCatching { compose.waitUntil(1_000) { sent.get() > 1 } }
        assertTrue("the confirmed opening was sent again: ${sent.get()} requests", repeated.isFailure)
        assertEquals(listOf("opened"), receipts.toList())
    }

    /**
     * An opening that was still out when the screen was recreated never reached the school, so the
     * recreated screen sends it again: it is not lost, and the school records it once.
     */
    @Test
    fun anOpeningThatWasInFlightWhenTheScreenWasRecreatedIsSentAgain() {
        val receipts = CopyOnWriteArrayList<String>()
        val sent = AtomicInteger()
        val arabic = arabicContext()
        val acknowledge = arabic.getString(R.string.inbox_acknowledge)
        // The first opening request never gets an answer, as when the connection drops with the screen.
        val membership = membership(
            noticeServer(receipts, "not_opened", openingRequests = sent, dropsFirstOpening = true),
        )
        val restoration = StateRestorationTester(compose)

        restoration.setContent { arabicNotice(arabic, membership) }
        compose.waitUntil(5_000) { sent.get() == 1 }
        assertTrue("nothing was confirmed yet", receipts.isEmpty())

        restoration.emulateSavedInstanceStateRestore()

        // The recreated screen sends the opening again and the school records it once.
        compose.waitUntil(5_000) { receipts.size == 1 }
        assertEquals("sent again after the recreation", 2, sent.get())
        assertEquals("the school records one opening", listOf("opened"), receipts.toList())
        awaitText(acknowledge)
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
                InboxLinkGate(api, locator, { member, route -> target.set(member to requireNotNull(route.id)) }, {}, {})
            }
        }
        compose.waitUntil(5_000) { target.get() != null }
        assertEquals(membershipId to noticeId, target.get())
    }

    private fun awaitText(text: String) {
        compose.waitUntil(5_000) { compose.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    }

    private fun arabicContext(): Context {
        val app = InstrumentationRegistry.getInstrumentation().targetContext
        val config = Configuration(app.resources.configuration).apply { setLocale(Locale.forLanguageTag("ar")) }
        return app.createConfigurationContext(config)
    }

    @Composable
    private fun arabicNotice(arabic: Context, membership: InboxApi.Membership) {
        CompositionLocalProvider(LocalContext provides arabic, LocalConfiguration provides arabic.resources.configuration) {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                NoticeScreen(membership, "notice", "Africa/Algiers", Modifier, {}, {}, {}, {})
            }
        }
    }

    private fun membership(engine: MockEngine): InboxApi.Membership =
        KtorManbitnaApi("https://manbitna.com/api/v1", engine, { "fictional-test-token" }).inbox.forMembership("guardian")

    /**
     * A school that records what it is sent. A receipt is always answered as a receipt; with
     * [followsReceipts] false the notice keeps reading as it did, like a read model that is slow to
     * show it. The school records an opening once however often it is sent: [receipts] is that
     * record, [openingRequests] counts what reached it, [reads] counts the notice reads. With
     * [dropsFirstOpening] the first opening request never gets an answer, as when the connection
     * drops with the screen.
     */
    private fun noticeServer(
        receipts: MutableList<String>,
        initial: String,
        asksAcknowledgement: Boolean = true,
        followsReceipts: Boolean = true,
        reads: AtomicInteger = AtomicInteger(),
        openingRequests: AtomicInteger = AtomicInteger(),
        dropsFirstOpening: Boolean = false,
    ): MockEngine {
        val state = AtomicReference(initial)
        val recordedOpening = AtomicBoolean(initial != "not_opened")
        val json = headersOf(HttpHeaders.ContentType, "application/json")
        return MockEngine { request ->
            val route = request.url.encodedPath
            when {
                route.endsWith("/opened") -> {
                    if (openingRequests.incrementAndGet() == 1 && dropsFirstOpening) awaitCancellation()
                    if (recordedOpening.compareAndSet(false, true)) receipts += "opened"
                    if (followsReceipts) state.updateAndGet { if (it == "not_opened") "opened" else it }
                    respond("""{"sequence":1,"state":"opened"}""", HttpStatusCode.OK, json)
                }
                route.endsWith("/acknowledgements") -> {
                    receipts += "acknowledged"
                    if (followsReceipts) state.set("acknowledged")
                    respond("""{"sequence":1,"state":"acknowledged"}""", HttpStatusCode.OK, json)
                }
                else -> {
                    reads.incrementAndGet()
                    respond(notice(state.get(), asksAcknowledgement), HttpStatusCode.OK, json)
                }
            }
        }
    }

    /**
     * The notice as the school sends it: it can be opened until it is, and, when acknowledgement was
     * asked for, acknowledged until it is. One acknowledgement also records a missing opening, so it
     * does not wait for one (015 FR-026).
     */
    private fun notice(state: String, asksAcknowledgement: Boolean) = """
        {
          "item":{"id":"$noticeId","sequence":1,"publishedAt":"2026-12-01T08:30:00Z",
            "summary":"$exampleBody","attribution":{"kind":"teacher","label":"أمينة بوزيد"},
            "flags":{"important":true,"requestAcknowledgement":$asksAcknowledgement,"pinUntil":null},
            "classLabels":["الفوج B2"],"state":"$state","archived":false,"pinned":false,
            "correctedAt":null,"lastRemindedAt":null},
          "body":"$exampleBody","canOpen":${state == "not_opened"},
          "canAcknowledge":${asksAcknowledgement && state != "acknowledged"},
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
