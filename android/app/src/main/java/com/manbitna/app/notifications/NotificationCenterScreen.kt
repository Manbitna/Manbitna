package com.manbitna.app.notifications

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.notifications.generated.models.Alert
import com.manbitna.api.notifications.generated.models.Target
import com.manbitna.app.R
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

internal fun centerRoute(target: Target): SchoolRoute? = when (target.screen.value) {
    "presence_request" -> target.recordId?.let { SchoolRoute(SchoolPage.PresenceRequest, it) }
    "cover_desk" -> SchoolRoute(SchoolPage.CoverDesk)
    "cover_assignment" -> target.recordId?.let { SchoolRoute(SchoolPage.CoverHistory, it) }
    "behaviour_note" -> target.recordId?.let { SchoolRoute(SchoolPage.BehaviourNotes, it) }
    "suggestion_review" -> SchoolRoute(SchoolPage.Suggestions)
    "extra_session" -> target.recordId?.let { SchoolRoute(SchoolPage.ExtraSessions, it) }
    else -> null
}

private enum class Filter(val wire: String, val label: Int) {
    All("all", R.string.notification_center_all),
    Unread("unread", R.string.notification_center_unread),
    FollowUp("needs_follow_up", R.string.notification_center_follow_up),
}

@Composable
internal fun NotificationCenterScreen(
    api: InboxApi.Membership,
    timezone: String,
    open: (SchoolRoute) -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val digits = LocalMbDigits.current
    // Kept by page, not by [api]: the shell builds a new client object on each visit.
    var filter by rememberKept("alerts-filter") { mutableStateOf(Filter.All) }
    var entries by rememberKept("alerts") { mutableStateOf<List<Alert>>(emptyList()) }
    var nextCursor by rememberKept("alerts-next") { mutableStateOf<String?>(null) }
    var failure by rememberKept("alerts-failure") { mutableStateOf(false) }
    // Ends in `finally`, so a load cut short by leaving the page never leaves it busy.
    var busy by rememberKept("alerts-busy") { mutableStateOf(true) }
    var bulkKey by remember(api) { mutableStateOf<String?>(null) }

    suspend fun load(cursor: String? = null) {
        val page = api.center(filter.wire, cursor)
        entries = if (cursor == null) page.items else (entries + page.items).distinctBy { it.id }
        nextCursor = page.nextCursor
    }

    suspend fun run(operation: suspend () -> Unit) {
        busy = true
        failure = false
        try {
            operation()
        } catch (error: CancellationException) {
            throw error
        } catch (_: Exception) {
            failure = true
        } finally {
            busy = false
        }
    }

    LoadEffect("alerts", filter, failed = { failure }) { run { load() } }
    fun launch(operation: suspend () -> Unit) {
        if (!busy) scope.launch { run(operation) }
    }
    fun timestamp(entry: Alert): String {
        val stamp = entry.occurredAt.toString()
        return digits.format(
            runCatching {
                OffsetDateTime.parse(stamp).atZoneSameInstant(ZoneId.of(timezone))
                    .format(DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm"))
            }.getOrDefault(stamp),
        )
    }

    LazyColumn(modifier.fillMaxSize().padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            MbButton(stringResource(R.string.inbox_alert_preferences), {
                open(SchoolRoute(SchoolPage.Account, "notifications"))
            }, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary)
        }
        items(Filter.entries) { item ->
            MbButton(stringResource(item.label), { filter = item }, Modifier.fillMaxWidth(),
                variant = if (filter == item) MbButtonVariant.Tinted else MbButtonVariant.Secondary, enabled = !busy)
        }
        item {
            MbButton(stringResource(R.string.notification_center_read_all), {
                launch {
                    val key = bulkKey ?: UUID.randomUUID().toString().also { bulkKey = it }
                    api.readAllCenterAlerts(key)
                    bulkKey = null
                    load()
                }
            }, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary, enabled = !busy)
        }
        if (failure) item {
            MbButton(stringResource(R.string.sync_retry), { launch { load() } }, variant = MbButtonVariant.Secondary)
        }
        if (!busy && !failure && entries.isEmpty()) item {
            BasicText(stringResource(R.string.notification_center_empty), style = type.body.copy(color = colors.fg))
        }
        items(entries, key = { it.id }) { alert ->
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                MbButton(alert.title, {
                    launch {
                        val route = centerRoute(api.openCenterAlert(alert.id, UUID.randomUUID().toString()).target)
                        if (route != null) open(route)
                        load()
                    }
                }, Modifier.fillMaxWidth(), variant = if (alert.unread) MbButtonVariant.Tinted else MbButtonVariant.Secondary, enabled = !busy)
                val details = listOfNotNull(
                    timestamp(alert),
                    stringResource(R.string.notification_center_unread).takeIf { alert.unread },
                    stringResource(R.string.notification_center_urgent).takeIf { alert.urgent },
                    stringResource(R.string.notification_center_follow_up).takeIf { alert.needsFollowUp },
                ).joinToString(" · ")
                BasicText(details, style = type.body.copy(color = colors.fg))
            }
        }
        nextCursor?.let { cursor ->
            item {
                MbButton(stringResource(R.string.notification_center_more), { launch { load(cursor) } }, enabled = !busy)
            }
        }
    }
}
