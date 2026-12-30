package com.manbitna.app.presence

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationManagerCompat
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.app.BuildConfig
import com.manbitna.app.auth.AndroidSessionStore
import io.ktor.client.engine.okhttp.OkHttp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/**
 * Records a lock-screen answer (038 FR-031): the action already required the phone to be unlocked. The locator is
 * resolved for the signed-in session first, so a reply never reaches another account's request. On success the
 * notification goes; on any failure it stays, and a tap still opens the request.
 */
class PresenceQuickReplyReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != ACTION_PRESENCE_REPLY) return
        val locator = intent.getStringExtra(EXTRA_LOCATOR) ?: return
        val answer = quickReplyAnswer(intent.getStringExtra(EXTRA_ANSWER)) ?: return
        val tag = intent.getStringExtra(EXTRA_TAG)
        val pending = goAsync()
        CoroutineScope(Dispatchers.IO).launch {
            try {
                withTimeoutOrNull(9_000) {
                    val token = AndroidSessionStore(context.applicationContext).readToken() ?: return@withTimeoutOrNull
                    val api = KtorManbitnaApi(BuildConfig.API_BASE_URL, OkHttp.create(), { token })
                    try {
                        val target = api.inbox.withSession(token).resolveLink(locator, tag)
                        // Quick replies are only on guardians' request pushes, which always name the item's notice.
                        val notice = target.noticeId ?: return@withTimeoutOrNull
                        HttpPresenceApi(BuildConfig.API_BASE_URL, target.membershipId, token).answer(notice, answer)
                        tag?.let { NotificationManagerCompat.from(context).cancel(it, 0) }
                    } finally {
                        api.close()
                    }
                }
            } catch (_: Exception) {
                // The notification stays; the guardian answers in the app.
            } finally {
                pending.finish()
            }
        }
    }
}
