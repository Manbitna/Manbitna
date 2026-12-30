package com.manbitna.app.presence

import com.manbitna.app.home.LoadEffect
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.home.family.dialTarget
import com.manbitna.app.home.family.rememberSchoolDialer
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbLink
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTimePicker
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.launch

/**
 * The guardian's request detail (038 FR-013 to FR-017): reason, waiting place, the three urgent answers or the meeting
 * slots, the co-guardians' answers and a one-tap call to the school. Opened from the push, the Home card or the
 * child's page, never from الرسائل (FR-020). [onReplyPrivately] opens the item's own private reply (005 FR-013).
 */
@Composable
fun GuardianRequestScreen(
    vm: GuardianRequestViewModel,
    zone: ZoneId,
    modifier: Modifier = Modifier,
    onReplyPrivately: (() -> Unit)? = null,
) {
    LoadEffect("presence-guardian", vm, vm.requestId) { if (!vm.load()) markFailed() }
    val detail = vm.detail
    if (detail == null) {
        if (vm.problem != null) MbEmptyState(text = stringResource(R.string.presence_app_unavailable), modifier = modifier)
        else MbSkeleton(modifier = modifier)
        return
    }
    GuardianRequestContent(vm, detail, zone, modifier, onReplyPrivately)
}

private const val COMING = "coming"
private const val SOMEONE_ELSE = "someoneElse"
private const val CALL_ME = "callMe"

@Composable
internal fun GuardianRequestContent(
    vm: GuardianRequestViewModel,
    detail: PresenceDetail,
    zone: ZoneId,
    modifier: Modifier = Modifier,
    onReplyPrivately: (() -> Unit)? = null,
) {
    val scope = rememberCoroutineScope()
    val dial = rememberSchoolDialer()
    var someoneElse by rememberSaveable(detail.id) { mutableStateOf(false) }
    PresencePage(modifier) {
        PresenceHeader(detail)
        if (detail.state == "cancelled") {
            MbBanner(MbBannerKind.Info, stringResource(R.string.presence_app_cancelled_reason, detail.cancelReason.orEmpty()))
        }
        detail.handover?.let { MbBanner(MbBannerKind.Success, stringResource(R.string.presence_app_collected, it.collector, presenceTime(it.at))) }
        MbDetails(requestRows(detail))
        detail.myAnswer?.let { PresenceText(stringResource(R.string.presence_app_your_answer, it.label), strong = true) }
            ?: detail.labels?.takeIf { detail.open }?.let { PresenceText(it.waiting, quiet = true) }
        PresenceProblem(vm.problem)
        if (detail.canAnswer && detail.urgent) {
            val labels = detail.labels
            var choice by rememberSaveable(detail.id) { mutableStateOf(COMING) }
            MbRadioGroup(
                options = listOf(
                    MbOption(COMING, labels?.coming ?: stringResource(R.string.presence_app_quick_coming)),
                    MbOption(SOMEONE_ELSE, labels?.someoneElse.orEmpty()),
                    MbOption(CALL_ME, labels?.callMe ?: stringResource(R.string.presence_app_quick_call_me)),
                ),
                selectedId = choice,
                onSelect = { choice = it },
                legend = stringResource(R.string.presence_app_answer_legend),
            )
            if (choice == COMING) {
                PresenceText(stringResource(R.string.presence_app_eta), quiet = true)
                EtaChoice(vm.eta) { vm.eta = it }
            }
            MbButton(
                stringResource(R.string.presence_app_send_answer),
                {
                    when (choice) {
                        COMING -> scope.launch { vm.coming() }
                        SOMEONE_ELSE -> someoneElse = true
                        else -> scope.launch { vm.callMe() }
                    }
                },
                Modifier.fillMaxWidth(), loading = vm.busy,
            )
        }
        if (detail.canAnswer && !detail.urgent) MeetingAnswers(vm, detail, zone, onReplyPrivately)
        if (detail.coGuardians.isNotEmpty()) {
            MbSectionHeader(stringResource(R.string.presence_app_co_guardians))
            MbListCard {
                detail.coGuardians.forEachIndexed { i, g ->
                    MbListRow(
                        primary = "${g.name} (${g.relationship})",
                        secondary = g.answer?.label ?: stringResource(R.string.presence_app_no_answer_yet),
                        showDivider = i < detail.coGuardians.lastIndex,
                    )
                }
            }
        }
        detail.schoolPhone?.takeIf { dialTarget(it) != null }?.let { phone ->
            MbButton(stringResource(R.string.presence_app_call_school), { dial(phone) }, Modifier.fillMaxWidth(), MbButtonVariant.Tinted)
        }
    }
    if (someoneElse) SomeoneElseSheet(vm, onDismiss = { someoneElse = false })
}

