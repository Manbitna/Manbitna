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
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.NotificationCategories
import com.manbitna.api.inbox.generated.models.NotificationPreferences
import com.manbitna.app.BuildConfig
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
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
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val writeMutex = remember { kotlinx.coroutines.sync.Mutex() }
    var updated by remember { mutableStateOf<NotificationPreferences?>(null) }
    var permissionDenied by remember { mutableStateOf(false) }
    var categories by rememberKept("categories", membershipId) { mutableStateOf<NotificationCategories?>(null) }
    val saveFailed = stringResource(R.string.inbox_request_failed)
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
    fun toggleOptimistic(code: String, channel: String, next: Boolean) {
        val current = categories ?: return
        val previous = current.categories.firstOrNull { it.category == code } ?: return
        val was = if (channel == "push") previous.enabled else previous.emailEnabled
        if (was == next) return
        // Flip immediately without setting actions.busy (050 amendment 2026-12-30).
        categories = current.copy(
            categories = current.categories.map { item ->
                if (item.category != code) item
                else if (channel == "push") item.copy(enabled = next)
                else item.copy(emailEnabled = next)
            },
        )
        val key = inboxCommandKey()
        scope.launch {
            writeMutex.lock()
            try {
                membership.setNotificationCategory(code, next, channel, key)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Exception) {
                categories = categories?.let { latest ->
                    latest.copy(
                        categories = latest.categories.map { item ->
                            if (item.category != code) item
                            else if (channel == "push") item.copy(enabled = was)
                            else item.copy(emailEnabled = was)
                        },
                    )
                }
                android.widget.Toast.makeText(context, error.message?.takeIf { it.isNotBlank() } ?: saveFailed, android.widget.Toast.LENGTH_LONG).show()
            } finally {
                writeMutex.unlock()
            }
        }
    }
    InboxPage(R.string.inbox_alert_preferences, modifier, back) {
        InboxLoad("preferences", actions, {
            val preferences = membership.preferences()
            categories = membership.notificationCategories()
            preferences
        }) { first, _ ->
            val preferences = updated ?: first
            val wrongEnv = preferences.demo != BuildConfig.INBOX_DEMO
            if (wrongEnv || permissionDenied || actions.error is PushUnavailable) {
                com.manbitna.app.ui.components.MbBanner(
                    kind = com.manbitna.app.ui.components.MbBannerKind.Info,
                    text = stringResource(R.string.inbox_push_unavailable),
                )
            }
            categories?.let { loaded ->
                if (!loaded.emailAvailable) {
                    com.manbitna.app.ui.components.MbBanner(
                        kind = com.manbitna.app.ui.components.MbBannerKind.Info,
                        text = stringResource(R.string.notification_email_unavailable),
                    )
                }
                // Group mandatory rows first (050 amendment 2026-12-30).
                val known = loaded.categories.mapNotNull { category ->
                    notificationCategoryLabel(category.category)?.let { category to it }
                }
                val shown = known.filter { it.first.mandatory } + known.filter { !it.first.mandatory }
                if (shown.isNotEmpty()) {
                    MbListCard {
                        NotificationChannelHeader()
                        shown.forEach { (category, label) ->
                            HorizontalDivider(color = LocalMbColors.current.line)
                            NotificationCategoryRow(
                                stringResource(label), category.mandatory, category.enabled, category.emailEnabled,
                                true, loaded.emailAvailable,
                                onPush = { toggleOptimistic(category.category, "push", it) },
                                onEmail = { toggleOptimistic(category.category, "email", it) },
                            )
                        }
                    }
                }
            }
            if (!wrongEnv) {
                val enrolled = preferences.pushRegistered &&
                    (BuildConfig.INBOX_DEMO || registrations.registered(membershipId))
                if (!enrolled) {
                    InboxButton(R.string.inbox_push_enable, !actions.busy) {
                        when {
                            BuildConfig.INBOX_DEMO || inboxRegistrationAllowed(context) -> enable()
                            Build.VERSION.SDK_INT >= 33 -> permission.launch(Manifest.permission.POST_NOTIFICATIONS)
                            else -> permissionDenied = true
                        }
                    }
                }
                // System permission is independent of category switches and can always be managed here.
                if (!BuildConfig.INBOX_DEMO) {
                    MbListCard {
                        MbListRow(
                            stringResource(R.string.android_notification_settings), chevron = true, showDivider = false,
                            onClick = { openNotificationSettings(context) },
                        )
                    }
                }
            }
        }
    }
}

private val ChannelColumn = 56.dp

@Composable
private fun NotificationChannelHeader() {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            stringResource(R.string.notification_category_col), Modifier.weight(1f),
            style = LocalMbType.current.caption, color = LocalMbColors.current.fg2,
        )
        listOf(R.string.notification_channel_push, R.string.notification_channel_email).forEach {
            Text(
                stringResource(it), Modifier.width(ChannelColumn), textAlign = TextAlign.Center,
                style = LocalMbType.current.caption, color = LocalMbColors.current.fg2,
            )
        }
    }
}

/** One category with its push and email switches (050 amendment 2026-12-30). Mandatory locks push only. */
@Composable
internal fun NotificationCategoryRow(
    label: String,
    mandatory: Boolean,
    push: Boolean,
    email: Boolean,
    enabled: Boolean,
    emailAvailable: Boolean,
    onPush: (Boolean) -> Unit,
    onEmail: (Boolean) -> Unit,
) {
    val colors = LocalMbColors.current
    val required = stringResource(R.string.notification_category_required)
    val pushDescription = "${stringResource(R.string.notification_channel_push)}, $label" +
        if (mandatory) ", $required" else ""
    val emailDescription = "${stringResource(R.string.notification_channel_email)}, $label"
    val switchColors = SwitchDefaults.colors(
        checkedTrackColor = colors.main,
        checkedThumbColor = colors.onMain,
        uncheckedTrackColor = colors.neutrals.lineStrong,
        uncheckedBorderColor = colors.neutrals.lineStrong,
        uncheckedThumbColor = colors.raised,
        disabledCheckedTrackColor = colors.main.copy(alpha = 0.5f),
        disabledCheckedThumbColor = colors.onMain,
        disabledUncheckedTrackColor = colors.neutrals.sunken,
        disabledUncheckedBorderColor = colors.neutrals.lineStrong,
        disabledUncheckedThumbColor = colors.surface,
    )
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(label, style = LocalMbType.current.body, color = colors.fg)
            if (mandatory) Text(required, style = LocalMbType.current.caption, color = colors.fg2)
        }
        Box(Modifier.width(ChannelColumn), contentAlignment = Alignment.Center) {
            Switch(
                modifier = Modifier.semantics { contentDescription = pushDescription },
                checked = mandatory || push,
                enabled = enabled && !mandatory,
                colors = switchColors,
                onCheckedChange = onPush,
            )
        }
        Box(Modifier.width(ChannelColumn), contentAlignment = Alignment.Center) {
            Switch(
                modifier = Modifier.semantics { contentDescription = emailDescription },
                checked = email,
                enabled = enabled && emailAvailable,
                colors = switchColors,
                onCheckedChange = onEmail,
            )
        }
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
    "voice_lessons" -> R.string.notification_category_voice_lessons
    "tuition" -> R.string.notification_category_tuition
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
