package com.manbitna.app.inbox

import com.manbitna.app.home.rememberKept
import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.NotificationCategories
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
    // Recreate all loaded state and cancel in-flight work when the school role or session changes.
    key(membershipId, token) {
        NotificationPreferencesContent(membership, membershipId, token, modifier, back)
    }
}

@Composable
private fun NotificationPreferencesContent(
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
    var categories by rememberKept("categories", membershipId) { mutableStateOf<NotificationCategories?>(null) }
    LifecycleResumeEffect(context) {
        if (inboxPushAllowed(context)) permissionDenied = false
        onPauseOrDispose { }
    }
    val enable: () -> Unit = {
        permissionDenied = false
        ensureInboxChannels(context)
        actions.write { key ->
            val fcmToken = if (BuildConfig.INBOX_DEMO) null else
                withTimeoutOrNull(12_000) { InboxPushProvider.token(context) } ?: throw PushUnavailable()
            registrations.enable(membershipId, membership, fcmToken, key)
            updated = membership.preferences()
        }
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted && inboxRegistrationAllowed(context)) enable() else permissionDenied = true
    }
    InboxPage(R.string.inbox_alert_preferences, modifier, back) {
        InboxLoad("preferences", actions, {
            val preferences = membership.preferences()
            categories = membership.notificationCategories()
            preferences
        }) { first, _ ->
            val preferences = updated ?: first
            val emailAction = if (preferences.emailEnabled) R.string.inbox_email_disable else R.string.inbox_email_enable
            InboxButton(emailAction, !actions.busy) {
                actions.write { key ->
                    membership.email(!preferences.emailEnabled, key)
                    updated = membership.preferences()
                }
            }
            categories?.categories?.forEach { category ->
                // Show only categories already enforced by the current dispatch pipeline.
                val label = notificationCategoryLabel(category.category)
                if (label != null) {
                    val categoryLabel = stringResource(label)
                    NotificationCategoryRow(categoryLabel, category.mandatory, category.enabled, !actions.busy) { enabled ->
                        actions.write { key ->
                            categories = membership.setNotificationCategory(category.category, enabled, key)
                        }
                    }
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
            }
            // System permission is independent of category switches and can always be managed here.
            if (!BuildConfig.INBOX_DEMO) {
                InboxButton(R.string.android_notification_settings) { openNotificationSettings(context) }
            }
            if (!enrolled) {
                InboxButton(R.string.inbox_push_enable, !actions.busy) {
                    when {
                        BuildConfig.INBOX_DEMO || inboxRegistrationAllowed(context) -> enable()
                        Build.VERSION.SDK_INT >= 33 -> permission.launch(Manifest.permission.POST_NOTIFICATIONS)
                        else -> permissionDenied = true
                    }
                }
            }
        }
    }
}

@Composable
internal fun NotificationCategoryRow(label: String, mandatory: Boolean, checked: Boolean, enabled: Boolean, onChange: (Boolean) -> Unit) {
    val required = stringResource(R.string.notification_category_required)
    val description = if (mandatory) "$label, $required" else label
    Row(Modifier.fillMaxWidth(), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
        Text(label, modifier = Modifier.weight(1f))
        Switch(
            modifier = Modifier.semantics { contentDescription = description },
            checked = mandatory || checked,
            enabled = enabled && !mandatory,
            onCheckedChange = onChange,
        )
    }
}

/**
 * The word for a category the school sends (037 FR-002, FR-015, FR-019, FR-022); a code this app does not know is not drawn.
 * The school lists a category only once something sends it. `urgent_presence_requests` comes with `mandatory`, which the
 * screen shows as «ضروري» with no switch.
 */
internal fun notificationCategoryLabel(code: String): Int? = when (code) {
    "essential_notices" -> R.string.notification_category_essential_notices
    "cover_action" -> R.string.notification_category_cover_action
    "school_notices" -> R.string.notification_category_school_notices
    "register_reminders" -> R.string.notification_category_register_reminders
    "attendance" -> R.string.notification_category_attendance
    "conversations" -> R.string.notification_category_conversations
    "private_messages" -> R.string.notification_category_private_messages
    "suggestions" -> R.string.notification_category_suggestions
    "student_progress" -> R.string.notification_category_student_progress
    "urgent_presence_requests" -> R.string.notification_category_urgent_presence_requests
    "teacher_notes" -> R.string.notification_category_teacher_notes
    "extra_sessions" -> R.string.notification_category_extra_sessions
    else -> null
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
    ensureInboxChannels(context)
    val allowed = inboxRegistrationAllowed(context)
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
