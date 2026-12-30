package com.manbitna.app.groups

import android.content.Context
import android.content.res.Configuration
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.ui.MbDateSettings
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.SchoolDates
import java.util.Locale
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The group page crashed on its teachers and history: the strings take the name as %1$s and the screen passed only the dates. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class NamedPeriodTest {

    private val pairs = listOf(
        R.string.groups_assignment_open to R.string.groups_assignment_range,
        R.string.groups_membership_open to R.string.groups_membership_range,
    )

    @Test
    fun namesThePersonAndDatesInEveryLanguage() {
        val app = ApplicationProvider.getApplicationContext<Context>()
        for (lang in listOf("ar", "fr", "en")) {
            val res = app.createConfigurationContext(Configuration(app.resources.configuration).apply { setLocale(Locale(lang)) }).resources
            val dates = SchoolDates(lang, MbDateSettings("maghreb", "Africa/Algiers"), MbDigits())
            val (from, to) = dates.date("2026-09-01") to dates.date("2026-12-01")
            for ((open, range) in pairs) {
                val since = namedPeriod(res, dates, "سارة", "2026-09-01", null, open, range)
                assertTrue("$lang: $since", "سارة" in since && from in since && "2026-09-01" !in since)
                val both = namedPeriod(res, dates, "سارة", "2026-09-01", "2026-12-01", open, range)
                assertTrue("$lang: $both", "سارة" in both && from in both && to in both)
            }
        }
    }
}
