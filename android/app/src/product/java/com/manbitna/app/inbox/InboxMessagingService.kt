package com.manbitna.app.inbox

import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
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
        if (!inboxPushAllowed(this)) return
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
        if (!inboxPushAllowed(this)) return
        val data = message.data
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
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(origin + rawPath), this, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP)
        val pending = PendingIntent.getActivity(this, 0, intent, PendingIntent.FLAG_IMMUTABLE)
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(inboxAlertChannel, getString(R.string.inbox_title), NotificationManager.IMPORTANCE_DEFAULT),
        )
        val notification = NotificationCompat.Builder(this, inboxAlertChannel)
            .setSmallIcon(R.drawable.ic_inbox_notification)
            .setContentTitle(title)
            .setContentText(prompt)
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setContentIntent(pending)
            .setAutoCancel(true)
            .build()
        NotificationManagerCompat.from(this).notify(dispatch.toString(), 0, notification)
    }
}
