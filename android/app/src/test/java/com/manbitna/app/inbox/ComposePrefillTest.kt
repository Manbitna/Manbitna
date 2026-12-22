package com.manbitna.app.inbox

import android.content.Context
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.inbox.generated.models.Selection
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.HttpRequestData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import androidx.compose.ui.test.performTextInput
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

/** 044 T035 (FR-017, FR-018): a composer opened from Spotlight starts with its audience and saves nothing until edited. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h2400dp-xxhdpi")
class ComposePrefillTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val json = headersOf(HttpHeaders.ContentType, "application/json")
    private val writes = CopyOnWriteArrayList<String>()
    private val group1 = "6a0b0000-0000-4000-8000-000000000001"
    private val group2 = "6a0b0000-0000-4000-8000-000000000002"

    private val school = MockEngine { request: HttpRequestData ->
        if (request.method != HttpMethod.Get) {
            writes += (request.body as TextContent).text
            respond(
                """{"id":"00000000-0000-4000-8000-000000000001","revision":1,"content":${writes.last()}}""",
                HttpStatusCode.OK, json,
            )
        } else {
            respond("""{"groups":[],"staff":[],"nextCursor":null}""", HttpStatusCode.OK, json)
        }
    }

    private fun membership() =
        KtorManbitnaApi("https://manbitna.com/api/v1", school, { "fictional-test-token" }).inbox.withSession("t").forMembership("director")

    private fun recovery() = DraftRecovery(context, "t", "director", { SecretKeySpec(ByteArray(32) { 1 }, "AES") })

    private fun open() {
        val selection = composeSelection(mapOf("groups" to "$group1,$group2", "recipients" to "guardians"))
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                ComposeNoticeScreen(membership(), recovery(), null, office = true, back = {}, initialSelection = selection, onPublished = {})
            }
        }
        rule.waitForIdle()
    }

    @Test fun openingThePrefilledComposerCreatesNoDraft() {
        open()
        rule.mainClock.advanceTimeBy(2_000)
        rule.waitForIdle()
        assertTrue("nothing is sent before the person edits", writes.isEmpty())
    }

    @Test fun theFirstEditSavesTheGroupsAndRecipientsSpotlightRead() {
        open()
        rule.onAllNodes(hasSetTextAction())[0].performTextInput("اجتماع الأولياء")
        rule.waitUntil(10_000) { writes.isNotEmpty() }
        // The first save creates the draft from the composer's content (POST /drafts).
        val selection = Json.parseToJsonElement(writes.first()).jsonObject["selection"]!!.jsonObject
        assertEquals(Selection.Mode.GROUPS.value, selection["mode"]!!.jsonPrimitive.content)
        assertEquals(setOf(group1, group2), selection["groupIds"]!!.jsonArray.map { it.jsonPrimitive.content }.toSet())
        assertEquals("guardians", selection["groupRecipients"]!!.jsonPrimitive.content)
    }
}
