package com.manbitna.app.students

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
import com.manbitna.api.students.Sex
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentStatus
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.time.LocalDate
import kotlinx.coroutines.launch

/** Student lifecycle status sheet (002 T116; US5, FR-017, FR-018): activate, withdraw, graduate, re-enrol. */
@Composable
fun StatusSheet(
    viewModel: StatusSheetViewModel,
    student: StudentDetail,
    targetStatus: StudentStatus,
    onUpdated: (StudentDetail) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val state = viewModel.uiState
    val scope = rememberCoroutineScope()
    val female = student.sex == Sex.Female
    var effectiveOn by remember(student.studentId, targetStatus) { mutableStateOf(LocalDate.now().toString()) }
    var reason by remember(student.studentId, targetStatus) { mutableStateOf("") }

    val (titleRes, bodyRes, confirmRes) = when {
        student.status == StudentStatus.Applicant && targetStatus == StudentStatus.Enrolled -> Triple(
            if (female) R.string.status_activate_title_female else R.string.status_activate_title_male,
            if (female) R.string.status_activate_body_female else R.string.status_activate_body_male,
            R.string.status_activate_confirm,
        )
        student.status == StudentStatus.Applicant && targetStatus == StudentStatus.Withdrawn -> Triple(
            if (female) R.string.status_decline_title_female else R.string.status_decline_title_male,
            if (female) R.string.status_decline_body_female else R.string.status_decline_body_male,
            R.string.status_decline_confirm,
        )
        targetStatus == StudentStatus.Withdrawn -> Triple(
            if (female) R.string.status_withdraw_title_female else R.string.status_withdraw_title_male,
            if (female) R.string.status_withdraw_body_female else R.string.status_withdraw_body_male,
            R.string.status_withdraw_confirm,
        )
        targetStatus == StudentStatus.Graduated -> Triple(
            if (female) R.string.status_graduate_title_female else R.string.status_graduate_title_male,
            if (female) R.string.status_graduate_body_female else R.string.status_graduate_body_male,
            R.string.status_graduate_confirm,
        )
        else -> Triple(
            if (female) R.string.status_reenrol_title_female else R.string.status_reenrol_title_male,
            if (female) R.string.status_reenrol_body_female else R.string.status_reenrol_body_male,
            R.string.status_reenrol_confirm,
        )
    }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(titleRes, if (female) "female" else "male", student.displayName),
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            BasicText(text = stringResource(bodyRes), style = type.body.copy(color = colors.fg))
            if (state.errorMessage != null) MbBanner(kind = MbBannerKind.Error, text = state.errorMessage)
            MbTextField(
                value = effectiveOn,
                onValueChange = { effectiveOn = it },
                label = stringResource(R.string.status_field_effective_on),
                kind = MbFieldKind.Ltr,
                help = stringResource(R.string.status_effective_help),
                error = state.fieldErrors["effective_on"],
                required = true,
            )
            MbTextArea(
                value = reason,
                onValueChange = { reason = it },
                label = stringResource(R.string.field_reason_required),
                error = state.fieldErrors["reason"],
                required = true,
            )
            MbButton(
                text = stringResource(confirmRes),
                variant = if (targetStatus == StudentStatus.Withdrawn) MbButtonVariant.DangerFill else MbButtonVariant.Primary,
                size = MbButtonSize.Wide,
                loading = state.busy,
                enabled = reason.trim().length >= 3,
                onClick = {
                    scope.launch {
                        studentRequest { viewModel.submit(student.studentId, targetStatus, effectiveOn, reason) }
                        viewModel.uiState.updatedStudent?.let(onUpdated)
                    }
                },
            )
        }
    }
}
