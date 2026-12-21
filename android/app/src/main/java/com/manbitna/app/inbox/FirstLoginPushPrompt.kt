package com.manbitna.app.inbox

import android.Manifest
import android.content.Context
import android.os.Build
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.app.BuildConfig
import com.manbitna.app.R
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/** 037 FR-003a: one explanation per installation, after a school role is available. */
@Composable
internal fun FirstLoginPushPrompt(api: KtorManbitnaApi, membershipId: String, session: String, offline: Boolean) {
    val context = LocalContext.current
    val preferences = remember(context) { context.getSharedPreferences("push_onboarding", Context.MODE_PRIVATE) }
    val registrations = remember(context, session) { PushRegistrations(context, session) }
    val membership = remember(api, membershipId, session) { api.inbox.withSession(session).forMembership(membershipId) }
    val scope = rememberCoroutineScope()
    var pending by remember { mutableStateOf(!preferences.getBoolean("answered", false)) }
    val unavailable = stringResource(R.string.inbox_push_unavailable)
    fun finish() {
        preferences.edit().putBoolean("answered", true).apply()
        pending = false
    }
    fun enable() {
        scope.launch {
            try {
                val token = withTimeoutOrNull(12_000) { InboxPushProvider.token(context) } ?: throw PushUnavailable()
                registrations.enable(membershipId, membership, token, inboxCommandKey())
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                Toast.makeText(context, unavailable, Toast.LENGTH_LONG).show()
            }
        }
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted && inboxPushAllowed(context)) enable()
        else Toast.makeText(context, unavailable, Toast.LENGTH_LONG).show()
    }
    if (!BuildConfig.INBOX_DEMO && !offline && pending && !registrations.registered(membershipId)) {
        AlertDialog(
            onDismissRequest = { finish() },
            title = { Text(stringResource(R.string.inbox_push_enable)) },
            text = { Text(stringResource(R.string.inbox_first_login_explanation)) },
            confirmButton = {
                TextButton(onClick = {
                    finish()
                    when {
                        inboxPushAllowed(context) -> enable()
                        Build.VERSION.SDK_INT >= 33 -> permission.launch(Manifest.permission.POST_NOTIFICATIONS)
                        else -> Toast.makeText(context, unavailable, Toast.LENGTH_LONG).show()
                    }
                }) { Text(stringResource(R.string.inbox_push_enable)) }
            },
            dismissButton = { TextButton(onClick = { finish() }) { Text(stringResource(R.string.school_install_later)) } },
        )
    }
}
