package com.manbitna.app

import android.app.Application
import com.manbitna.app.inbox.InboxPushProvider

class ManbitnaApp : Application() {
    override fun onCreate() {
        super.onCreate()
        InboxPushProvider.configure(this)
    }
}
