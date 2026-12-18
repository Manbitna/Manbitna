package com.manbitna.app

import android.app.Application
import com.manbitna.app.inbox.InboxPushProvider
import com.manbitna.app.obs.Obs

class ManbitnaApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Obs.start(this, BuildConfig.SENTRY_DSN, BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE)
        InboxPushProvider.configure(this)
    }
}
