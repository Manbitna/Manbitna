package com.manbitna.app.inbox

import android.content.Context
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.printToString
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.app.R
import com.manbitna.app.home.LocalScreenDraft
import com.manbitna.app.home.ScreenDraftOwner
import com.manbitna.app.home.ScopedEntryDrafts
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import java.util.concurrent.CopyOnWriteArrayList
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 005 FR-015, FR-042 to FR-044: replies are neither lost nor sent twice, and a thread reads as a conversation. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h1600dp-xxhdpi")
class PrivateThreadsTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val json = headersOf(HttpHeaders.ContentType, "application/json")
    private val notice = "00000000-0000-4000-8000-000000000002"
    private val thread = "00000000-0000-4000-8000-000000000003"
    private val child = "00000000-0000-4000-8000-000000000004"
    private val sent = CopyOnWriteArrayList<String>()
    private val keys = CopyOnWriteArrayList<String>()
    private var fails = false
    private var answered = false
    private var office = false

    private val school = MockEngine { request ->
        val route = request.url.encodedPath
        val post = request.method.value != "GET"
        if (post && fails) return@MockEngine respond("{}", HttpStatusCode.ServiceUnavailable, json)
        if (post) {
            sent += (request.body as? TextContent)?.text.orEmpty()
            keys += request.headers["Idempotency-Key"].orEmpty()
        }
        when {
            post -> { answered = true; respond("""{"id":"$thread"}""", HttpStatusCode.OK, json) }
            route.endsWith("/options") -> respond(
                """{"schoolName":"مدرسة الأمل","groups":[],"families":[],"nextCursor":null,"staff":[
                   {"membershipId":"00000000-0000-4000-8000-00000000000a","personId":"$child","role":"administrator","label":"سلمى مراد"},
                   {"membershipId":"00000000-0000-4000-8000-00000000000b","personId":"$notice","role":"teacher","label":"كريم زروقي"}]}""", HttpStatusCode.OK, json,
            )
            "/threads/" in route -> respond(threadJson(), HttpStatusCode.OK, json)
            else -> respond(noticeJson(), HttpStatusCode.OK, json)
        }
    }

    private fun noticeJson() = """
        {"item":{"id":"$notice","sequence":1,"publishedAt":"2026-12-01T08:30:00Z","summary":"نص الإعلان","attribution":{"kind":"office","label":"إدارة المدرسة"},
          "flags":{"important":false,"requestAcknowledgement":false,"pinUntil":null},"classLabels":[],"state":"opened","archived":false},
         "body":"نص الإعلان","canOpen":false,"canAcknowledge":false,"canReplyToOfficeWithoutChild":false,
         "replyChildren":[{"id":"$child","label":"ياسين"}],
         "replyThreads":[${if (answered) """{"childId":"$child","threadId":"$thread"}""" else ""}]}"""

    private fun threadJson() = """
        {"thread":{"id":"$thread","label":"إدارة المدرسة","detail":"ردّ خاص · الاجتماع · بخصوص ياسين","sentByViewer":${!office},"state":"open",
          "updatedAt":"2026-12-01T10:00:00Z","canReply":true,"canAssign":$office,"canResolve":$office
          ${if (office) ""","assignee":{"membershipId":"00000000-0000-4000-8000-00000000000a","name":"سلمى مراد"}""" else ""}},
         "items":[
          {"kind":"message","at":"2026-12-01T10:00:00Z","actor":"إدارة المدرسة","mine":false,"text":"أهلًا بكم"},
          {"kind":"message","at":"2026-12-01T09:00:00Z","actor":"نادية","mine":true,"text":"متى الاجتماع؟"}],
         "nextCursor":null}"""

    private val membership = KtorManbitnaApi("https://manbitna.com/api/v1", school, { "fictional-test-token" }).inbox.forMembership("guardian")
    private var opened: String? = null
    private fun text(id: Int) = context.getString(id)
    private fun await(text: String) = try {
        rule.waitUntil(15_000) { rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty() }
    } catch (late: androidx.compose.ui.test.ComposeTimeoutException) {
        throw AssertionError("«$text» never came:\n" + rule.onAllNodes(androidx.compose.ui.test.isRoot()).printToString(), late)
    }
    private fun tap(text: String) = rule.onNodeWithText(text).performSemanticsAction(SemanticsActions.OnClick)
    private fun typed() = rule.onAllNodes(hasSetTextAction()).fetchSemanticsNodes().last().config.getOrNull(SemanticsProperties.EditableText)?.text

    private fun show(content: @androidx.compose.runtime.Composable () -> Unit) = rule.setContent {
        val drafts = remember { ScreenDraftOwner(ScopedEntryDrafts().also { it.selectScope("s") }, "s", 1) }
        MbTheme(layoutDirection = LayoutDirection.Rtl) { CompositionLocalProvider(LocalScreenDraft provides drafts) { content() } }
    }

    @Test
    fun aReplyThatFailsKeepsItsTextAndTheNextOneOpensTheConversation() {
        show { NoticeScreen(membership, notice, "Africa/Algiers", Modifier, {}, {}, {}, { opened = it }) }
        await(text(R.string.inbox_private_reply))
        tap(text(R.string.inbox_private_reply))
        rule.onAllNodes(hasSetTextAction())[1].performTextInput("سنحضر")
        fails = true
        tap(text(R.string.inbox_send))
        await(text(R.string.sync_retry))
        assertEquals("the text survives a failed send", "سنحضر", typed())
        fails = false
        tap(text(R.string.inbox_send))
        // FR-042: the notice then offers the conversation, not an empty form to send again.
        await(text(R.string.inbox_open_thread))
        assertEquals(thread, opened)
        assertEquals(1, sent.size)
        rule.onNodeWithText(text(R.string.inbox_private_reply)).assertDoesNotExist()
        opened = null
        tap(text(R.string.inbox_open_thread))
        rule.runOnIdle { assertEquals(thread, opened) }
    }

    @Test
    fun aThreadReadsOldestFirstAndASecondMessageEmptiesTheBox() {
        show { ThreadScreen(membership, thread, false, false, false, "Africa/Algiers", Modifier) {} }
        await("متى الاجتماع؟")
        rule.onNodeWithText("ردّ خاص · الاجتماع · بخصوص ياسين").assertIsDisplayed()
        rule.onNodeWithText(text(R.string.inbox_thread_sent_office)).assertIsDisplayed()
        val first = rule.onNodeWithText("متى الاجتماع؟").fetchSemanticsNode().boundsInRoot.top
        assertTrue(first < rule.onNodeWithText("أهلًا بكم").fetchSemanticsNode().boundsInRoot.top)

        rule.onAllNodes(hasSetTextAction())[0].performTextInput("شكرًا")
        fails = true
        rule.onNodeWithContentDescription(text(R.string.inbox_send)).performSemanticsAction(SemanticsActions.OnClick)
        await(text(R.string.sync_retry))
        assertEquals("شكرًا", typed())
        fails = false
        rule.onNodeWithContentDescription(text(R.string.inbox_send)).performSemanticsAction(SemanticsActions.OnClick)
        rule.waitUntil(15_000) { sent.size == 1 && rule.onAllNodes(hasSetTextAction()).fetchSemanticsNodes().isNotEmpty() && typed().isNullOrEmpty() }
    }

    @Test
    fun theCurrentAssigneeIsShownAndNobodyIsChosenBeforeThePerson() {
        office = true
        show { ThreadScreen(membership, thread, false, false, true, "Africa/Algiers", Modifier) {} }
        await("متى الاجتماع؟")
        rule.onNodeWithContentDescription(text(R.string.nav_more)).performSemanticsAction(SemanticsActions.OnClick)
        tap(text(R.string.inbox_assign))
        await(context.getString(R.string.inbox_current_assignee, "سلمى مراد"))
        await("كريم زروقي")
        // The person already in charge is not a choice, so assigning without a change is impossible.
        rule.onNodeWithText("سلمى مراد").assertDoesNotExist()
        rule.onNodeWithText(text(R.string.inbox_assign)).assertIsNotEnabled()
        tap("كريم زروقي")
        rule.onNodeWithText(text(R.string.inbox_assign)).assertIsEnabled()
    }
}
