package com.manbitna.app.students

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
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch
import java.time.LocalDate

/** Effective-dated guardian link change sheet (002 T103; FR-007, US4-2). */
@Composable
fun ChangeLinkSheet(
    viewModel: LinkSheetsViewModel,
    studentId: String,
    link: GuardianLinkView,
    onUpdated: (StudentDetail) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val space = LocalMbSpacing.current
    val state = viewModel.uiState
    var effectiveOn by remember(link) { mutableStateOf(LocalDate.now().toString()) }
    var relationship by remember(link) { mutableStateOf(link.relationship) }
    var receivesAttendance by remember(link) { mutableStateOf(link.flags?.receivesAttendance ?: true) }
    var canSeeCharges by remember(link) { mutableStateOf(link.flags?.canSeeCharges ?: false) }
    var isPayer by remember(link) { mutableStateOf(link.flags?.isPayer ?: false) }
    var reason by remember { mutableStateOf("") }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.links_change_title, link.displayName),
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (state.errorMessage != null) MbBanner(kind = MbBannerKind.Error, text = state.errorMessage)
            MbTextField(
                value = effectiveOn,
                onValueChange = { effectiveOn = it },
                label = stringResource(R.string.links_field_effective_on),
                kind = MbFieldKind.Ltr,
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
            MbCheckbox(checked = isPayer, onCheckedChange = { isPayer = it }, label = stringResource(R.string.guardians_flag_payer))
            MbTextArea(
                value = reason,
                onValueChange = { reason = it },
                label = stringResource(R.string.field_reason_required),
                required = true,
                error = state.fieldErrors["reason"],
            )
            MbButton(
                text = stringResource(R.string.links_change_confirm),
                size = MbButtonSize.Wide,
                loading = state.busy,
                enabled = reason.trim().length >= 3,
                onClick = {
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
                            )
                        }
                        viewModel.uiState.updatedStudent?.let(onUpdated)
                    }
                },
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
    onUpdated: (StudentDetail) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val space = LocalMbSpacing.current
    val state = viewModel.uiState
    var endsOn by remember(link) { mutableStateOf(LocalDate.now().toString()) }
    var reason by remember { mutableStateOf("") }
    var confirmLast by remember { mutableStateOf(false) }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.links_end_title, link.displayName),
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (state.errorMessage != null) MbBanner(kind = MbBannerKind.Error, text = state.errorMessage)
            MbTextField(
                value = endsOn,
                onValueChange = { endsOn = it },
                label = stringResource(R.string.links_field_ends_on),
                kind = MbFieldKind.Ltr,
                help = stringResource(R.string.links_ends_help),
                required = true,
            )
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
            MbButton(
                text = stringResource(R.string.links_end_confirm),
                variant = MbButtonVariant.DangerFill,
                size = MbButtonSize.Wide,
                loading = state.busy,
                enabled = reason.trim().length >= 3 && (!state.needsLastGuardianConfirmation || confirmLast),
                onClick = {
                    scope.launch {
                        studentRequest { viewModel.endLink(studentId, link.guardianId, endsOn, reason, confirmLast) }
                        viewModel.uiState.updatedStudent?.let(onUpdated)
                    }
                },
            )
        }
    }
}
