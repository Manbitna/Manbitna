package com.manbitna.app.students

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.manbitna.app.R
import com.manbitna.app.ui.MbCallSheetContent
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Instrumented Compose test for the call sheet (002 T054; US2-2, FR-011, SC-004):
 * verifies guardian name and relationship are shown before dialling, tapping the call button
 * fires [Intent.ACTION_DIAL] (never `ACTION_CALL`), invokes `onBeforeDial`, and the app manifest
 * declares no `CALL_PHONE` permission.
 */
@RunWith(AndroidJUnit4::class)
class CallSheetTest {

    @get:Rule
    val rule = createComposeRule()

    @Test
    fun callSheetShowsNameAndRelationshipAndFiresActionDialWithNoCallPhonePermission() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val pkgInfo = context.packageManager.getPackageInfo(context.packageName, PackageManager.GET_PERMISSIONS)
        val requested = pkgInfo.requestedPermissions?.toList().orEmpty()
        assertFalse("Manifest must not request CALL_PHONE", Manifest.permission.CALL_PHONE in requested)

        var beforeDialCalled = false
        var launched: Intent? = null
        rule.setContent {
            MbTheme {
                MbCallSheetContent(
                    guardianName = "فاطمة بن علي",
                    relationshipLabel = "الأم",
                    phoneE164 = "+213555112233",
                    phoneDisplay = "0555 11 22 33",
                    phoneVerified = true,
                    onDismiss = {},
                    onBeforeDial = { beforeDialCalled = true },
                    onDial = { launched = it },
                )
            }
        }

        rule.onNodeWithText("الأم — فاطمة بن علي").assertIsDisplayed()
        rule.onNodeWithText("0555 11 22 33").assertIsDisplayed()
        rule.onNodeWithText(context.getString(R.string.call_action)).performClick()

        assertTrue("onBeforeDial must run before opening the dialler (004 hook)", beforeDialCalled)
        assertNotNull(launched)
        assertEquals(Intent.ACTION_DIAL, launched?.action)
        assertEquals(Uri.parse("tel:+213555112233"), launched?.data)
    }
}
