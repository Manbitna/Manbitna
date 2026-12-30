package com.manbitna.app.guardians

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.GuardianDetail
import com.manbitna.api.students.VerificationDocument
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbSheetButtons
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.launch

/**
 * Desk verification sheet (002 T103; FR-008): records who, when and which document KIND was seen
 * (`id_card` or `family_booklet`). Never collects a document number. Stamping the phone number is
 * offered only when the caller holds `contact_visibility`.
 */
@Composable
fun VerifySheet(
    viewModel: NumberSheetViewModel,
    guardian: GuardianDetail,
    canVerifyNumber: Boolean,
    /** Opened from the list of unverified identities: the button also goes to the next one (FR-032). */
    next: Boolean = false,
    onUpdated: (GuardianDetail) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val state = viewModel.uiState
    val scope = rememberCoroutineScope()
    var document by remember { mutableStateOf(VerificationDocument.IdCard) }
    var verifyNumber by remember(canVerifyNumber) { mutableStateOf(canVerifyNumber) }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.guardians_section_verify),
        modifier = modifier,
        footer = {
            MbSheetButtons(
                confirm = stringResource(if (next) R.string.guardians_verify_next else R.string.guardians_verify_confirm),
                onConfirm = {
                    scope.launch {
                        studentRequest {
                            viewModel.submitDeskVerification(
                                guardianId = guardian.guardianId,
                                document = document,
                                verifyNumber = verifyNumber && canVerifyNumber,
                            )
                        }
                        if (viewModel.uiState.errorCode == null) viewModel.uiState.updatedGuardian?.let(onUpdated)
                    }
                },
                onCancel = onDismiss,
                loading = state.busy,
            )
        },
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (state.errorMessage != null) MbBanner(kind = MbBannerKind.Error, text = state.errorMessage)
            BasicText(text = stringResource(R.string.guardians_verify_covers), style = type.caption.copy(color = colors.fg2))
            BasicText(text = "• ${stringResource(R.string.guardians_verify_identity)}", style = type.body.copy(color = colors.fg))
            BasicText(text = "• ${stringResource(R.string.guardians_verify_link)}", style = type.body.copy(color = colors.fg))

            MbRadioGroup(
                options = VerificationDocument.entries.map { MbOption(it.wire, stringResource(StudentLabels.document(it))) },
                selectedId = document.wire,
                onSelect = { w -> VerificationDocument.fromWire(w)?.let { document = it } },
                legend = stringResource(R.string.guardians_verify_document),
            )
            if (canVerifyNumber) {
                MbCheckbox(
                    checked = verifyNumber,
                    onCheckedChange = { verifyNumber = it },
                    label = stringResource(R.string.guardians_verify_number),
                )
            }
        }
    }
}
