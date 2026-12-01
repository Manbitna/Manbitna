package com.manbitna.app

import android.app.Application
import androidx.appcompat.app.AppCompatDelegate
import androidx.core.os.LocaleListCompat

class ManbitnaApp : Application() {
    override fun onCreate() {
        super.onCreate()
        // Arabic is the default app locale unless the user explicitly picked another.
        if (AppCompatDelegate.getApplicationLocales().isEmpty) {
            AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags("ar"))
        }
    }
}
