package com.manbitna.app.notifications

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.notifications.generated.models.Target
import com.manbitna.app.R
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbIconButton
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

internal fun centerRoute(target: Target): SchoolRoute? = when (target.screen.value) {
    "presence_request" -> target.recordId?.let { SchoolRoute(SchoolPage.PresenceRequest, it) }
    // 041 FR-006: the desk opens on the day of the absence.
    "cover_desk" -> SchoolRoute(SchoolPage.CoverDesk, date = target.date)
    "cover_assignment" -> target.recordId?.let { SchoolRoute(SchoolPage.CoverHistory, it) }
    "behaviour_note" -> target.recordId?.let { SchoolRoute(SchoolPage.BehaviourNotes, it) }
    "suggestion_review" -> SchoolRoute(SchoolPage.Suggestions)
    "extra_session" -> target.recordId?.let { SchoolRoute(SchoolPage.ExtraSessions, it) }
    "pupil_absences" -> target.recordId?.let { SchoolRoute(SchoolPage.PupilAbsences, it) }
    "activity" -> target.recordId?.let { SchoolRoute(SchoolPage.Activities, it) }
    else -> null
}

/** الإشعارات as the one data view (046): opening an alert marks it read and goes to its record. */
@Composable
internal fun NotificationCenterScreen(
    api: InboxApi.Membership,
    source: QueueSource,
    open: (SchoolRoute) -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var failed by remember { mutableStateOf(false) }
    var version by remember { mutableIntStateOf(0) }
    // The same command until it goes through, so a retry marks nothing that arrived since.
    var bulkKey by remember { mutableStateOf<String?>(null) }
    fun run(operation: suspend () -> Unit) {
        if (busy) return
        busy = true
        failed = false
        scope.launch {
            try {
                operation()
                version++
            } catch (error: CancellationException) {
                throw error
            } catch (_: Exception) {
                failed = true
            } finally {
                busy = false
            }
        }
    }
    RowsScreen(
        source, "notifications", "/notifications/print", stringResource(R.string.notification_center_title),
        stringResource(R.string.notification_center_empty), modifier,
        refreshKey = version,
        header = {
            Column {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    MbIconButton(R.drawable.ic_circle_check, stringResource(R.string.notification_center_read_all), {
                        run {
                            val key = bulkKey ?: UUID.randomUUID().toString().also { bulkKey = it }
                            api.readAllCenterAlerts(key)
                            bulkKey = null
                        }
                    }, enabled = !busy)
                    MbIconButton(R.drawable.ic_settings, stringResource(R.string.inbox_alert_preferences), {
                        open(SchoolRoute(SchoolPage.Account, "notifications"))
                    })
                }
                if (failed) MbBanner(MbBannerKind.Error, stringResource(R.string.inbox_request_failed))
            }
        },
        onOpen = { id -> run { centerRoute(api.openCenterAlert(id, UUID.randomUUID().toString()).target)?.let(open) } },
    )
}
