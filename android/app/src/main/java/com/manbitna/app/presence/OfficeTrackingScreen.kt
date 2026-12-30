package com.manbitna.app.presence

import androidx.compose.foundation.layout.padding
import android.content.Context
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.home.LoadEffect
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDetailRow
import com.manbitna.app.ui.components.MbDetails
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbLink
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbSpacing
import java.time.ZoneId
import kotlinx.coroutines.launch

/**
 * The office tracking page of one pupil's request (038 FR-021 to FR-026, FR-032): each guardian's answer, a call from
 * the 004 call sheet (only with the contact permission, FR-024), reminder, «سُلِّم», cancel with a reason, closing a
 * meeting, and the history. The reason shows here and nowhere on cards (FR-046).
 */
@Composable
fun OfficeTrackingScreen(
    vm: OfficeTrackingViewModel,
    zone: ZoneId,
    onOpenGroup: (String) -> Unit,
    modifier: Modifier = Modifier,
    /** FR-065: the pupil's family tab, and the pupil's call sheet about this request. */
    onManageGuardians: (studentId: String) -> Unit = {},
    onCallPupil: (studentId: String) -> Unit = {},
) {
    LoadEffect("presence-tracking", vm, vm.requestId) { if (!vm.load()) markFailed() }
    val detail = vm.detail
    if (detail == null) {
        if (vm.justSent) {
            val scope = rememberCoroutineScope()
            PresencePage(modifier) {
                MbBanner(MbBannerKind.Success, stringResource(R.string.presence_app_sent))
                val problem = vm.problem
                if (problem == null || vm.busy) MbSkeleton()
                else MbBanner(
                    MbBannerKind.Error, presenceProblemText(problem),
                    actionLabel = stringResource(R.string.sync_retry), onAction = { scope.launch { vm.load() } },
                )
            }
            return
        }
        vm.problem?.let { PresenceUnloaded(it, modifier) { vm.load() } } ?: MbSkeleton(modifier = modifier)
        return
    }
    OfficeTrackingContent(vm, detail, zone, onOpenGroup, modifier, onManageGuardians, onCallPupil)
}

