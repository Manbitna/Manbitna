package com.manbitna.app.inbox

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import com.google.firebase.FirebaseApp
import com.google.firebase.FirebaseOptions
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.ProblemException
import com.manbitna.app.BuildConfig
import com.manbitna.app.MainActivity
import com.manbitna.app.R
import com.manbitna.app.auth.AndroidSessionStore
import com.manbitna.app.presence.ACTION_PRESENCE_REPLY
import com.manbitna.app.presence.EXTRA_ANSWER
import com.manbitna.app.presence.EXTRA_LOCATOR
import com.manbitna.app.presence.EXTRA_TAG
import com.manbitna.app.presence.PresenceQuickReplyReceiver
import com.manbitna.app.presence.QUICK_REPLIES
import com.manbitna.app.presence.presenceQuickReplies
import io.ktor.client.engine.okhttp.OkHttp
import java.io.IOException
import java.util.UUID
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull

internal object InboxPushProvider {
    fun configure(context: Context) {
        if (listOf(BuildConfig.FIREBASE_APP_ID, BuildConfig.FIREBASE_API_KEY, BuildConfig.FIREBASE_PROJECT_ID,
                BuildConfig.FIREBASE_SENDER_ID).any { it.isBlank() } ||
            FirebaseApp.getApps(context).isNotEmpty()) return
        val options = FirebaseOptions.Builder()
            .setApplicationId(BuildConfig.FIREBASE_APP_ID)
            .setApiKey(BuildConfig.FIREBASE_API_KEY)
            .setProjectId(BuildConfig.FIREBASE_PROJECT_ID)
            .setGcmSenderId(BuildConfig.FIREBASE_SENDER_ID)
            .build()
        FirebaseApp.initializeApp(context, options)
    }

    suspend fun token(context: Context): String {
        if (FirebaseApp.getApps(context).isEmpty()) throw PushUnavailable()
        return suspendCancellableCoroutine { continuation ->
            FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
                if (task.isSuccessful) continuation.resume(task.result)
                else continuation.resumeWithException(task.exception ?: PushUnavailable())
            }
        }
    }
}

class InboxMessagingService : FirebaseMessagingService() {
    override fun onNewToken(token: String) {
        if (!inboxRegistrationAllowed(this)) return
        runBlocking {
            withTimeoutOrNull(12_000) {
                val store = AndroidSessionStore(applicationContext)
                val session = store.readToken() ?: return@withTimeoutOrNull
                val registrations = PushRegistrations(applicationContext, session)
                val memberships = registrations.enrolledMemberships()
                if (memberships.isEmpty()) return@withTimeoutOrNull
                val api = KtorManbitnaApi(BuildConfig.API_BASE_URL, OkHttp.create(), { session })
                try {
                    for (id in memberships) {
                        if (store.readToken() != session) break
                        try {
                            registrations.refresh(id, api.inbox.forMembership(id), token)
                        } catch (_: IOException) {
                            // The foreground refresh retries when connectivity returns.
                        } catch (_: ProblemException) {
                            // A revoked school role or session cannot refresh its registration.
                        }
                    }
                } finally {
                    api.close()
                }
            }
        }
    }

    @SuppressLint("MissingPermission")
    override fun onMessageReceived(message: RemoteMessage) {
        val data = message.data
        // Urgent presence requests post on their own channel (037 FR-016); muting the general one must not drop them.
        val channel = inboxChannelFor(data)
        ensureInboxChannels(this)
        if (!inboxPushAllowed(this, channel)) return
        val rawPath = data["path"] ?: return
        val locator = inboxLocatorFromPath(rawPath) ?: return
        val dispatch = data["id"]?.let { runCatching { UUID.fromString(it) }.getOrNull() } ?: return
        val title = data["title"]?.takeIf { it.isNotBlank() && it.length <= 256 } ?: return
        val prompt = data["prompt"]?.takeIf { it.isNotBlank() && it.length <= 256 } ?: return
        val isCurrentRecipient = runBlocking {
            withTimeoutOrNull(2_000) {
                val token = AndroidSessionStore(applicationContext).readToken() ?: return@withTimeoutOrNull false
                PushRegistrations(applicationContext, token).registered(inboxLocatorMembership(locator))
            }
        }
        if (isCurrentRecipient != true) return
        val origin = BuildConfig.API_BASE_URL.removeSuffix("/api/v1").trimEnd('/')
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse("$origin$rawPath?d=$dispatch"), this, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP)
        val pending = PendingIntent.getActivity(
            this,
            dispatch.hashCode(),
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val builder = NotificationCompat.Builder(this, channel)
            .setSmallIcon(R.drawable.ic_inbox_notification)
            .setContentTitle(title)
            .setContentText(prompt)
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setContentIntent(pending)
            .setAutoCancel(true)
        // 038 FR-031: «أنا قادم/ة» and «اتصلوا بي» on an urgent request, only once the phone is unlocked.
        if (presenceQuickReplies(data["event"], Build.VERSION.SDK_INT)) {
            QUICK_REPLIES.forEachIndexed { i, (answer, label) ->
                val reply = Intent(this, PresenceQuickReplyReceiver::class.java).setAction(ACTION_PRESENCE_REPLY)
                    .putExtra(EXTRA_LOCATOR, locator).putExtra(EXTRA_ANSWER, answer).putExtra(EXTRA_TAG, dispatch.toString())
                val action = PendingIntent.getBroadcast(
                    this, dispatch.hashCode() * 2 + i, reply, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                )
                builder.addAction(
                    NotificationCompat.Action.Builder(0, getString(label), action).setAuthenticationRequired(true).build(),
                )
            }
        }
        val notification = builder.build()
        NotificationManagerCompat.from(this).notify(dispatch.toString(), 0, notification)
    }
}
