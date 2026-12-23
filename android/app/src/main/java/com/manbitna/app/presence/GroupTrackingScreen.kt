package com.manbitna.app.presence

import com.manbitna.app.home.LoadEffect
import androidx.compose.runtime.Composable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.followup.QueueScreen
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import org.json.JSONObject
import com.manbitna.app.ui.components.MbSkeleton

/**
 * The group request from a cancelled session (038 FR-021, FR-022): «ردود الأولياء n/m» and the counts by answer above
 * the pupils as a data view (046 T017). A row opens that pupil's tracking page.
 */
@Composable
fun GroupTrackingScreen(
    vm: GroupTrackingViewModel,
    api: PresenceApi,
    queue: QueueSource,
    onOpenRequest: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    LoadEffect("presence-group", vm, vm.groupId) { if (!vm.load()) markFailed() }
    val group = vm.group
    if (group == null) {
        if (vm.problem != null) PresencePage(modifier) { PresenceProblem(vm.problem) } else MbSkeleton(modifier = modifier)
        return
    }
    GroupTrackingContent(group, api, queue, onOpenRequest, modifier)
}

@Composable
internal fun GroupTrackingContent(
    group: PresenceGroup,
    api: PresenceApi,
    queue: QueueSource,
    onOpenRequest: (String) -> Unit,
    modifier: Modifier = Modifier,
    preview: JSONObject? = null,
) {
    val space = LocalMbSpacing.current
    val remind = stringResource(R.string.presence_remind)
    val openRequest = stringResource(R.string.presence_open)
    QueueScreen(
        source = queue,
        path = "/presence-request-groups/${group.groupId}/rows",
        views = listOf(
            "noanswer" to stringResource(R.string.presence_view_no_answer),
            "coming" to stringResource(R.string.presence_view_coming),
            "all" to stringResource(R.string.behaviour_filter_all),
        ),
        filters = emptyList(),
        searchLabel = stringResource(R.string.presence_search),
        emptyText = stringResource(R.string.presence_web_empty),
        printName = stringResource(R.string.presence_ios_group_title),
        modifier = modifier.fillMaxSize().background(LocalMbColors.current.bg),
        onOpen = { onOpenRequest(it.getString("requestId")) },
        preview = preview,
        header = {
            Column(Modifier.fillMaxWidth().padding(vertical = space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                PresenceText(group.sessionLabel, strong = true)
                PresenceText(group.repliesLabel)
                PresenceText(countsLine(group.counts), quiet = true)
                PresenceText("${stringResource(R.string.presence_app_waiting_place)}: ${group.waitingPlace}", quiet = true)
                group.escalatedTo?.let { PresenceText(stringResource(R.string.presence_app_escalated_to, it), quiet = true) }
            }
        },
        row = { item, _, run ->
            val id = item.getString("requestId")
            val state = item.getString("state")
            fun text(key: String) = if (item.isNull(key)) "" else item.optString(key)
            MbDataRow(
                id = id,
                title = item.getString("studentName"),
                second = listOf(text("sinceLabel"), text("firstGuardian")).filter { it.isNotEmpty() }.joinToString(" · "),
                chip = MbDataChip(
                    when (state) {
                        "callMe", "notReached" -> MbStatusKind.Absent
                        "noAnswer" -> MbStatusKind.Late
                        "coming", "someoneElse", "answered", "handedOver" -> MbStatusKind.Present
                        else -> MbStatusKind.Neutral
                    },
                    text("answerLabel").ifEmpty { text("stateLabel") },
                ),
                // As the server's web row: an open request nobody answered, and a guardian the reminder can reach.
                button = if (!item.optBoolean("answered") && state !in setOf("notReached", "cancelled", "closed")) {
                    MbDataAction(remind, R.drawable.ic_bell) { run { api.remind(id) } }
                } else {
                    null
                },
                menu = listOf(MbDataAction(openRequest, R.drawable.ic_user) { onOpenRequest(id) }),
            )
        },
    )
}
