package com.manbitna.app.inbox

import android.content.Context
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.inbox.generated.models.Selection
import com.manbitna.app.R
import com.manbitna.app.ui.Inviter
import com.manbitna.app.ui.LocalInviter
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import java.util.concurrent.CopyOnWriteArrayList
import javax.crypto.spec.SecretKeySpec
import kotlinx.coroutines.CompletableDeferred
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 005 FR-037 to FR-040: who a notice reaches is chosen, said and never nobody. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h2400dp-xxhdpi")
class NoticesReachPeopleTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val json = headersOf(HttpHeaders.ContentType, "application/json")
    private val calls = CopyOnWriteArrayList<String>()
    private val draft = "00000000-0000-4000-8000-000000000001"
    private val group = "6a0b0000-0000-4000-8000-000000000001"
    private val chosen = Selection(Selection.Mode.GROUPS, groupIds = setOf(group), groupRecipients = Selection.GroupRecipients.GUARDIANS)
    private var recipients = 0
    private var excluded = 3
    /** Holds the answer to the first save. */
    private var slow: CompletableDeferred<Unit>? = null

    private val school = MockEngine { request ->
        val route = request.url.encodedPath
        val asked = "${request.method.value} ${route.substringAfter("/inbox")}"
        if (request.method.value != "GET") calls += asked
        when {
            route.endsWith("/preview") -> respond(
                """{"schoolName":"مدرسة الأمل","classLabels":["الفوج أ"],"recipientCount":$recipients,"draftRevision":1,
                   "audienceDigest":"${"a".repeat(64)}"${if (excluded > 0) ""","excludedUnverifiedCount":$excluded""" else ""}}""",
                HttpStatusCode.OK, json,
            )
            route.endsWith("/publish") -> respond("""{"id":"$draft","sequence":1}""", HttpStatusCode.OK, json)
            route.endsWith("/options") -> respond(
                """{"schoolName":"مدرسة الأمل","groups":[{"id":"$group","label":"الفوج أ"}],"staff":[],"families":[],"nextCursor":null}""", HttpStatusCode.OK, json,
            )
            request.method.value == "PUT" -> respond(
                """{"id":"$draft","revision":2,"content":${Json.parseToJsonElement((request.body as TextContent).text).jsonObject["content"]}}""",
                HttpStatusCode.OK, json,
            )
            else -> {
                slow?.await()
                respond("""{"id":"$draft","revision":1,"content":${(request.body as TextContent).text}}""", HttpStatusCode.OK, json)
            }
        }
    }

    private val api = KtorManbitnaApi("https://manbitna.com/api/v1", school, { "fictional-test-token" })
    private fun recovery() = DraftRecovery(context, "t", "director", { SecretKeySpec(ByteArray(32) { 1 }, "AES") })
    private fun text(id: Int) = context.getString(id)
    private fun plural(id: Int, n: Int) = context.resources.getQuantityString(id, n, n)
    private fun await(text: String) =
        rule.waitUntil(15_000) { rule.onAllNodesWithText(text, substring = true).fetchSemanticsNodes().isNotEmpty() }
    private fun tap(text: String) = rule.onNodeWithText(text).performSemanticsAction(SemanticsActions.OnClick)

    private var open by mutableStateOf(true)
    private var published: String? = null
    private var verified = false

    private fun compose(selection: Selection? = null, teacher: Boolean = false) = rule.setContent {
        val scope = rememberCoroutineScope()
        val inviter = remember { Inviter(api, "director", scope) }
        MbTheme(layoutDirection = LayoutDirection.Rtl) {
            CompositionLocalProvider(LocalInviter provides inviter) {
                Box {
                    if (open) ComposeNoticeScreen(
                        remember { api.inbox.withSession("t").forMembership("director") }, remember { recovery() }, null, office = !teacher,
                        back = { open = false }, initialSelection = selection,
                        onVerify = { verified = true }.takeUnless { teacher }, onPublished = { published = it; open = false },
                    )
                    inviter.Host(null, listOf(5, 6))
                }
            }
        }
    }

    private fun writeAndReview() {
        rule.onAllNodes(hasSetTextAction())[1].performTextInput("اجتماع يوم الخميس")
        tap(text(R.string.inbox_review_action))
        await(text(R.string.inbox_publish))
    }

    @Test
    fun aNoticeForNobodyIsNotSentAndSaysWhy() {
        compose(chosen)
        writeAndReview()
        rule.onNodeWithText(text(R.string.inbox_audience_nobody)).assertIsDisplayed()
        rule.onNodeWithText(plural(R.plurals.inbox_excluded_unverified, 3)).assertIsDisplayed()
        rule.onNodeWithText(text(R.string.inbox_publish)).assertIsNotEnabled()
        tap(text(R.string.inbox_verify_guardians))
        rule.runOnIdle { assertTrue(verified) }
        assertTrue(calls.none { it.endsWith("/publish") })
    }

    @Test
    fun aTeacherSeesTheCountLeftOutWithoutTheWayToVerify() {
        recipients = 2
        compose(chosen, teacher = true)
        writeAndReview()
        rule.onNodeWithText(plural(R.plurals.inbox_excluded_unverified, 3)).assertIsDisplayed()
        rule.onNodeWithText(text(R.string.inbox_verify_guardians)).assertDoesNotExist()
        rule.onNodeWithText(text(R.string.inbox_publish)).assertIsEnabled()
    }

    @Test
    fun theReviewNamesTheAudienceAndSendingSaysToHowMany() {
        recipients = 4
        excluded = 0
        compose(chosen)
        writeAndReview()
        rule.onNodeWithText("${text(R.string.inbox_guardians)} · الفوج أ", substring = true).assertIsDisplayed()
        tap(text(R.string.inbox_publish))
        await(plural(R.plurals.inbox_sent_to, 4))
        rule.runOnIdle { assertEquals(draft, published) }
    }

    @Test
    fun aNewComposerHasNoAudienceAndSavesNothingWhenLeft() {
        compose()
        rule.onNodeWithText(text(R.string.inbox_choose_recipients)).assertIsDisplayed()
        rule.onNodeWithText(text(R.string.inbox_review_action)).assertIsNotEnabled()
        // An audience without a word is still no notice.
        tap(text(R.string.inbox_audience))
        rule.onNodeWithText(text(R.string.inbox_choose_one_class)).assertExists()
        rule.onNodeWithText(text(R.string.inbox_confirm_selection)).assertIsNotEnabled()
        await("الفوج أ")
        tap("الفوج أ")
        // FR-038: choosing a class is enough, its guardians are who receive it.
        tap(text(R.string.inbox_confirm_selection))
        await("${text(R.string.inbox_guardians)} · الفوج أ")
        rule.mainClock.advanceTimeBy(2_000)
        rule.waitForIdle()
        assertTrue("no draft before a word is written: $calls", calls.isEmpty())
    }

    @Test
    fun whatIsTypedWhileTheNoticeIsSavedIsNotLost() {
        slow = CompletableDeferred()
        compose(chosen)
        val field = rule.onAllNodes(hasSetTextAction())[1]
        field.performTextInput("اجتماع")
        rule.waitUntil(15_000) { calls.size == 1 }
        field.performTextInput(" يوم الخميس")
        requireNotNull(slow).complete(Unit)
        rule.waitUntil(15_000) { calls.size == 2 }
        rule.waitForIdle()
        assertEquals("اجتماع يوم الخميس", field.fetchSemanticsNode().config[SemanticsProperties.EditableText].text)
        assertEquals(listOf("POST /drafts", "PUT /drafts/$draft"), calls.toList())
    }

    @Test
    fun closingWithTextKeepsItInTheDraftsAndSaysSo() {
        compose(chosen)
        rule.mainClock.autoAdvance = false
        rule.onAllNodes(hasSetTextAction())[1].performTextInput("اجتماع يوم الخميس")
        rule.mainClock.advanceTimeBy(100)
        assertTrue(calls.isEmpty())
        // Back before the text was saved by itself.
        rule.runOnUiThread { rule.activityBack() }
        rule.mainClock.autoAdvance = true
        await(text(R.string.inbox_draft_kept))
        assertEquals(listOf("POST /drafts"), calls.toList())
        assertNull("the next composer starts empty", recovery().load(null))
    }

    private fun androidx.compose.ui.test.junit4.ComposeContentTestRule.activityBack() {
        val dialog = org.robolectric.shadows.ShadowDialog.getLatestDialog() as androidx.activity.ComponentDialog
        dialog.onBackPressedDispatcher.onBackPressed()
    }
}
