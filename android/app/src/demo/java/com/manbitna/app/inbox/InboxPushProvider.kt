package com.manbitna.app.inbox

import android.content.Context

internal object InboxPushProvider {
    fun configure(context: Context) = Unit
    suspend fun token(context: Context): String = throw PushUnavailable()
}
