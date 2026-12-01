package com.manbitna.app.inbox

import android.Manifest
import android.app.Application
import android.content.Context
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.inbox.generated.models.AgeBand
import com.manbitna.api.inbox.generated.models.DraftContent
import com.manbitna.api.inbox.generated.models.Flags
import com.manbitna.api.inbox.generated.models.Selection
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.security.MessageDigest
import javax.crypto.spec.SecretKeySpec

@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34])
class InboxLocalStateTest {
    @Test
    fun notificationPermissionRefusalLeavesPushDisabled() {
        val context = ApplicationProvider.getApplicationContext<Application>()
        shadowOf(context).denyPermissions(Manifest.permission.POST_NOTIFICATIONS)
        assertFalse(inboxPushAllowed(context))
    }

    @Test
    fun draftCanOnlyBeRestoredUnderTheSameSessionAndMembership() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val store = DraftRecovery(context, "fictional-session-A", "teacher", ::testKey)
        val edit = DraftEdit(DraftContent("إشعار اختباري B2", Selection(Selection.Mode.GROUPS), Flags(false, true, null)))
        store.save("draft-A", edit)
        assertEquals(edit, DraftRecovery(context, "fictional-session-A", "teacher", ::testKey).load("draft-A"))
        assertNull(DraftRecovery(context, "fictional-session-B", "teacher", ::testKey).load("draft-A"))
        assertNull(DraftRecovery(context, "fictional-session-A", "guardian", ::testKey).load("draft-A"))
        val prefs = context.getSharedPreferences("inbox_drafts", Context.MODE_PRIVATE)
        assertFalse(prefs.all.toString().contains(edit.content.body))
        store.clear("draft-A")
        assertNull(store.load("draft-A"))
    }

    @Test
    fun unrecoveredEditsExpireAfterOneDay() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        var time = 0L
        val store = DraftRecovery(context, "fictional-session", "publisher", ::testKey) { time }
        val edit = DraftEdit(DraftContent("إشعار اختباري", Selection(Selection.Mode.ALL_STAFF), Flags(false, true, null)))
        store.save("draft-A", edit)
        time = 24 * 60 * 60 * 1_000L
        assertNull(store.load("draft-A"))
    }

    @Test
    fun linksAcceptOnlyAnExactOriginAndCanonicalLocator() {
        val locator = "AAAAAAAAQACAAAAAAAAAAQAAAAAAAEAAgAAAAAAAAAI"
        val api = "https://manbitna.com/api/v1"
        val path = "/inbox/open/$locator"
        assertEquals(locator, inboxLocatorFromUri("https://manbitna.com$path", api))
        assertEquals(locator, inboxLocatorFromUri("https://staging.manbitna.com$path", api))
        assertEquals("00000000-0000-4000-8000-000000000001", inboxLocatorMembership(locator))
        for (invalid in listOf(
            "https://manbitna.com.example.test$path", "https://manbitna.com:80$path",
            "https://manbitna.com$path?continue=elsewhere", "https://manbitna.com$path/",
            "https://manbitna.com/inbox/open/${locator.dropLast(1)}J",
        )) assertNull(inboxLocatorFromUri(invalid, api))
    }

    @Test
    fun acceptsLocalizedAgeRangesAndRejectsAnOverlap() {
        assertEquals(listOf(AgeBand(10, 11), AgeBand(12, 14)), parseStudentAges("١٢-١٤، 10-11"))
        assertNull(parseStudentAges("10-12, 12-14"))
        assertNull(parseStudentAges("16-13"))
    }

    private fun testKey(alias: String) = SecretKeySpec(
        MessageDigest.getInstance("SHA-256").digest(alias.encodeToByteArray()), "AES",
    )
}
