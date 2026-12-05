package com.manbitna.app.showcase

import android.content.res.Configuration
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.performScrollTo
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.util.Locale

/**
 * US3 Compose semantics instrumentation tests (009 T065, D7, FR-030, SC-004).
 * Verifies every clickable node exposes a non-empty Arabic accessible name and a >= 48 dp target.
 */
@RunWith(AndroidJUnit4::class)
class A11yTest {

    @get:Rule
    val rule = createComposeRule()

    private val clickableMatcher = SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick)

    private fun checkShowcase(palette: String = "sidr", content: @Composable () -> Unit) {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val config = Configuration(context.resources.configuration).apply { setLocale(Locale.forLanguageTag("ar-DZ")) }
        val arabic = context.createConfigurationContext(config)
        rule.setContent {
            CompositionLocalProvider(LocalContext provides arabic, LocalConfiguration provides config) {
                MbTheme(paletteId = palette, appearance = MbAppearance.Light, reducedMotion = true) {
                    Box(Modifier.verticalScroll(rememberScrollState())) { content() }
                }
            }
        }
        val nodes = rule.onAllNodes(clickableMatcher)
        val count = nodes.fetchSemanticsNodes().size
        assertTrue("expected at least one clickable node", count > 0)
        val minPx = 48f * rule.density.density - 1f
        val arabicRegex = Regex("[\\u0600-\\u06FF]")
        for (index in 0 until count) {
            val node = nodes[index].performScrollTo().fetchSemanticsNode()
            val desc = node.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ") ?: ""
            val text = node.config.getOrNull(SemanticsProperties.Text)?.joinToString(" ") { it.text } ?: ""
            val name = "$desc $text".trim()
            assertTrue("clickable node missing Arabic label: '$name'", arabicRegex.containsMatchIn(name))
            val bounds = node.boundsInRoot
            assertTrue(
                "touch target too small for '$name': ${bounds.width}x${bounds.height}px (min ${minPx}px)",
                bounds.width >= minPx && bounds.height >= minPx,
            )
        }
    }

    @Test
    fun actionsAccessible() = checkShowcase { ActionsShowcase() }

    @Test
    fun attendanceAccessible() = checkShowcase { AttendanceShowcase() }

    @Test
    fun messagesAccessible() = checkShowcase("nour") { MessagesShowcase() }

    @Test
    fun navigationAccessible() = checkShowcase { NavigationShowcase() }
}
