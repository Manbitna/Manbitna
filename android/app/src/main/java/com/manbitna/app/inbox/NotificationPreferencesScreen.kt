package com.manbitna.app.inbox

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.NotificationPreferences
import com.manbitna.app.BuildConfig
import com.manbitna.app.R
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.withTimeoutOrNull

@Composable
internal fun NotificationPreferencesScreen(
    membership: InboxApi.Membership,
    membershipId: String,
    token: String,
    modifier: Modifier,
    back: () -> Unit,
) {
    val context = LocalContext.current
    val registrations = remember(context, token) { PushRegistrations(context, token) }
    val actions = rememberInboxActions()
    var updated by remember { mutableStateOf<NotificationPreferences?>(null) }
    var permissionDenied by remember { mutableStateOf(false) }
    val enable: () -> Unit = {
        permissionDenied = false
        actions.write { key ->
            val fcmToken = if (BuildConfig.INBOX_DEMO) null else
                withTimeoutOrNull(12_000) { InboxPushProvider.token(context) } ?: throw PushUnavailable()
            registrations.enable(membershipId, membership, fcmToken, key)
            updated = membership.preferences()
        }
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted && inboxPushAllowed(context)) enable() else permissionDenied = true
    }
    InboxPage(R.string.inbox_alert_preferences, modifier, back) {
        InboxLoad(actions, { membership.preferences() }) { first, _ ->
            val preferences = updated ?: first
            val emailAction = if (preferences.emailEnabled) R.string.inbox_email_disable else R.string.inbox_email_enable
            InboxButton(emailAction, !actions.busy) {
                actions.write { key ->
                    membership.email(!preferences.emailEnabled, key)
                    updated = membership.preferences()
                }
            }
            if (preferences.demo != BuildConfig.INBOX_DEMO) {
                InboxText(stringResource(R.string.inbox_push_unavailable))
                return@InboxLoad
            }
            val enrolled = preferences.pushRegistered &&
                (BuildConfig.INBOX_DEMO || registrations.registered(membershipId))
            if (permissionDenied || actions.error is PushUnavailable) {
                InboxText(stringResource(R.string.inbox_push_unavailable))
                // Only the device's settings can turn alerts back on; the inbox itself stays fully usable.
                InboxButton(R.string.android_notification_settings) { openNotificationSettings(context) }
            }
            if (enrolled) {
                InboxButton(R.string.inbox_push_disable, !actions.busy) {
                    actions.write { key ->
                        registrations.disable(membershipId, membership, key)
                        updated = membership.preferences()
                    }
                }
            } else {
                InboxButton(R.string.inbox_push_enable, !actions.busy) {
                    when {
                        BuildConfig.INBOX_DEMO || inboxPushAllowed(context) -> enable()
                        Build.VERSION.SDK_INT >= 33 -> permission.launch(Manifest.permission.POST_NOTIFICATIONS)
                        else -> permissionDenied = true
                    }
                }
            }
        }
    }
}

/**
 * The device's notification settings for this app, or its app details when that page is missing.
 * Offered after a denial, because the system will not ask again (015 FR-040).
 */
internal fun openNotificationSettings(context: Context) {
    val settings = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
        .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
        context.startActivity(settings)
    } catch (_: ActivityNotFoundException) {
        try {
            context.startActivity(
                Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            )
        } catch (_: ActivityNotFoundException) {
            // No settings app: nothing more can be offered.
        }
    }
}

internal suspend fun refreshInboxPush(context: Context, api: InboxApi, token: String) {
    if (BuildConfig.INBOX_DEMO) return
    val registrations = PushRegistrations(context, token)
    val ids = registrations.enrolledMemberships()
    if (ids.isEmpty()) return
    val allowed = inboxPushAllowed(context)
    val fcmToken = if (allowed) {
        try {
            withTimeoutOrNull(12_000) { InboxPushProvider.token(context) } ?: return
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            return
        }
    } else null
    val session = api.withSession(token)
    for (id in ids) {
        try {
            val membership = session.forMembership(id)
            if (fcmToken != null) {
                registrations.refresh(id, membership, fcmToken)
            } else {
                registrations.disable(id, membership, inboxCommandKey())
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // Foreground refresh is best effort; server registration expiry remains in effect.
        }
    }
}
