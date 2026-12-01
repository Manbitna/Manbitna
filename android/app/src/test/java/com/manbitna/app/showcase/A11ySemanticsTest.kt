package com.manbitna.app.showcase

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.createComposeRule
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import com.manbitna.app.ui.theme.MbTypefaceId
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * JVM-runnable Compose semantics & 48 dp touch-target suite (009 T065, D7).
 * Mirrors A11yTest so CI and local runs verify semantics and touch targets without an emulator.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class A11ySemanticsTest {

    @get:Rule
    val rule = createComposeRule()

    private val clickableMatcher = SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick)

    private fun checkShowcase(content: @androidx.compose.runtime.Composable () -> Unit) {
        rule.setContent {
            MbTheme(
                paletteId = "sidr",
                typefaceId = MbTypefaceId.ReadexPro,
                appearance = MbAppearance.Light,
                reducedMotion = true,
            ) {
                content()
            }
        }
        val nodes = rule.onAllNodes(clickableMatcher).fetchSemanticsNodes()
        assertTrue("expected clickable nodes", nodes.isNotEmpty())
        val minPx = 48f * rule.density.density - 1f
        val arabicRegex = Regex("[\\u0600-\\u06FF]")
        for (node in nodes) {
            val desc = node.config.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ") ?: ""
            val text = node.config.getOrNull(SemanticsProperties.Text)?.joinToString(" ") { it.text } ?: ""
            val name = "$desc $text".trim()
            assertTrue("clickable node missing Arabic label: '$name'", arabicRegex.containsMatchIn(name))
            val bounds = node.boundsInRoot
            assertTrue(
                "touch target too small for '$name': ${bounds.width / rule.density.density}x${bounds.height / rule.density.density}dp",
                bounds.width >= minPx && bounds.height >= minPx,
            )
        }
    }

    @Test fun schoolLook() = checkShowcase { SchoolLookShowcase() }
    @Test fun actions() = checkShowcase { ActionsShowcase() }
    @Test fun choices() = checkShowcase { ChoicesShowcase() }
    @Test fun attendance() = checkShowcase { AttendanceShowcase() }
    @Test fun navigation() = checkShowcase { NavigationShowcase() }
    @Test fun messages() = checkShowcase { MessagesShowcase() }
}
