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
import androidx.compose.runtime.LaunchedEffect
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

/**
 * 037 FR-003a: one explanation per installation, after a school role is available.
 * Amended 2026-12-30: creates notification channels before enabling and automatically enrolls
 * additional memberships once the user has opted in and OS permission is granted.
 */
@Composable
internal fun FirstLoginPushPrompt(api: KtorManbitnaApi, membershipId: String, session: String, offline: Boolean) {
    val context = LocalContext.current
    val preferences = remember(context) { context.getSharedPreferences("push_onboarding", Context.MODE_PRIVATE) }
    val registrations = remember(context, session) { PushRegistrations(context, session) }
    val membership = remember(api, membershipId, session) { api.inbox.withSession(session).forMembership(membershipId) }
    val scope = rememberCoroutineScope()
    var pending by remember { mutableStateOf(!preferences.getBoolean("answered", false)) }
    val unavailable = stringResource(R.string.inbox_push_unavailable)
    fun finish(optedIn: Boolean) {
        preferences.edit().putBoolean("answered", true).putBoolean("opted_in", optedIn).apply()
        pending = false
    }
    fun enable() {
        ensureInboxChannels(context)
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
    // Auto-enroll additional roles/schools once opted in (either via prompt or settings) and OS permission is on.
    LaunchedEffect(membershipId, session, offline) {
        if (BuildConfig.INBOX_DEMO || offline) return@LaunchedEffect
        val optedIn = preferences.getBoolean("opted_in", false) || registrations.enrolledMemberships().isNotEmpty()
        if (!pending && optedIn && !registrations.registered(membershipId) && inboxRegistrationAllowed(context)) {
            ensureInboxChannels(context)
            try {
                val token = withTimeoutOrNull(12_000) { InboxPushProvider.token(context) } ?: return@LaunchedEffect
                registrations.enable(membershipId, membership, token, inboxCommandKey())
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                // Best effort; foreground refresh or settings can retry.
            }
        }
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted && inboxRegistrationAllowed(context)) {
            preferences.edit().putBoolean("opted_in", true).apply()
            enable()
        } else {
            Toast.makeText(context, unavailable, Toast.LENGTH_LONG).show()
        }
    }
    if (!BuildConfig.INBOX_DEMO && !offline && pending && !registrations.registered(membershipId)) {
        AlertDialog(
            onDismissRequest = { finish(false) },
            title = { Text(stringResource(R.string.inbox_push_enable)) },
            text = { Text(stringResource(R.string.inbox_first_login_explanation)) },
            confirmButton = {
                TextButton(onClick = {
                    ensureInboxChannels(context)
                    when {
                        inboxRegistrationAllowed(context) -> {
                            finish(true)
                            enable()
                        }
                        Build.VERSION.SDK_INT >= 33 -> {
                            finish(false)
                            permission.launch(Manifest.permission.POST_NOTIFICATIONS)
                        }
                        else -> {
                            finish(false)
                            Toast.makeText(context, unavailable, Toast.LENGTH_LONG).show()
                        }
                    }
                }) { Text(stringResource(R.string.inbox_push_enable)) }
            },
            dismissButton = { TextButton(onClick = { finish(false) }) { Text(stringResource(R.string.school_install_later)) } },
        )
    }
}
