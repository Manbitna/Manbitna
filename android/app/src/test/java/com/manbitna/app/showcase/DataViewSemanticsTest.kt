package com.manbitna.app.showcase

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Density
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** 046 FR-005, FR-021, FR-029: row height, press and hold, and the TalkBack actions. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class DataViewSemanticsTest {

    @get:Rule
    val rule = createComposeRule()

    private fun show(demo: DataViewDemo, fontScale: Float = 1f) {
        rule.setContent {
            CompositionLocalProvider(LocalDensity provides Density(LocalDensity.current.density, fontScale)) {
                MbTheme(appearance = MbAppearance.Light, reducedMotion = true) { DataViewDemoScreen(demo) }
            }
        }
    }

    private fun row(name: String) = rule.onNode(hasText(name, substring = true) and SemanticsMatcher.keyIsDefined(SemanticsActions.OnClick))

    private fun heights() = listOf("أمين", "سارة", "عبد الرحمن").map {
        row(it).fetchSemanticsNode().size.height / rule.density.density
    }

    @Test fun `rows are 72 dp with and without a chip, less the divider`() {
        show(DataViewDemo.Directory)
        heights().forEach { assertEquals(71f, it, 0.6f) }
    }

    @Test fun `rows grow with larger text`() {
        show(DataViewDemo.Directory, fontScale = 2f)
        assertTrue("${heights()}", heights().all { it > 80f })
    }

    @Test fun `select and every menu item are custom actions`() {
        show(DataViewDemo.Directory)
        val labels = row("أمين").fetchSemanticsNode().config.getOrNull(SemanticsActions.CustomActions)!!.map { it.label }
        assertEquals(listOf("تحديد", "اتصال بوليّ الأمر", "مراسلة الأسرة", "تعديل البيانات", "إنهاء التسجيل"), labels)
    }

    @Test fun `press and hold selects, a tap ticks, and the cross leaves`() {
        show(DataViewDemo.Directory)
        row("أمين").performTouchInput { longClick() }
        rule.onNodeWithText("حُدّد 1").assertExists()
        row("سارة").performClick()
        rule.onNodeWithText("حُدّد 2").assertExists()
        rule.onNodeWithContentDescription("تحديد الكل (96)").performClick()
        rule.onNodeWithText("حُدّد 96").assertExists()
        rule.onNodeWithContentDescription("إلغاء التحديد").performClick()
        rule.onNodeWithText("حُدّد 96").assertDoesNotExist()
        assertEquals(null, row("أمين").fetchSemanticsNode().config.getOrNull(SemanticsProperties.Selected))
    }
}