@Composable
internal fun OfficeTrackingContent(
    vm: OfficeTrackingViewModel,
    detail: PresenceDetail,
    zone: ZoneId,
    onOpenGroup: (String) -> Unit,
    modifier: Modifier = Modifier,
    onManageGuardians: (studentId: String) -> Unit = {},
    onCallPupil: (studentId: String) -> Unit = {},
) {
    val scope = rememberCoroutineScope()
    val dial = rememberDialler()
    var handover by rememberSaveable(detail.id) { mutableStateOf(false) }
    var cancel by rememberSaveable(detail.id) { mutableStateOf(false) }
    var cancelReason by rememberSaveable(detail.id) { mutableStateOf("") }
    PresencePage(modifier) {
        if (vm.justSent && detail.open) MbBanner(MbBannerKind.Success, stringResource(R.string.presence_app_sent))
        PresenceHeader(detail)
        MbDetails(
            listOfNotNull(
                detail.reasonLabel?.let { MbDetailRow(stringResource(R.string.presence_app_reason), it) },
                detail.waitingPlace?.let { MbDetailRow(stringResource(R.string.presence_app_waiting_place), it) },
                detail.note?.let { MbDetailRow(stringResource(R.string.presence_app_note), it) },
                detail.subject?.let { MbDetailRow(stringResource(R.string.presence_app_subject), it) },
            ),
        )
        if (detail.state == "cancelled") MbBanner(MbBannerKind.Info, stringResource(R.string.presence_app_cancelled_reason, detail.cancelReason.orEmpty()))
        detail.handover?.let { MbBanner(MbBannerKind.Success, stringResource(R.string.presence_app_collected, it.collector, presenceTime(it.at))) }
        detail.groupId?.let { group -> MbLink(stringResource(R.string.presence_app_tracking_title), { onOpenGroup(group) }) }
        vm.reminded?.let { MbBanner(if (it.reminded == 0) MbBannerKind.Warning else MbBannerKind.Success, remindedText(LocalContext.current, it, LocalMbDigits.current)) }
        PresenceProblem(vm.problem)
        MbSectionHeader(stringResource(R.string.presence_app_recipients))
        if (detail.noGuardian) {
            MbStatusChip(MbStatusKind.Absent, stringResource(R.string.presence_row_no_guardian))
            MbButtonRow { button ->
                MbButton(stringResource(R.string.presence_manage_guardians), { onManageGuardians(detail.studentId) }, button, MbButtonVariant.Secondary)
                if (detail.canCall && detail.open) {
                    MbButton(stringResource(R.string.presence_app_call), { onCallPupil(detail.studentId) }, button, MbButtonVariant.Secondary, icon = R.drawable.ic_phone)
                }
            }
        } else MbListCard {
            detail.recipients.forEachIndexed { i, g ->
                MbListRow(
                    primary = "${g.name} (${g.relationship})",
                    secondary = g.stateLabel,
                    showDivider = i < detail.recipients.lastIndex,
                    trailing = if (detail.canCall && detail.open) {
                        { MbLink(stringResource(R.string.presence_app_call), { scope.launch { vm.startCall(g.guardianId, dial) } }) }
                    } else null,
                )
            }
        }
        if (detail.open) {
            MbButtonRow(more = listOf(MbDataAction(stringResource(R.string.presence_app_cancel), R.drawable.ic_x, danger = true) { cancel = true })) { button ->
                // FR-065: a reminder only while a guardian who received the request still has to answer.
                if (detail.recipients.any { it.answer == null }) {
                    MbButton(stringResource(R.string.presence_app_remind), { scope.launch { vm.remind() } }, button, MbButtonVariant.Secondary, loading = vm.busy)
                }
                if (detail.urgent) MbButton(stringResource(R.string.presence_app_handover), { handover = true }, button)
                else MbButton(stringResource(R.string.presence_app_close), { scope.launch { vm.close() } }, button)
            }
        }
        if (detail.history.isNotEmpty()) {
            MbSectionHeader(stringResource(R.string.presence_app_history))
            MbListCard {
                detail.history.forEachIndexed { i, e ->
                    MbListRow(primary = e.label, secondary = "${e.actor} · ${presenceTime(e.at)}", showDivider = i < detail.history.lastIndex)
                }
            }
        }
    }
    if (handover) HandoverSheet(vm, detail, onDismiss = { handover = false })
    if (cancel) {
        MbDialog(
            title = stringResource(R.string.presence_app_cancel),
            body = detail.studentName,
            confirmLabel = stringResource(R.string.presence_app_cancel),
            onConfirm = { scope.launch { if (vm.cancel(cancelReason)) cancel = false } },
            onDismiss = { cancel = false },
            destructive = true,
            reasonRequired = true,
            reason = cancelReason,
            onReasonChange = { cancelReason = it.take(NOTE_MAX) },
            reasonLabel = stringResource(R.string.presence_app_cancel_reason),
        )
    }
    vm.call?.let { CallOutcomeSheet(vm) }
}

@Composable
internal fun countsLine(c: PresenceCounts): String = listOf(
    R.string.presence_app_count_coming to c.coming,
    R.string.presence_app_count_someone_else to c.someoneElse,
    R.string.presence_app_count_call_me to c.callMe,
    R.string.presence_app_count_no_answer to c.noAnswer,
    R.string.presence_app_count_not_reached to c.notReached,
    R.string.presence_app_count_no_guardian to c.noGuardian,
    R.string.presence_app_count_handed_over to c.handedOver,
).filter { (_, n) -> n > 0 }.map { (label, n) -> stringResource(label, n) }.joinToString(" · ")

/** What a reminder did (FR-065): how many guardians it reached, and how many the office must call. */
internal fun remindedText(context: Context, done: PresenceReminder, digits: MbDigits): String = digits.format(
    when {
        done.reminded == 0 -> context.getString(R.string.presence_app_remind_nobody)
        done.unreachable > 0 -> context.getString(R.string.presence_app_reminded_some, done.reminded.toString(), done.unreachable.toString())
        else -> context.getString(R.string.presence_app_reminded, done.reminded.toString())
    },
)

/** Opens the dialler with the call sheet's `tel:` URI; never places the call itself. */
@Composable
internal fun rememberDialler(): (String) -> Unit {
    val context = LocalContext.current
    return remember(context) {
        { uri: String ->
            val target = Uri.parse(uri)
            if (target.scheme == "tel") {
                try {
                    context.startActivity(Intent(Intent.ACTION_DIAL, target))
                } catch (_: ActivityNotFoundException) {
                    Toast.makeText(context, R.string.inbox_dialer_unavailable, Toast.LENGTH_SHORT).show()
                }
            }
        }
    }
}

