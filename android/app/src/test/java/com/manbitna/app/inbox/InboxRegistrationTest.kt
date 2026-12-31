package com.manbitna.app.inbox

import android.Manifest
import android.app.Application
import android.app.NotificationChannel
import android.app.NotificationManager
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** 037 FR-015, FR-002, FR-003: muting the general alert channel must not revoke the registration or stop urgent alerts. */
@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34])
class InboxRegistrationTest {
    private val context = ApplicationProvider.getApplicationContext<Application>()

    private fun channels(general: Int, urgent: Int, cover: Int = general, messages: Int = general) {
        shadowOf(context).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(NotificationChannel(inboxAlertChannel, "general", general))
        manager.createNotificationChannel(NotificationChannel(inboxUrgentChannel, "urgent", urgent))
        manager.createNotificationChannel(NotificationChannel(inboxCoverChannel, "cover", cover))
        manager.createNotificationChannel(NotificationChannel(inboxMessagesChannel, "messages", messages))
        manager.createNotificationChannel(NotificationChannel(inboxLessonUrgentChannel, "lessons", urgent))
    }

    @Test
    fun generalChannelMutedUrgentOnKeepsTheRegistrationAndStillPostsUrgentAlerts() {
        channels(NotificationManager.IMPORTANCE_NONE, NotificationManager.IMPORTANCE_HIGH)
        assertTrue("registration is refreshed, not revoked", inboxRegistrationAllowed(context))
        assertTrue("the urgent alert is posted on its own channel", inboxPushAllowed(context, inboxChannelFor(mapOf("channel" to "presence_urgent"))))
        assertFalse("a general alert is not posted on the muted channel", inboxPushAllowed(context, inboxChannelFor(emptyMap())))
    }

    @Test
    fun allChannelsMutedRevokesTheRegistration() {
        channels(NotificationManager.IMPORTANCE_NONE, NotificationManager.IMPORTANCE_NONE)
        assertFalse(inboxRegistrationAllowed(context))
    }

    @Test
    fun categoriesRouteToTheirDedicatedChannels() {
        assertEquals(inboxUrgentChannel, inboxChannelFor(mapOf("category" to "urgent_presence_requests")))
        // 066 R9: the event, not the category, raises a lesson change that is about to happen.
        assertEquals(inboxLessonUrgentChannel, inboxChannelFor(mapOf("category" to "school_notices", "event" to "lesson_changed_soon")))
        assertEquals(inboxAlertChannel, inboxChannelFor(mapOf("category" to "school_notices", "event" to "lesson_changed")))
        assertEquals(inboxCoverChannel, inboxChannelFor(mapOf("category" to "cover_action")))
        assertEquals(inboxCoverChannel, inboxChannelFor(mapOf("category" to "voice_lessons")))
        assertEquals(inboxMessagesChannel, inboxChannelFor(mapOf("category" to "private_messages")))
        assertEquals(inboxMessagesChannel, inboxChannelFor(mapOf("category" to "teacher_notes")))
        assertEquals(inboxAlertChannel, inboxChannelFor(mapOf("category" to "tuition")))
        assertEquals(inboxAlertChannel, inboxChannelFor(emptyMap()))
    }

    @Test
    fun withoutThePermissionNothingIsAllowed() {
        channels(NotificationManager.IMPORTANCE_DEFAULT, NotificationManager.IMPORTANCE_HIGH)
        shadowOf(context).denyPermissions(Manifest.permission.POST_NOTIFICATIONS)
        assertFalse(inboxRegistrationAllowed(context))
        assertFalse(inboxPushAllowed(context, inboxUrgentChannel))
    }
}
