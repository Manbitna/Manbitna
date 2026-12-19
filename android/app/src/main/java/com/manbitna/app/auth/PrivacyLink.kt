package com.manbitna.app.auth

import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.app.BuildConfig
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant

/** 035 FR-009: the public privacy policy in the app's language, opened in the phone's browser. */
internal fun privacyPolicyUri(language: String): Uri {
    val lang = language.takeIf { it in setOf("ar", "fr", "en") } ?: "ar"
    return Uri.parse("${BuildConfig.API_BASE_URL.substringBefore("/api/")}/privacy?lang=$lang")
}

@Composable
fun PrivacyPolicyLink(modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val language = LocalConfiguration.current.locales[0].language
    MbButton(
        text = stringResource(R.string.privacy_link),
        onClick = { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, privacyPolicyUri(language))) } },
        variant = MbButtonVariant.Quiet,
        modifier = modifier,
    )
}