/** The 004 outcome of the call just made (تم الرد، لا رد، رقم خاطئ، تُركت رسالة). */
@Composable
private fun CallOutcomeSheet(vm: OfficeTrackingViewModel) {
    val scope = rememberCoroutineScope()
    var selected by rememberSaveable { mutableStateOf<String?>(null) }
    val options = CALL_OUTCOMES.map { (code, label) -> MbOption(code, stringResource(label)) }
    MbBottomSheet(
        onDismiss = vm::skipOutcome,
        title = stringResource(R.string.presence_app_outcome_title),
        footer = {
            com.manbitna.app.ui.components.MbSheetButtons(
                confirm = stringResource(R.string.contact_outcome_save),
                enabled = selected != null && !vm.busy,
                loading = vm.busy,
                onCancel = vm::skipOutcome,
                onConfirm = { selected?.let { code -> scope.launch { vm.outcome(code) } } },
            )
        },
    ) {
        Column(Modifier.padding(horizontal = LocalMbSpacing.current.s4), verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s2)) {
            com.manbitna.app.ui.components.MbRadioGroup(
                options = options,
                selectedId = selected,
                onSelect = { selected = it },
                legend = stringResource(R.string.contact_outcome_label),
            )
        }
    }
}

/** «سُلِّم» (FR-025): a guardian who was asked, the person named in «سيأتي شخص آخر», or someone the office names. */
@Composable
internal fun HandoverSheet(vm: OfficeTrackingViewModel, detail: PresenceDetail, onDismiss: () -> Unit) {
    val scope = rememberCoroutineScope()
    var kind by rememberSaveable { mutableStateOf(if (detail.recipients.isEmpty()) "other" else "guardian") }
    var guardian by rememberSaveable { mutableStateOf(detail.recipients.firstOrNull()?.guardianId) }
    var name by rememberSaveable { mutableStateOf("") }
    var relationship by rememberSaveable { mutableStateOf("") }
    val named = detail.recipients.mapNotNull { it.answer }.firstOrNull { it.kind == "someoneElse" }
    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.presence_app_handover_title),
        footer = {
            MbButton(stringResource(R.string.presence_app_handover), {
                scope.launch {
                    val input = when (kind) {
                        "guardian" -> PresenceHandoverInput("guardian", guardianId = guardian)
                        "namedPerson" -> PresenceHandoverInput("namedPerson", collectorName = named?.otherName, collectorRelationship = named?.otherRelationship)
                        else -> PresenceHandoverInput("other", collectorName = name.trim(), collectorRelationship = relationship.trim().ifEmpty { null })
                    }
                    if (vm.handover(input)) onDismiss()
                }
            }, Modifier.fillMaxWidth(), loading = vm.busy)
        },
    ) {
        Column(Modifier.padding(horizontal = LocalMbSpacing.current.s4), verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s3)) {
            MbRadioGroup(
                options = listOfNotNull(
                    MbOption("guardian", stringResource(R.string.presence_app_collector_guardian)).takeIf { detail.recipients.isNotEmpty() },
                    named?.let { MbOption("namedPerson", stringResource(R.string.presence_app_collector_named), detail = it.label) },
                    MbOption("other", stringResource(R.string.presence_app_collector_other)),
                ),
                selectedId = kind,
                onSelect = { kind = it },
                legend = stringResource(R.string.presence_app_handover_title),
            )
            when (kind) {
                "guardian" -> MbRadioGroup(
                    options = detail.recipients.map { MbOption(it.guardianId, "${it.name} (${it.relationship})") },
                    selectedId = guardian,
                    onSelect = { guardian = it },
                    legend = stringResource(R.string.presence_app_recipients),
                )
                "other" -> {
                    MbTextField(name, { name = it.take(80) }, stringResource(R.string.presence_app_collector_name))
                    MbTextField(relationship, { relationship = it.take(40) }, stringResource(R.string.presence_app_collector_relationship))
                }
            }
            PresenceProblem(vm.problem)
        }
    }
}
