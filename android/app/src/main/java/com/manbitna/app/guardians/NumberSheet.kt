package com.manbitna.app.guardians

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
import com.manbitna.api.students.GuardianDetail
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** Guardian registered phone change sheet (002 T103; US4-3, FR-007, FR-008). */
@Composable
fun NumberSheet(
    viewModel: NumberSheetViewModel,
    guardianId: String,
    onUpdated: (GuardianDetail) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val state = viewModel.uiState
    var confirmShared by remember { mutableStateOf(false) }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.guardians_number_change),
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (state.errorMessage != null) MbBanner(kind = MbBannerKind.Error, text = state.errorMessage)
            MbTextField(
                value = state.phone,
                onValueChange = { viewModel.update(phone = it) },
                label = stringResource(R.string.guardians_field_phone),
                kind = MbFieldKind.Ltr,
                help = stringResource(R.string.guardians_number_unverified_help),
                error = state.fieldErrors["phone"],
                required = true,
            )
            MbTextArea(
                value = state.reason,
                onValueChange = { viewModel.update(reason = it) },
                label = stringResource(R.string.field_reason_required),
                error = state.fieldErrors["reason"],
                required = true,
            )
            if (state.needsSharedPhoneConfirmation) {
                MbBanner(kind = MbBannerKind.Warning, text = stringResource(R.string.guardians_number_conflict))
                state.sharedMatches.mapNotNull { it.guardian }.forEach { m ->
                    MbListRow(primary = m.displayName)
                }
                MbCheckbox(
                    checked = confirmShared,
                    onCheckedChange = { confirmShared = it },
                    label = stringResource(R.string.guardians_number_confirm_shared),
                )
            }
            MbButton(
                text = stringResource(R.string.guardians_number_change_confirm),
                size = MbButtonSize.Wide,
                loading = state.busy,
                enabled = state.phone.isNotBlank() && state.reason.trim().length >= 3 &&
                    (!state.needsSharedPhoneConfirmation || confirmShared),
                onClick = {
                    scope.launch {
                        studentRequest { viewModel.submitNumberChange(guardianId, confirmSharedPhone = confirmShared) }
                        viewModel.uiState.updatedGuardian?.let(onUpdated)
                    }
                },
            )
        }
    }
}
