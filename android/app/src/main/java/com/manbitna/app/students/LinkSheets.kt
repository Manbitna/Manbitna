package com.manbitna.app.students

import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbSheetButtons
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.GuardianLinkView
import com.manbitna.api.students.Relationship
import com.manbitna.api.students.StudentDetail
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch
import java.time.LocalDate

/** Effective-dated guardian link change sheet (002 T103; FR-007, US4-2). */
@Composable
fun ChangeLinkSheet(
    viewModel: LinkSheetsViewModel,
    studentId: String,
    link: GuardianLinkView,
    /** Every current guardian: who may pay next (FR-028). */
    all: List<GuardianLinkView>,
    onUpdated: (StudentDetail) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val space = LocalMbSpacing.current
    val state = viewModel.uiState
    val zone = LocalMbDateSettings.current.zoneId
    var effectiveOn by remember(link) { mutableStateOf(LocalDate.now(zone).toString()) }
    var relationship by remember(link) { mutableStateOf(link.relationship) }
    var receivesAttendance by remember(link) { mutableStateOf(link.flags?.receivesAttendance ?: true) }
    var canSeeCharges by remember(link) { mutableStateOf(link.flags?.canSeeCharges ?: false) }
    var isPayer by remember(link) { mutableStateOf(link.flags?.isPayer ?: false) }
    var reason by remember { mutableStateOf("") }
    var payer by remember(link) { mutableStateOf(PayerChoice.Ask) }
    // Unticking «الدافع» of the only payer: somebody else pays, or nobody on purpose.
    val payers = if (isPayer) null else payersAfter(link, all) ?: all.filter { it.guardianId != link.guardianId }.takeIf { state.needsPayer }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.links_change_title, link.displayName),
        modifier = modifier,
        footer = {
            MbSheetButtons(
                confirm = stringResource(R.string.links_change_confirm),
                onConfirm = {
                    scope.launch {
                        studentRequest {
                            viewModel.changeLink(
                                studentId = studentId,
                                guardianId = link.guardianId,
                                effectiveOn = effectiveOn,
                                reason = reason,
                                relationship = relationship,
                                receivesAttendance = receivesAttendance,
                                canSeeCharges = canSeeCharges,
                                isPayer = isPayer,
                                payer = if (payers == null) PayerChoice.Ask else payer,
                            )
                        }
                        viewModel.uiState.updatedStudent?.let(onUpdated)
                    }
                },
                onCancel = onDismiss,
                loading = state.busy,
                enabled = reason.trim().length >= 3 && (payers == null || payer.said),
            )
        },
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (state.errorMessage != null) MbBanner(kind = MbBannerKind.Error, text = state.errorMessage)
            MbDateField(
                value = effectiveOn,
                onValueChange = { effectiveOn = it },
                label = stringResource(R.string.links_field_effective_on),
                help = stringResource(R.string.links_effective_help),
                required = true,
            )
            MbSelect(
                options = Relationship.assignable.map { MbOption(it.wire, stringResource(StudentLabels.relationship(it))) },
                selectedId = relationship.wire,
                onSelect = { w -> Relationship.fromWire(w)?.let { relationship = it } },
                label = stringResource(R.string.links_field_relationship),
            )
            MbCheckbox(checked = receivesAttendance, onCheckedChange = { receivesAttendance = it }, label = stringResource(R.string.guardians_flag_attendance))
            MbCheckbox(checked = canSeeCharges, onCheckedChange = { canSeeCharges = it }, label = stringResource(R.string.guardians_flag_charges))
            MbCheckbox(checked = isPayer, onCheckedChange = { isPayer = it; if (it) canSeeCharges = true }, label = stringResource(R.string.guardians_flag_payer))
            payers?.let { PayerField(it, payer, state.fieldErrors["new_payer_id"]) { choice -> payer = choice } }
            MbTextArea(
                value = reason,
                onValueChange = { reason = it },
                label = stringResource(R.string.field_reason_required),
                required = true,
                error = state.fieldErrors["reason"],
            )
        }
    }
}

/** Effective-dated guardian link end sheet (002 T103; US4-1, 409 `last_guardian` confirmation). */
@Composable
fun EndLinkSheet(
    viewModel: LinkSheetsViewModel,
    studentId: String,
    link: GuardianLinkView,
    /** Every current guardian: who may pay next (FR-028). */
    all: List<GuardianLinkView>,
    onUpdated: (StudentDetail) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val space = LocalMbSpacing.current
    val state = viewModel.uiState
    val zone = LocalMbDateSettings.current.zoneId
    var endsOn by remember(link) { mutableStateOf(LocalDate.now(zone).toString()) }
    var reason by remember { mutableStateOf("") }
    var confirmLast by remember { mutableStateOf(false) }
    var payer by remember(link) { mutableStateOf(PayerChoice.Ask) }
    // The last guardian has nobody to hand it to: that question is asked instead.
    val others = all.filter { it.guardianId != link.guardianId }
    val payers = (payersAfter(link, all) ?: others.takeIf { state.needsPayer })?.takeIf { others.isNotEmpty() }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.links_end_title, link.displayName),
        modifier = modifier,
        footer = {
            MbSheetButtons(
                confirm = stringResource(R.string.links_end_confirm),
                onConfirm = {
                    scope.launch {
                        studentRequest {
                            viewModel.endLink(studentId, link.guardianId, endsOn, reason, confirmLast, if (payers == null) PayerChoice.Ask else payer)
                        }
                        viewModel.uiState.updatedStudent?.let(onUpdated)
                    }
                },
                onCancel = onDismiss,
                loading = state.busy,
                enabled = reason.trim().length >= 3 && (!state.needsLastGuardianConfirmation || confirmLast) && (payers == null || payer.said),
                danger = true,
            )
        },
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (state.errorMessage != null) MbBanner(kind = MbBannerKind.Error, text = state.errorMessage)
            MbDateField(
                value = endsOn,
                onValueChange = { endsOn = it },
                label = stringResource(R.string.links_field_ends_on),
                help = stringResource(R.string.links_ends_help),
                required = true,
            )
            payers?.let { PayerField(it, payer, state.fieldErrors["new_payer_id"]) { choice -> payer = choice } }
            MbTextArea(
                value = reason,
                onValueChange = { reason = it },
                label = stringResource(R.string.field_reason_required),
                required = true,
                error = state.fieldErrors["reason"],
            )
            if (state.needsLastGuardianConfirmation) {
                MbBanner(kind = MbBannerKind.Warning, text = stringResource(R.string.links_last_guardian_warning))
                MbCheckbox(
                    checked = confirmLast,
                    onCheckedChange = { confirmLast = it },
                    label = stringResource(R.string.links_last_guardian_confirm),
                )
            }
        }
    }
}

/** «من يدفع بعدها؟»: the guardians who stay, then nobody, as an explicit choice (FR-028). */
@Composable
private fun PayerField(others: List<GuardianLinkView>, choice: PayerChoice, error: String?, onChoice: (PayerChoice) -> Unit) {
    MbSelect(
        options = others.map { MbOption(it.guardianId, "${it.displayName} · ${stringResource(StudentLabels.relationship(it.relationship))}") } +
            MbOption(NOBODY, stringResource(R.string.links_payer_none)),
        selectedId = if (choice.nobody) NOBODY else choice.guardianId,
        onSelect = { onChoice(if (it == NOBODY) PayerChoice(nobody = true) else PayerChoice(it)) },
        label = stringResource(R.string.links_field_new_payer),
        error = error,
    )
    MbFieldMessage(stringResource(R.string.links_new_payer_help))
}

private const val NOBODY = "none"