/** The title, the pupil and the state; «عاجل» in words, never colour alone. */
@Composable
internal fun PresenceHeader(detail: PresenceDetail) {
    PresenceText(detail.title, strong = true)
    PresenceText(detail.studentName, quiet = true)
    MbStatusChip(
        kind = if (detail.urgent && detail.open) MbStatusKind.Absent else MbStatusKind.Neutral,
        label = listOfNotNull(stringResource(R.string.presence_app_urgent).takeIf { detail.urgent }, detail.stateLabel.ifBlank { null })
            .joinToString(" · "),
    )
}

@Composable
private fun requestRows(detail: PresenceDetail): List<MbDetailRow> = listOfNotNull(
    detail.reasonLabel?.let { MbDetailRow(stringResource(R.string.presence_app_reason), it) },
    detail.waitingPlace?.let { MbDetailRow(stringResource(R.string.presence_app_waiting_place), it) },
    detail.note?.let { MbDetailRow(stringResource(R.string.presence_app_note), it) },
    detail.subject?.let { MbDetailRow(stringResource(R.string.presence_app_subject), it) },
    detail.message?.let { MbDetailRow(stringResource(R.string.presence_app_message), it) },
    detail.replyBy?.let { MbDetailRow(stringResource(R.string.presence_app_reply_by_label), presenceTime(it)) },
)

@Composable
internal fun EtaChoice(selected: Int?, onSelect: (Int) -> Unit) {
    MbSegmented(
        options = ETA_MINUTES.map { MbOption(it.toString(), stringResource(etaLabel(it))) },
        selectedId = selected?.toString().orEmpty(),
        onSelect = { onSelect(it.toInt()) },
        modifier = Modifier.fillMaxWidth(),
    )
}

/** Non-urgent: pick a slot, propose another time when allowed, or reply privately (FR-014). */
@Composable
private fun MeetingAnswers(vm: GuardianRequestViewModel, detail: PresenceDetail, zone: ZoneId, onReplyPrivately: (() -> Unit)?) {
    val scope = rememberCoroutineScope()
    if (detail.slots.isNotEmpty()) {
        MbSectionHeader(stringResource(R.string.presence_app_slots))
        MbListCard {
            detail.slots.forEachIndexed { i, slot ->
                MbListRow(
                    primary = slot.label,
                    selected = detail.myAnswer?.slotId == slot.id,
                    showDivider = i < detail.slots.lastIndex,
                    trailing = { MbLink(stringResource(R.string.presence_app_pick_slot), { scope.launch { vm.pickSlot(slot.id) } }) },
                )
            }
        }
    }
    if (detail.slotPolicy == "slotsOrPropose" || detail.slotPolicy == "guardianProposes") {
        MbSectionHeader(stringResource(R.string.presence_app_propose))
        MbDatePicker(stringResource(R.string.presence_app_date), vm.proposeDate, { vm.proposeDate = it }, today = LocalDate.now(zone))
        MbTimePicker(stringResource(R.string.presence_app_time), vm.proposeTime, { vm.proposeTime = it })
        MbButton(stringResource(R.string.presence_app_send_answer), { scope.launch { vm.propose(zone) } }, Modifier.fillMaxWidth(), loading = vm.busy)
    }
    onReplyPrivately?.let { MbLink(stringResource(R.string.presence_app_reply_privately), it) }
}
