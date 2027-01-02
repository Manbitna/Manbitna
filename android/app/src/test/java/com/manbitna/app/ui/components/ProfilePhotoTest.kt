package com.manbitna.app.ui.components

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 024 FR-010, FR-011: camera capture and library options on the portrait picker sheet. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class ProfilePhotoTest {
    @get:Rule
    val rule = createComposeRule()

    @Test fun `with camera and no photo the sheet offers camera and library only`() {
        val draft = ProfilePhotoDraft()
        rule.setContent {
            MbTheme {
                MbProfilePhotoPicker(draft = draft, hasCamera = true)
            }
        }
        rule.onNodeWithContentDescription("الصورة الشخصية (اختيارية)").performClick()
        rule.onNodeWithText("التقاط صورة").assertExists()
        rule.onNodeWithText("اختيار من المعرض").assertExists()
        rule.onNodeWithText("إزالة الصورة").assertDoesNotExist()
    }

    @Test fun `with camera and an existing photo the sheet offers all three actions and remove runs callback`() {
        val draft = ProfilePhotoDraft()
        var removed = false
        rule.setContent {
            MbTheme {
                MbProfilePhotoPicker(
                    draft = draft,
                    name = "أحمد",
                    photo = "not-needed",
                    onRemove = { removed = true },
                    hasCamera = true,
                )
            }
        }
        rule.onNodeWithContentDescription("تغيير الصورة").performClick()
        rule.onNodeWithText("التقاط صورة").assertExists()
        rule.onNodeWithText("اختيار من المعرض").assertExists()
        rule.onNodeWithText("إزالة الصورة").assertHasClickAction().performSemanticsAction(SemanticsActions.OnClick)
        rule.runOnIdle { assertTrue(removed) }
    }

    @Test fun `without camera and an existing photo the sheet omits the camera option`() {
        val draft = ProfilePhotoDraft()
        rule.setContent {
            MbTheme {
                MbProfilePhotoPicker(
                    draft = draft,
                    name = "أحمد",
                    photo = "not-needed",
                    onRemove = {},
                    hasCamera = false,
                )
            }
        }
        rule.onNodeWithContentDescription("تغيير الصورة").performClick()
        rule.onNodeWithText("التقاط صورة").assertDoesNotExist()
        rule.onNodeWithText("اختيار من المعرض").assertExists()
        rule.onNodeWithText("إزالة الصورة").assertExists()
    }
}
