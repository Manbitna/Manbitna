package com.manbitna.app.home.family

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import com.manbitna.app.R

/**
 * The `tel:` target for the school's own number (`school.contact_phone` of the membership
 * context), or null when there is nothing safe to dial. Digits are normalised from Arabic-Indic
 * forms, separators are dropped and only a leading plus is kept; fewer than five digits is not a
 * phone number. A person's own number is never passed here: the home only ever has the school's.
 */
fun dialTarget(phone: String?): String? {
    val text = phone?.trim().orEmpty()
    if (text.isEmpty()) return null
    val ascii = buildString(text.length) {
        for (ch in text) {
            when (ch) {
                in '0'..'9' -> append(ch)
                in '\u0660'..'\u0669' -> append('0' + (ch - '\u0660'))
                in '\u06F0'..'\u06F9' -> append('0' + (ch - '\u06F0'))
                '+' -> if (isEmpty()) append(ch)
            }
        }
    }
    return ascii.takeIf { candidate -> candidate.count { it.isDigit() } >= 5 }
}

/**
 * Opens the phone's dialler with the number filled in, never placing the call itself (no
 * permission is needed). When the device has no dialler a short translated message says so.
 */
@Composable
fun rememberSchoolDialer(): (String) -> Unit {
    val context = LocalContext.current
    return remember(context) { { phone: String -> dialSchool(context, phone) } }
}

private fun dialSchool(context: Context, phone: String) {
    val target = dialTarget(phone) ?: return
    try {
        context.startActivity(Intent(Intent.ACTION_DIAL, Uri.parse("tel:$target")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    } catch (_: ActivityNotFoundException) {
        Toast.makeText(context, R.string.inbox_dialer_unavailable, Toast.LENGTH_SHORT).show()
    }
}
