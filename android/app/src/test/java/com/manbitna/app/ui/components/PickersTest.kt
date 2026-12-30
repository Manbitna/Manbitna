package com.manbitna.app.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import com.manbitna.app.ui.MbDateSettings
import com.manbitna.app.ui.theme.MbTheme
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 009 FR-038: a date and a time are chosen, never typed. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class PickersTest {
    @get:Rule
    val rule = createComposeRule()

    @Test fun `a birth date ten years back takes a year, a month and a day, and can be emptied`() {
        var picked by mutableStateOf<LocalDate?>(null)
        rule.setContent {
            MbTheme(dates = MbDateSettings("maghreb", "Africa/Algiers")) {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    MbDatePicker("تاريخ الميلاد", picked, { picked = it }, today = LocalDate.of(2026, 12, 3), onClear = { picked = null })
                }
            }
        }
        rule.onNodeWithContentDescription("تاريخ الميلاد: اختر التاريخ").performClick()
        rule.onNodeWithContentDescription("اختر الشهر والسنة: ديسمبر 2026").performClick()
        rule.onNode(hasScrollToIndexAction()).performScrollToNode(hasText("2016"))
        rule.onNodeWithText("2016").performClick()
        rule.onNodeWithText("ماي").performScrollTo().performClick()
        rule.onNodeWithContentDescription("الخميس 12 ماي 2016").performScrollTo().performClick()
        rule.runOnIdle { assertEquals(LocalDate.of(2016, 5, 12), picked) }
        rule.onNodeWithText("مسح التاريخ").performScrollTo().performClick()
        rule.runOnIdle { assertEquals(null, picked) }
    }

    @Test fun `a time is an hour and a minute, five minutes apart`() {
        var time by mutableStateOf("")
        rule.setContent { MbTheme { MbTimePicker("البداية", time, { time = it }, expandedInitially = true) } }
        rule.onNodeWithText("14").performClick()
        rule.runOnIdle { assertEquals("14:00", time) }
        rule.onNodeWithText("25").performClick()
        rule.runOnIdle { assertEquals("14:25", time) }
        rule.onNode(hasContentDescription("البداية: 14:25")).assertExists()
    }

    @Test fun `a stored minute off the grid stays offered, and years reach a century back`() {
        assertEquals((0..55 step 5).toList(), minuteChoices(null))
        assertEquals(listOf(5, 7, 10), minuteChoices(7).subList(1, 4))
        assertEquals(1926..2036, yearChoices(2026, 2026).let { it.first()..it.last() })
        assertEquals(1920, yearChoices(2026, 1920).first())
    }
}
