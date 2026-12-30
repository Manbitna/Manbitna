package com.manbitna.app.home.family

import android.content.Context
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.app.R
import com.manbitna.app.api.SchoolClients
import com.manbitna.app.home.OfficeFixtures
import com.manbitna.app.ui.theme.MbTheme
import io.ktor.client.engine.okhttp.OkHttp
import java.net.ServerSocket
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** 029 FR-031: a learner opens their own progress from Home, once the attendance read has named their pupil record. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h1400dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class LearnerProgressTileTest {
    @get:Rule val rule = createComposeRule()

    private val socket = ServerSocket(0)
    private val asked = CountDownLatch(1)
    private var opened: String? = null

    @After fun stop() = socket.close()

    /** Answers the learner's attendance with [status] and [body], everything else with 404. */
    private fun home(status: Int, body: String) {
        thread(isDaemon = true) {
            while (true) {
                val peer = runCatching { socket.accept() }.getOrNull() ?: return@thread
                peer.use {
                    val reader = it.getInputStream().bufferedReader()
                    val path = reader.readLine().orEmpty()
                    while (!reader.readLine().isNullOrEmpty()) Unit
                    val mine = "/me/attendance" in path
                    val (code, text) = if (mine) status to body else 404 to "{}"
                    val bytes = text.toByteArray()
                    it.getOutputStream().run {
                        write("HTTP/1.1 $code X\r\nContent-Type: application/json\r\nContent-Length: ${bytes.size}\r\nConnection: close\r\n\r\n".toByteArray())
                        write(bytes)
                        flush()
                    }
                    if (mine) asked.countDown()
                }
            }
        }
        val url = "http://127.0.0.1:${socket.localPort}/api/v1"
        rule.setContent {
            MbTheme(digitSystem = "latn", reducedMotion = true) {
                StudentHomeScreen(
                    api = KtorManbitnaApi(url, OkHttp.create(), { "t" }), clients = SchoolClients(url, "m1", "t"), session = "s",
                    context = OfficeFixtures.context.copy(role = "student"), onOpenAttendance = {}, onOpenMessages = {}, onOpenAccount = {},
                    onSwitchContext = null, language = "ar", onOpenProgress = { opened = it },
                )
            }
        }
    }

    private val label = ApplicationProvider.getApplicationContext<Context>().getString(R.string.progress_open)

    @Test fun theTileOpensTheLearnersOwnProgress() {
        home(200, """{"student":{"id":"p-7","name":"بلال"},"labels":{"present":"حاضر","absent":"غائب","late":"متأخر","excused":"بعذر"},"entries":[]}""")
        rule.waitUntil(10_000) { rule.onAllNodesWithText(label).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithText(label).performScrollTo().performClick()
        assertEquals("p-7", opened)
    }

    @Test fun withoutTheAttendanceReadThereIsNoTile() {
        home(500, "{}")
        assertTrue(asked.await(10, TimeUnit.SECONDS))
        rule.waitUntil(10_000) { rule.onAllNodesWithText(ApplicationProvider.getApplicationContext<Context>().getString(R.string.sync_retry)).fetchSemanticsNodes().isNotEmpty() }
        rule.onAllNodesWithText(label).assertCountEquals(0)
    }
}
