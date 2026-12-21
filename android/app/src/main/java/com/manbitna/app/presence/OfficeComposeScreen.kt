package com.manbitna.app.presence

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbLink
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.launch

/**
 * The office compose screen from a pupil's record (038 FR-001 to FR-008): urgent with one of three preset reasons and
 * an optional note, or a meeting with up to five slots and a reply-by date. Recipients show their 002 flags; the
 * escalation delay and the lock-screen text are shown before sending.
 */
@Composable
fun OfficeComposeScreen(
    vm: OfficeComposeViewModel,
    zone: ZoneId,
    onSent: (String) -> Unit,
    onOpenRequest: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    LaunchedEffect(vm.studentId) { if (vm.page == null) vm.load() }
    val page = vm.page
    if (page == null) {
        if (vm.problem != null) PresencePage(modifier) { PresenceProblem(vm.problem) } else MbSkeleton(modifier = modifier)
        return
    }
    OfficeComposeContent(vm, page, zone, onSent, onOpenRequest, modifier)
}

@Composable
internal fun OfficeComposeContent(
    vm: OfficeComposeViewModel,
    page: PresenceRecipientPage,
    zone: ZoneId,
    onSent: (String) -> Unit,
    onOpenRequest: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val urgent = vm.urgency == URGENT
    PresencePage(modifier) {
        PresenceText(page.studentName, strong = true)
        MbSegmented(
            options = listOf(MbOption(URGENT, stringResource(R.string.presence_app_urgent)), MbOption(NON_URGENT, stringResource(R.string.presence_app_non_urgent))),
            selectedId = vm.urgency,
            onSelect = { scope.launch { vm.load(it) } },
            modifier = Modifier.fillMaxWidth(),
        )
        val existing = page.openUrgentRequestId?.takeIf { urgent }
        if (existing != null) {
            MbBanner(MbBannerKind.Warning, stringResource(R.string.presence_app_open_urgent), actionLabel = stringResource(R.string.presence_app_open_existing), onAction = { onOpenRequest(existing) })
            return@PresencePage
        }
        if (urgent) {
            MbRadioGroup(
                options = URGENT_REASONS.map { MbOption(it, stringResource(reasonLabel(it))) },
                selectedId = vm.reason,
                onSelect = { vm.reason = it },
                legend = stringResource(R.string.presence_app_reason),
            )
            MbTextArea(vm.note, { vm.note = it }, stringResource(R.string.presence_app_note), maxChars = NOTE_MAX, help = stringResource(R.string.presence_app_note_hint))
        } else {
            MbTextField(vm.subject, { vm.subject = it.take(120) }, stringResource(R.string.presence_app_subject))
            MbTextArea(vm.message, { vm.message = it.take(2000) }, stringResource(R.string.presence_app_message))
            MbRadioGroup(
                options = listOf("slots", "slotsOrPropose", "guardianProposes").map { MbOption(it, stringResource(policyLabel(it))) },
                selectedId = vm.slotPolicy,
                onSelect = { vm.slotPolicy = it },
                legend = stringResource(R.string.presence_app_slots),
            )
            if (vm.slotPolicy != "guardianProposes") SlotEditor(vm, zone)
            MbDatePicker(stringResource(R.string.presence_app_reply_by_label), vm.replyBy, { vm.replyBy = it }, today = LocalDate.now(zone))
        }
        MbSectionHeader(stringResource(R.string.presence_app_recipients))
        page.guardians.forEach { g ->
            MbCheckbox(g.guardianId in vm.selected, { vm.toggle(g.guardianId) }, "${g.name} (${g.relationship})")
            PresenceText(recipientFlags(g), quiet = true)
        }
        if (urgent) PresenceText(stringResource(R.string.presence_app_escalation_line, page.escalationMinutes), quiet = true)
        PresenceText(stringResource(R.string.presence_app_lock_preview), quiet = true)
        PresenceText(page.pushPreview)
        if (vm.needsConfirmation) {
            MbBanner(MbBannerKind.Warning, stringResource(R.string.presence_app_no_reachable))
            MbCheckbox(vm.confirmed, { vm.confirmed = it }, stringResource(R.string.presence_app_confirm_send))
        }
        PresenceProblem(vm.problem)
        MbButton(stringResource(R.string.presence_app_send), {
            scope.launch { if (vm.send(zone)) vm.sent?.let { onSent(it.id) } }
        }, Modifier.fillMaxWidth(), if (urgent) MbButtonVariant.Danger else MbButtonVariant.Primary, loading = vm.busy)
    }
}

@Composable
private fun recipientFlags(g: PresenceRecipient): String = listOfNotNull(
    stringResource(R.string.presence_app_flag_attendance).takeIf { g.receivesAttendance },
    stringResource(R.string.presence_app_flag_verified).takeIf { g.numberVerified },
    stringResource(if (g.appActive) R.string.presence_app_flag_app else R.string.presence_app_flag_no_app),
).joinToString(" · ")

@Composable
private fun SlotEditor(vm: OfficeComposeViewModel, zone: ZoneId) {
    vm.slots.forEachIndexed { i, slot ->
        MbDatePicker(stringResource(R.string.presence_app_date), slot.date, { vm.slots[i] = slot.copy(date = it) }, today = LocalDate.now(zone))
        MbTextField(slot.time, { vm.slots[i] = slot.copy(time = it) }, stringResource(R.string.presence_app_time), kind = MbFieldKind.Time)
        if (vm.slots.size > 1) MbLink(stringResource(R.string.presence_app_remove_slot), { vm.slots.removeAt(i) })
    }
    if (vm.slots.size < MAX_SLOTS) MbLink(stringResource(R.string.presence_app_add_slot), { vm.slots.add(SlotDraft()) })
}
