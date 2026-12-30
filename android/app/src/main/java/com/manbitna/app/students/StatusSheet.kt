package com.manbitna.app.students

import com.manbitna.app.ui.components.MbSheetButtons
import com.manbitna.app.groups.GroupPick
import com.manbitna.app.groups.GroupField
import com.manbitna.app.api.SchedulingApi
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
import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.time.LocalDate
import kotlinx.coroutines.launch

/** Student lifecycle status sheet (002 T116; US5, FR-017, FR-018): activate, withdraw, graduate, re-enrol. */
@Composable
fun StatusSheet(
    viewModel: StatusSheetViewModel,
    groups: SchedulingApi,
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
    val approving = student.status == StudentStatus.Applicant && targetStatus == StudentStatus.Enrolled
    var group by remember(student.studentId, targetStatus) { mutableStateOf(GroupPick()) }
    val female = student.sex == Sex.Female
    val zone = LocalMbDateSettings.current.zoneId
    var effectiveOn by remember(student.studentId, targetStatus) { mutableStateOf(LocalDate.now(zone).toString()) }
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
        footer = {
            MbSheetButtons(
                confirm = stringResource(confirmRes),
                onConfirm = {
                    scope.launch {
                        studentRequest { viewModel.submit(student, targetStatus, effectiveOn, reason, group) }
                        viewModel.uiState.updatedStudent?.let(onUpdated)
                    }
                },
                onCancel = onDismiss,
                loading = state.busy,
                enabled = viewModel.reasonAccepted(student.status, targetStatus, reason),
                danger = targetStatus == StudentStatus.Withdrawn,
            )
        },
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            BasicText(text = stringResource(bodyRes), style = type.body.copy(color = colors.fg))
            if (state.errorMessage != null) MbBanner(kind = MbBannerKind.Error, text = state.errorMessage)
            MbDateField(
                value = effectiveOn,
                onValueChange = { effectiveOn = it },
                label = stringResource(R.string.status_field_effective_on),
                help = stringResource(R.string.status_effective_help),
                error = state.fieldErrors["effective_on"],
                required = true,
            )
            if (targetStatus == StudentStatus.Enrolled) GroupField(groups, group, { group = it }, state.fieldErrors)
            MbTextArea(
                value = reason,
                onValueChange = { reason = it },
                label = stringResource(if (approving) R.string.status_reason_optional else R.string.field_reason_required),
                error = state.fieldErrors["reason"],
                required = !approving,
            )
        }
    }
}
