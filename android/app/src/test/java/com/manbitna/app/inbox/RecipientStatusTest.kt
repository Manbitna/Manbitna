package com.manbitna.app.inbox

import android.content.Context
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.app.R
import com.manbitna.app.ui.Inviter
import com.manbitna.app.ui.LocalInviter
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 005 FR-019, FR-044: a guardian is read with their pupils, and a notice that asked for nothing still reminds the unopened. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h1600dp-xxhdpi")
class RecipientStatusTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val notice = "00000000-0000-4000-8000-000000000002"

    private val school = MockEngine { request ->
        val json = headersOf(HttpHeaders.ContentType, "application/json")
        val route = request.url.encodedPath
        when {
            route.endsWith("/reminders") -> respond("""{"id":"$notice","targetCount":3}""", HttpStatusCode.Created, json)
            route.endsWith("/recipients") -> respond(
                """{"items":[{"id":"$notice","label":"نادية","role":"guardian","pupils":["ياسين","مريم"],"state":"not_opened","active":true,"canCall":false,"callChildren":[]}],
                   "nextCursor":null,"total":1,"views":[{"key":"unopened","count":1},{"key":"opened","count":0},{"key":"all","count":1}]}""",
                HttpStatusCode.OK, json,
            )
            else -> respond(
                """{"item":{"id":"$notice","sequence":1,"publishedAt":"2026-12-01T08:30:00Z","summary":"نص الإعلان","attribution":{"kind":"office","label":"إدارة المدرسة"},
                     "flags":{"important":false,"requestAcknowledgement":false,"pinUntil":null},"classLabels":[],"state":"opened","archived":false},
                   "body":"نص الإعلان","canOpen":false,"canAcknowledge":false,"canViewStatus":true,"canCorrect":true,"canArchive":true,
                   "replyChildren":[],"canReplyToOfficeWithoutChild":false}""",
                HttpStatusCode.OK, json,
            )
        }
    }
    private val api = KtorManbitnaApi("https://manbitna.com/api/v1", school, { "fictional-test-token" })
    private val membership = api.inbox.forMembership("director")
    private fun text(id: Int) = context.getString(id)
    private fun await(text: String) =
        rule.waitUntil(15_000) { rule.onAllNodesWithText(text, substring = true).fetchSemanticsNodes().isNotEmpty() }
    private fun tap(text: String) = rule.onNodeWithText(text).performSemanticsAction(SemanticsActions.OnClick)

    private fun show(content: @androidx.compose.runtime.Composable () -> Unit) = rule.setContent {
        val scope = rememberCoroutineScope()
        val inviter = remember { Inviter(api, "director", scope) }
        MbTheme(layoutDirection = LayoutDirection.Rtl) {
            CompositionLocalProvider(LocalInviter provides inviter) { Box { content(); inviter.Host(null, listOf(5, 6)) } }
        }
    }

    @Test
    fun aGuardianIsShownWithTheirPupilsAndTheUnopenedCanBeReminded() {
        show { NoticeStatusScreen(membership, notice, Modifier) {} }
        await("ياسين، مريم")
        tap(text(R.string.inbox_remind_unopened))
        await(context.resources.getQuantityString(R.plurals.inbox_reminder_sent, 3, 3))
    }

    @Test
    fun aSentNoticeIsCorrectedAndArchivedFromItsOwnMenuAndItsHistoryIsReadOnly() {
        show { NoticeScreen(membership, notice, "Africa/Algiers", Modifier, {}, {}, {}, {}) }
        await(text(R.string.inbox_recipient_status))
        rule.onNodeWithText(text(R.string.inbox_change_reason)).assertDoesNotExist()
        rule.onNode(androidx.compose.ui.test.hasContentDescription(text(R.string.nav_more))).performSemanticsAction(SemanticsActions.OnClick)
        await(text(R.string.inbox_archive_short))
        tap(text(R.string.inbox_correct_short))
        await(text(R.string.inbox_change_reason))
        rule.onAllNodesWithText(text(R.string.inbox_significant_correction)).assertCountEquals(1)
    }
}
