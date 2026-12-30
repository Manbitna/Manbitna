package com.manbitna.app.presence

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import com.manbitna.app.ui.LocalInviter
import com.manbitna.app.ui.LocalMbDigits
import kotlinx.coroutines.launch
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
    onManageGuardians: (studentId: String) -> Unit = {},
    onCallPupil: (studentId: String, requestId: String) -> Unit = { _, _ -> },
) {
    LoadEffect("presence-group", vm, vm.groupId) { if (!vm.load()) markFailed() }
    val group = vm.group
    if (group == null) {
        vm.problem?.let { PresenceUnloaded(it, modifier) { vm.load() } } ?: MbSkeleton(modifier = modifier)
        return
    }
    val scope = rememberCoroutineScope()
    GroupTrackingContent(group, api, queue, onOpenRequest, modifier, null, onManageGuardians, onCallPupil) { scope.launch { vm.load() } }
}

@Composable
internal fun GroupTrackingContent(
    group: PresenceGroup,
    api: PresenceApi,
    queue: QueueSource,
    onOpenRequest: (String) -> Unit,
    modifier: Modifier = Modifier,
    preview: JSONObject? = null,
    onManageGuardians: (studentId: String) -> Unit = {},
    onCallPupil: (studentId: String, requestId: String) -> Unit = { _, _ -> },
    /** A row was handed over here: the counts above are read again. */
    onHandedOver: () -> Unit = {},
) {
    val space = LocalMbSpacing.current
    val context = LocalContext.current
    val digits = LocalMbDigits.current
    val inviter = LocalInviter.current
    var handing by remember { mutableStateOf<PresenceDetail?>(null) }
    var handed by remember { mutableIntStateOf(0) }
    val call = stringResource(R.string.presence_app_call)
    val handOver = stringResource(R.string.presence_app_handover)
    val manage = stringResource(R.string.presence_manage_guardians)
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
        refreshKey = handed,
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
            val student = item.optString("studentId")
            val noGuardian = item.optBoolean("noGuardian")
            val open = state !in setOf("handedOver", "cancelled", "closed")
            // As the server's web row (FR-065): whoever is on the way is handed over next, the others are called.
            val calling = MbDataAction(call, R.drawable.ic_phone) { onCallPupil(student, id) }.takeIf { open && group.canCall }
            val handingOver = MbDataAction(handOver, R.drawable.ic_circle_check) { run { handing = api.detail(id) } }
                .takeIf { open && item.optBoolean("urgent", true) }
            val reminding = MbDataAction(remind, R.drawable.ic_bell) {
                run { api.remind(id).let { inviter?.say(remindedText(context, it, digits)) } }
            }.takeIf { !item.optBoolean("answered") && state == "noAnswer" }
            val actions = if (state == "coming" || state == "someoneElse") listOfNotNull(handingOver, calling) else listOfNotNull(calling, handingOver, reminding)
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
                button = actions.firstOrNull(),
                menu = actions.drop(1) + listOfNotNull(
                    MbDataAction(manage, R.drawable.ic_users) { onManageGuardians(student) }.takeIf { noGuardian },
                    MbDataAction(openRequest, R.drawable.ic_user) { onOpenRequest(id) },
                ),
            )
        },
    )
    handing?.let { detail ->
        HandoverSheet(remember(detail.id) { OfficeTrackingViewModel(api, detail.id) }, detail) {
            handing = null
            handed++
            onHandedOver()
        }
    }
}
