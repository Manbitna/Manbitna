package com.manbitna.app.students

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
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
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/**
 * Local Robolectric Compose check mirroring `androidTest/.../CallSheetTest.kt` (002 T054) so
 * `ACTION_DIAL`, `onBeforeDial`, and absence of `CALL_PHONE` run on every `./gradlew testDebugUnitTest`.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class CallSheetUnitTest {

    @get:Rule
    val rule = createComposeRule()

    @Test
    fun callSheetFiresActionDialWithoutCallPhonePermission() {
        val context = RuntimeEnvironment.getApplication()
        val pkgInfo = context.packageManager.getPackageInfo(context.packageName, PackageManager.GET_PERMISSIONS)
        val requested = pkgInfo.requestedPermissions?.toList().orEmpty()
        assertFalse("Manifest must not request CALL_PHONE", Manifest.permission.CALL_PHONE in requested)

        var order = mutableListOf<String>()
        var launched: Intent? = null
        rule.setContent {
            MbTheme {
                MbCallSheetContent(
                    guardianName = "فاطمة بن علي",
                    relationshipLabel = "الأم",
                    phoneE164 = "+213555112233",
                    phoneDisplay = "0555 11 22 33",
                    phoneVerified = false,
                    onDismiss = {},
                    onBeforeDial = { order.add("before") },
                    onDial = {
                        order.add("dial")
                        launched = it
                    },
                )
            }
        }

        rule.onNodeWithText("الأم — فاطمة بن علي").assertIsDisplayed()
        rule.onNodeWithText("0555 11 22 33").assertIsDisplayed()
        rule.onNodeWithText(context.getString(R.string.call_action)).performClick()

        assertEquals(listOf("before", "dial"), order)
        assertNotNull(launched)
        assertEquals(Intent.ACTION_DIAL, launched?.action)
        assertEquals(Uri.parse("tel:+213555112233"), launched?.data)
        assertTrue(launched?.action != Intent.ACTION_CALL)
    }
}
