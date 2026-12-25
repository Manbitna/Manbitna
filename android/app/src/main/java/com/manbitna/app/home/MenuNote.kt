package com.manbitna.app.home

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import java.time.LocalDate

private const val KEY = "manbitna:menu-note:050"
private val UNTIL: LocalDate = LocalDate.of(2027, 1, 31)

/**
 * 050 FR-022: the note that the menu changed, on the home of the office, teachers and finance officers, until it
 * is closed on this device or the date passes. Guardians and students never see it: their phone menu did not change.
 */
@Composable
internal fun MenuNote(modifier: Modifier = Modifier, today: LocalDate = LocalDate.now()) {
    if (today > UNTIL) return
    val prefs = LocalContext.current.getSharedPreferences("notes", Context.MODE_PRIVATE)
    var closed by remember { mutableStateOf(prefs.getBoolean(KEY, false)) }
    if (closed) return
    MbBanner(
        MbBannerKind.Info, stringResource(R.string.menu_note), modifier,
        onClose = { prefs.edit().putBoolean(KEY, true).apply(); closed = true },
        closeLabel = stringResource(R.string.action_close),
    )
}
