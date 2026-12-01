package com.manbitna.app.showcase

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteractionCollection
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import com.manbitna.app.ui.theme.MbTypefaceId
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * US3 Compose semantics instrumentation tests (009 T065, D7, FR-030, SC-004).
 * Verifies every clickable node exposes a non-empty Arabic accessible name and a >= 48 dp target.
 */
@RunWith(AndroidJUnit4::class)
class A11yTest {

    @get:Rule
    val rule = createComposeRule()

    private val clickableMatcher = SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick)

    private fun assertAllClickablesAccessible(nodes: SemanticsNodeInteractionCollection) {
        val list = nodes.fetchSemanticsNodes()
        assertTrue("expected at least one clickable node", list.isNotEmpty())
        val minPx = 48f * rule.density.density - 1f
        val arabicRegex = Regex("[\\u0600-\\u06FF]")
        for (node in list) {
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
    fun actionsAccessible() {
        rule.setContent {
            MbTheme(paletteId = "sidr", typefaceId = MbTypefaceId.ReadexPro, appearance = MbAppearance.Light, reducedMotion = true) {
                ActionsShowcase()
            }
        }
        assertAllClickablesAccessible(rule.onAllNodes(clickableMatcher))
    }

    @Test
    fun attendanceAccessible() {
        rule.setContent {
            MbTheme(paletteId = "sidr", typefaceId = MbTypefaceId.ReadexPro, appearance = MbAppearance.Light, reducedMotion = true) {
                AttendanceShowcase()
            }
        }
        assertAllClickablesAccessible(rule.onAllNodes(clickableMatcher))
    }

    @Test
    fun messagesAccessible() {
        rule.setContent {
            MbTheme(paletteId = "nour", typefaceId = MbTypefaceId.Rubik, appearance = MbAppearance.Light, reducedMotion = true) {
                MessagesShowcase()
            }
        }
        assertAllClickablesAccessible(rule.onAllNodes(clickableMatcher))
    }

    @Test
    fun navigationAccessible() {
        rule.setContent {
            MbTheme(paletteId = "sidr", typefaceId = MbTypefaceId.ReadexPro, appearance = MbAppearance.Light, reducedMotion = true) {
                NavigationShowcase()
            }
        }
        assertAllClickablesAccessible(rule.onAllNodes(clickableMatcher))
    }
}
