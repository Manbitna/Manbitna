package com.manbitna.app.presence

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.generated.models.ChildItem
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.theme.LocalMbSpacing
import java.time.ZoneId
import kotlinx.coroutines.CancellationException

/** A read that hides its failure: the row or banner then simply shows less. */
private suspend fun <T> quietly(block: suspend () -> T): T? = try {
    block()
} catch (cancelled: CancellationException) {
    throw cancelled
} catch (_: Exception) {
    null
}

/**
 * The outcome line of a presence request on the child's page (038 FR-019): who collected the child, the request
 * cancelled, or the guardian's own answer (the chosen slot included). Null for another item type or nothing yet.
 */
@Composable
internal fun rememberPresenceOutcome(api: PresenceApi, item: ChildItem, zone: ZoneId): String? {
    if (item.itemType != PRESENCE_ITEM_TYPE) return null
    var detail by rememberKept("presence-outcome/${item.noticeId}") { mutableStateOf<PresenceDetail?>(null) }
    LoadEffect("presence-outcome/${item.noticeId}") { quietly { api.detail(item.noticeId) }?.let { detail = it } ?: markFailed() }
    return detail?.let { presenceOutcome(it, zone) }
}

@Composable
internal fun presenceOutcome(detail: PresenceDetail, zone: ZoneId): String? = when {
    detail.handover != null -> stringResource(R.string.presence_app_collected, detail.handover.collector, presenceTime(detail.handover.at, zone))
    detail.state == "cancelled" -> detail.stateLabel.ifBlank { null }
    else -> detail.myAnswer?.label
}

/**
 * The pupil record's banner while the pupil has an open request (038 FR-022), for request handlers only:
 * «ردود الأولياء answered/total» opens its tracking page. Nothing shows when there is none or the read fails.
 */
@Composable
fun PresenceRecordBanner(api: PresenceApi, studentId: String, onOpen: (String) -> Unit) {
    var open by rememberKept("presence-banner/$studentId") { mutableStateOf<PresenceDetail?>(null) }
    LoadEffect("presence-banner/$studentId") {
        open = quietly {
            api.list("open").firstOrNull { it.studentId == studentId }?.let { api.detail(it.requestId) }
        }
    }
    val detail = open ?: return
    val counts = detail.counts
    MbBanner(
        kind = if (detail.urgent) MbBannerKind.Warning else MbBannerKind.Info,
        text = detail.title,
        modifier = Modifier.padding(horizontal = LocalMbSpacing.current.s4, vertical = LocalMbSpacing.current.s1),
        actionLabel = if (counts != null) stringResource(R.string.presence_replies, counts.answered, counts.total)
        else stringResource(R.string.presence_app_tracking_title),
        onAction = { onOpen(detail.id) },
    )
}
