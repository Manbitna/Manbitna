package com.manbitna.app.inbox

import android.content.Context
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.inbox.InboxApi
import com.manbitna.app.R
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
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
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * 015 FR-026 on the notice screen, on the JVM: looking at a notice records its opening by itself,
 * exactly once; acknowledging is one explicit tap; a recreated screen does not send a confirmed
 * opening again, and sends one that was still out again. Mirrors `InboxFlowTest` (device).
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class NoticeOpeningRobolectricTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val acknowledge get() = context.getString(R.string.inbox_acknowledge)
    private val acknowledged get() = context.getString(R.string.inbox_acknowledged)

    @Test
    fun noticeIsOpenedByViewingItAndAcknowledgedByOneExplicitTap() {
        val receipts = CopyOnWriteArrayList<String>()
        val reads = AtomicInteger()
        rule.setContent { notice(membership(school(receipts, "not_opened", reads = reads))) }

        // The opening is recorded by viewing; the second read is the reload that follows its receipt.
        rule.waitUntil(5_000) { reads.get() >= 2 }
        awaitText(EXAMPLE_BODY)
        rule.onNodeWithText(EXAMPLE_BODY).assertIsDisplayed()
        assertEquals("opened once, without a tap", listOf("opened"), receipts.toList())
        rule.onNodeWithText(acknowledged).assertDoesNotExist()

        awaitText(acknowledge)
        rule.onNodeWithText(acknowledge).performScrollTo().performClick()
        awaitText(acknowledged)
        assertEquals(listOf("opened", "acknowledged"), receipts.toList())
        rule.onNodeWithText(acknowledge).assertDoesNotExist()
    }

    @Test
    fun anAlreadyOpenedNoticeIsNotOpenedAgainAndAcknowledgesInOneTap() {
        val receipts = CopyOnWriteArrayList<String>()
        val sent = AtomicInteger()
        rule.setContent { notice(membership(school(receipts, "opened", openingRequests = sent))) }

        awaitText(acknowledge)
        // Bounded wait for an opening request that must not come: the school already has the opening.
        val repeated = runCatching { rule.waitUntil(1_000) { sent.get() > 0 } }
        assertTrue("an opening was sent for a notice that is already opened", repeated.isFailure)
        rule.onNodeWithText(acknowledge).performScrollTo().performClick()
        awaitText(acknowledged)
        assertEquals(listOf("acknowledged"), receipts.toList())
    }

    @Test
    fun aNoticeThatDoesNotAskForAcknowledgementIsOpenedAndOffersNone() {
        val receipts = CopyOnWriteArrayList<String>()
        val reads = AtomicInteger()
        rule.setContent {
            notice(membership(school(receipts, "not_opened", asksAcknowledgement = false, reads = reads)))
        }

        // The second read is the reload that follows the confirmed opening.
        rule.waitUntil(5_000) { reads.get() >= 2 }
        // The request arriving is not yet the screen showing its answer.
        awaitText(EXAMPLE_BODY)
        assertEquals(listOf("opened"), receipts.toList())
        rule.onNodeWithText(EXAMPLE_BODY).assertIsDisplayed()
        rule.onNodeWithText(acknowledge).assertDoesNotExist()
    }

    @Test
    fun recreatingTheScreenDoesNotSendAConfirmedOpeningAgain() {
        val receipts = CopyOnWriteArrayList<String>()
        val reads = AtomicInteger()
        val sent = AtomicInteger()
        // A read model that is slow to show the opening: the notice still reads "not opened" after the receipt.
        val membership = membership(
            school(receipts, "not_opened", followsReceipts = false, reads = reads, openingRequests = sent),
        )
        val restoration = StateRestorationTester(rule)

        restoration.setContent { notice(membership) }
        rule.waitUntil(5_000) { reads.get() >= 2 }
        assertEquals("opened once", 1, sent.get())

        restoration.emulateSavedInstanceStateRestore()
        rule.waitUntil(5_000) { reads.get() >= 3 }
        rule.waitForIdle()
        val repeated = runCatching { rule.waitUntil(1_000) { sent.get() > 1 } }
        assertTrue("the confirmed opening was sent again: ${sent.get()} requests", repeated.isFailure)
        assertEquals(listOf("opened"), receipts.toList())
    }

    @Test
    fun anOpeningThatWasInFlightWhenTheScreenWasRecreatedIsSentAgain() {
        val receipts = CopyOnWriteArrayList<String>()
        val sent = AtomicInteger()
        val membership = membership(
            school(receipts, "not_opened", openingRequests = sent, dropsFirstOpening = true),
        )
        val restoration = StateRestorationTester(rule)

        restoration.setContent { notice(membership) }
        rule.waitUntil(5_000) { sent.get() == 1 }
        assertTrue("nothing was confirmed yet", receipts.isEmpty())

        restoration.emulateSavedInstanceStateRestore()

        // The recreated screen sends the opening again and the school records it once.
        rule.waitUntil(5_000) { receipts.size == 1 }
        assertEquals("sent again after the recreation", 2, sent.get())
        assertEquals("the school records one opening", listOf("opened"), receipts.toList())
        awaitText(acknowledge)
    }

    /** Issue 172 item 13: one child is not a choice, and a note carries its own date. */
    @Test
    fun oneChildIsNotAChoiceAndANoteShowsOneDate() {
        val ways = androidx.compose.runtime.mutableStateOf(0)
        val one = membership(school(CopyOnWriteArrayList(), "acknowledged", children = """{"id":"c1","label":"إلياس عمراني"}"""))
        val two = membership(school(CopyOnWriteArrayList(), "acknowledged", children = """{"id":"c1","label":"إلياس عمراني"},{"id":"c2","label":"سلمى عمراني"}"""))
        rule.setContent {
            androidx.compose.runtime.key(ways.value) {
                MbTheme(layoutDirection = LayoutDirection.Rtl) {
                    when (ways.value) {
                        0 -> NoticeScreen(one, "one", "Africa/Algiers", Modifier, {}, {}, {}, {})
                        1 -> NoticeScreen(two, "two", "Africa/Algiers", Modifier, {}, {}, {}, {})
                        else -> NoticeScreen(one, "note", "Africa/Algiers", Modifier, {}, {}, {}, {}, body = { androidx.compose.material3.Text("نص الملاحظة") })
                    }
                }
            }
        }
        fun shown(text: String) = rule.onAllNodesWithText(text, substring = true).fetchSemanticsNodes().size
        awaitText(EXAMPLE_BODY)
        assertEquals(0, shown("إلياس عمراني"))
        assertEquals("a notice keeps its date", 1, shown("09:30"))
        ways.value = 1
        awaitText(context.getString(R.string.inbox_private_reply))
        rule.onNodeWithText(context.getString(R.string.inbox_private_reply)).performClick()
        awaitText("سلمى عمراني")
        assertEquals(1, shown("إلياس عمراني"))
        ways.value = 2
        awaitText("نص الملاحظة")
        assertEquals("the note's own date only", 0, shown("09:30"))
    }

    @androidx.compose.runtime.Composable
    private fun notice(membership: InboxApi.Membership) {
        MbTheme(layoutDirection = LayoutDirection.Rtl) {
            NoticeScreen(membership, "notice", "Africa/Algiers", Modifier, {}, {}, {}, {})
        }
    }

    private fun awaitText(text: String) {
        rule.waitUntil(5_000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    }

    private fun membership(engine: MockEngine): InboxApi.Membership =
        KtorManbitnaApi("https://manbitna.com/api/v1", engine, { "fictional-test-token" }).inbox.forMembership("guardian")

    /**
     * A school that records what it is sent. A receipt is always answered as a receipt; with
     * [followsReceipts] false the notice keeps reading as it did. The school records an opening once
     * however often it is sent: [receipts] is that record, [openingRequests] counts what reached it.
     * With [dropsFirstOpening] the first opening request never gets an answer.
     */
    private fun school(
        receipts: MutableList<String>,
        initial: String,
        asksAcknowledgement: Boolean = true,
        followsReceipts: Boolean = true,
        reads: AtomicInteger = AtomicInteger(),
        openingRequests: AtomicInteger = AtomicInteger(),
        dropsFirstOpening: Boolean = false,
        children: String = "",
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
                    respond(noticeJson(state.get(), asksAcknowledgement, children), HttpStatusCode.OK, json)
                }
            }
        }
    }

    private fun noticeJson(state: String, asksAcknowledgement: Boolean, children: String) = """
        {
          "item":{"id":"$NOTICE_ID","sequence":1,"publishedAt":"2026-12-01T08:30:00Z",
            "summary":"$EXAMPLE_BODY","attribution":{"kind":"teacher","label":"أمينة بوزيد"},
            "flags":{"important":true,"requestAcknowledgement":$asksAcknowledgement,"pinUntil":null},
            "classLabels":["الفوج B2"],"state":"$state","archived":false,"pinned":false,
            "correctedAt":null,"lastRemindedAt":null},
          "body":"$EXAMPLE_BODY","canOpen":${state == "not_opened"},
          "canAcknowledge":${asksAcknowledgement && state != "acknowledged"},
          "replyChildren":[$children],"canReplyToOfficeWithoutChild":false
        }
    """.trimIndent()

    private companion object {
        const val EXAMPLE_BODY = "درس تجريبي 14:30 في الغرفة B2"
        const val NOTICE_ID = "00000000-0000-4000-8000-000000000002"
    }
}
