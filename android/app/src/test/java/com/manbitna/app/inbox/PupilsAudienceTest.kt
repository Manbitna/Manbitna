package com.manbitna.app.inbox

import android.content.Context
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.performClick
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.printToString
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.app.R
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.HttpRequestData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import java.util.concurrent.CopyOnWriteArrayList
import javax.crypto.spec.SecretKeySpec
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 005 T075 (FR-029, FR-030): a selected-pupils draft is read-only in the composer and is saved back as it came. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h2400dp-xxhdpi")
class PupilsAudienceTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val json = headersOf(HttpHeaders.ContentType, "application/json")
    private val writes = CopyOnWriteArrayList<String>()
    private val pupil1 = "00000000-0000-4000-8000-000000000011"
    private val pupil2 = "00000000-0000-4000-8000-000000000012"
    private val draftId = "00000000-0000-4000-8000-000000000001"

    private fun draft(body: String, revision: Int) =
        """{"id":"$draftId","revision":$revision,"content":{"body":"$body",
           "selection":{"mode":"pupils","studentIds":["$pupil1","$pupil2"]},
           "flags":{"important":false,"requestAcknowledgement":false,"pinUntil":null}}}"""

    private val school = MockEngine { request: HttpRequestData ->
        val route = request.url.encodedPath
        when {
            route.endsWith("/preview") -> respond(
                """{"schoolName":"مدرسة الأمل","classLabels":[],"recipientCount":3,"draftRevision":1,"audienceDigest":"${"a".repeat(64)}",
                   "pupils":[{"studentId":"$pupil1","label":"ياسين بن علي","recipientCount":2,"flagged":false},
                             {"studentId":"$pupil2","label":"مريم سالم","recipientCount":1,"flagged":false}]}""",
                HttpStatusCode.OK, json,
            )
            route.endsWith("/publish") -> respond(
                """{"type":"about:blank","title":"عنوان آخر","status":422,"code":"pupils_unconfirmed"}""",
                HttpStatusCode.UnprocessableEntity, headersOf(HttpHeaders.ContentType, "application/problem+json"),
            )
            request.method == HttpMethod.Put -> {
                writes += (request.body as TextContent).text
                respond(draft("نص جديد", 2), HttpStatusCode.OK, json)
            }
            else -> respond(draft("نص", 1), HttpStatusCode.OK, json)
        }
    }

    private fun recovery() = DraftRecovery(context, "t", "teacher", { SecretKeySpec(ByteArray(32) { 1 }, "AES") })

    private fun membership() =
        KtorManbitnaApi("https://manbitna.com/api/v1", school, { "fictional-test-token" }).inbox.withSession("t").forMembership("teacher")

    @Test
    fun aPupilsDraftShowsItsCountItsNamesAndTheWebHintWithNoPicker() {
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                ComposeNoticeScreen(membership(), recovery(), draftId, office = false, back = {}, onPublished = {})
            }
        }
        rule.waitUntil(5_000) { rule.onAllNodesWithText("ياسين بن علي", substring = true).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText(context.getString(R.string.inbox_audience_pupils_readonly, 2), substring = true).assertIsDisplayed()
        rule.onNodeWithText("ياسين بن علي، مريم سالم", substring = true).assertIsDisplayed()
        rule.onNodeWithText(context.getString(R.string.inbox_audience_pupils_web_hint)).assertIsDisplayed()
    }

    @Test
    fun editingTheTextSavesTheSameModeAndTheSamePupils() {
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                ComposeNoticeScreen(membership(), recovery(), draftId, office = true, back = {}, onPublished = {})
            }
        }
        rule.waitUntil(5_000) { rule.onAllNodesWithText(context.getString(R.string.inbox_audience_pupils_web_hint)).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodes(hasSetTextAction())[0].performTextInput("نص جديد")
        rule.waitUntil(10_000) { writes.isNotEmpty() }
        val selection = Json.parseToJsonElement(writes.last()).jsonObject["content"]!!.jsonObject["selection"]!!.jsonObject
        assertEquals("pupils", selection["mode"]!!.jsonPrimitive.content)
        assertEquals(setOf(pupil1, pupil2), selection["studentIds"]!!.jsonArray.map { it.jsonPrimitive.content }.toSet())
        assertTrue("no other audience field came along", selection["groupIds"]?.let { it.toString() == "null" } ?: true)
    }

    @Test
    fun publishingAPupilsNoticeWithAPupilWhoReachesNoOneSaysSoByItsCode() {
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                ComposeNoticeScreen(membership(), recovery(), draftId, office = true, back = {}, onPublished = {})
            }
        }
        rule.waitUntil(5_000) { rule.onAllNodesWithText(context.getString(R.string.inbox_audience_pupils_web_hint)).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText(context.getString(R.string.inbox_review_action)).performSemanticsAction(SemanticsActions.OnClick)
        rule.waitUntil(5_000) { rule.onAllNodesWithText(context.getString(R.string.inbox_publish)).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText(context.getString(R.string.inbox_publish)).performSemanticsAction(SemanticsActions.OnClick)
        // The words are ours, chosen by the code: the server's title ("عنوان آخر") is not what is shown.
        rule.waitUntil(5_000) { rule.onAllNodesWithText(context.getString(R.string.inbox_publish_pupils_no_recipient)).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText("عنوان آخر").assertCountEquals(0)
    }
}
