package com.manbitna.app.inbox

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import com.manbitna.api.inbox.InboxApi
import com.manbitna.app.BuildConfig
import com.manbitna.app.R
import java.security.MessageDigest
import java.util.Base64
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

internal const val inboxAlertChannel = "school_inbox"

/** 037 FR-016: urgent presence requests have their own high-importance channel; the school names it in the push's `channel` key. */
internal const val inboxUrgentChannel = "presence_urgent"

/** The channel a push posts on: the urgent one only when the school says so, every other alert keeps the current channel. */
internal fun inboxChannelFor(data: Map<String, String>): String =
    if (data["channel"] == inboxUrgentChannel) inboxUrgentChannel else inboxAlertChannel

internal class PushUnavailable : Exception()

/** Whether an alert on [channel] can be posted now: the permission, the app's switch and that channel not muted. */
internal fun inboxPushAllowed(context: Context, channel: String = inboxAlertChannel): Boolean =
    notificationsOn(context) &&
        context.getSystemService(NotificationManager::class.java).getNotificationChannel(channel)?.importance != NotificationManager.IMPORTANCE_NONE

/**
 * Whether the device stays registered (037 FR-015): the account may receive a mandatory category, so muting the general
 * channel alone does not revoke it. Only the permission, the app's switch or both inbox channels muted do.
 */
internal fun inboxRegistrationAllowed(context: Context): Boolean =
    notificationsOn(context) && (inboxPushAllowed(context, inboxAlertChannel) || inboxPushAllowed(context, inboxUrgentChannel))

private fun notificationsOn(context: Context): Boolean {
    if (Build.VERSION.SDK_INT >= 33 && ContextCompat.checkSelfPermission(
            context, Manifest.permission.POST_NOTIFICATIONS,
        ) != PackageManager.PERMISSION_GRANTED) return false
    return NotificationManagerCompat.from(context).areNotificationsEnabled()
}

/**
 * Creates the alert channels (037 FR-016) before any alert is posted: the current one at default importance and the
 * urgent presence requests one at high importance. A channel's importance cannot be raised once it exists, so the
 * urgent one is created high the first time and never changed here.
 */
internal fun ensureInboxChannels(context: Context) {
    val notifications = context.getSystemService(NotificationManager::class.java)
    notifications.createNotificationChannel(
        NotificationChannel(inboxAlertChannel, context.getString(R.string.inbox_title), NotificationManager.IMPORTANCE_DEFAULT),
    )
    notifications.createNotificationChannel(
        NotificationChannel(
            inboxUrgentChannel, context.getString(R.string.notification_category_urgent_presence_requests),
            NotificationManager.IMPORTANCE_HIGH,
        ),
    )
}

/** Device registration IDs, indexed by a digest of the signed-in session and by membership. */
internal class PushRegistrations(context: Context, private val token: String) {
    private val preferences = context.getSharedPreferences("inbox_push", Context.MODE_PRIVATE)
    private val prefix = digest("manbitna/inbox/push/session/$token") + "/"

    fun registered(id: String): Boolean = preferences.contains(prefix + id)
    fun enrolledMemberships(): List<String> = preferences.all.keys.filter { it.startsWith(prefix) }.map { it.removePrefix(prefix) }

    suspend fun enable(membershipId: String, membership: InboxApi.Membership, fcmToken: String?, key: String) {
        lock.withLock {
            register(membershipId, membership, fcmToken, key)
        }
    }

    suspend fun disable(membershipId: String, membership: InboxApi.Membership, key: String) {
        lock.withLock {
            val existing = preferences.getString(prefix + membershipId, null)?.substringBefore('/')
            val id = existing ?: if (BuildConfig.INBOX_DEMO) {
                register(membershipId, membership, null, inboxCommandKey())
            } else {
                return@withLock
            }
            membership.revokeDevice(id, key)
            preferences.edit().remove(prefix + membershipId).apply()
        }
    }

    suspend fun refresh(membershipId: String, membership: InboxApi.Membership, fcmToken: String) {
        lock.withLock {
            val value = preferences.getString(prefix + membershipId, null) ?: return@withLock
            val stored = value.split('/')
            val lastRefresh = stored.getOrNull(2)?.toLongOrNull() ?: 0L
            val current = System.currentTimeMillis()
            if (stored.getOrNull(1) != digest(fcmToken) || current - lastRefresh > refreshInterval) {
                register(membershipId, membership, fcmToken, inboxCommandKey())
            }
        }
    }

    private suspend fun register(membershipId: String, membership: InboxApi.Membership, fcmToken: String?, key: String): String {
        val registration = membership.registerDevice(fcmToken, key)
        val value = "${registration.registrationId}/${digest(fcmToken.orEmpty())}/${System.currentTimeMillis()}"
        preferences.edit().putString(prefix + membershipId, value).apply()
        return registration.registrationId
    }

    private fun digest(value: String) = Base64.getUrlEncoder().withoutPadding().encodeToString(
        MessageDigest.getInstance("SHA-256").digest(value.encodeToByteArray()),
    )

    private companion object {
        val lock = Mutex()
        const val refreshInterval = 7L * 24 * 60 * 60 * 1_000
    }
}
