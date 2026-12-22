package com.manbitna.app.presence

import com.manbitna.app.home.LoadEffect
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSkeleton

/**
 * The group request from a cancelled session (038 FR-021, FR-022): «ردود الأولياء n/m», the counts by answer and one
 * line per pupil, in the server's order (what needs action first). A row opens that pupil's tracking page.
 */
@Composable
fun GroupTrackingScreen(vm: GroupTrackingViewModel, onOpenRequest: (String) -> Unit, modifier: Modifier = Modifier) {
    LoadEffect("presence-group", vm, vm.groupId) { if (!vm.load()) markFailed() }
    val group = vm.group
    if (group == null) {
        if (vm.problem != null) PresencePage(modifier) { PresenceProblem(vm.problem) } else MbSkeleton(modifier = modifier)
        return
    }
    GroupTrackingContent(group, onOpenRequest, modifier)
}

@Composable
internal fun GroupTrackingContent(group: PresenceGroup, onOpenRequest: (String) -> Unit, modifier: Modifier = Modifier) {
    PresencePage(modifier) {
        PresenceText(group.sessionLabel, strong = true)
        PresenceText(group.repliesLabel)
        PresenceText(countsLine(group.counts), quiet = true)
        PresenceText("${stringResource(R.string.presence_app_waiting_place)}: ${group.waitingPlace}", quiet = true)
        group.escalatedTo?.let { PresenceText(stringResource(R.string.presence_app_escalated_to, it), quiet = true) }
        MbListCard {
            group.rows.forEachIndexed { i, row ->
                MbListRow(
                    primary = row.studentName,
                    secondary = listOfNotNull(row.firstGuardian, row.answerLabel ?: row.stateLabel, row.sinceLabel ?: stringResource(R.string.presence_app_minutes_ago, row.minutesSince))
                        .joinToString(" · "),
                    chevron = true,
                    showDivider = i < group.rows.lastIndex,
                    onClick = { onOpenRequest(row.requestId) },
                )
            }
        }
    }
}
