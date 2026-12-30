package com.manbitna.app.students

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.Sex
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentUpdate
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSwitch
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** Student identity correction screen (002 T046; FR-001, FR-003; audited). */
@Composable
fun EditStudentScreen(
    api: StudentsApi,
    membershipId: String,
    initial: StudentDetail,
    onSaved: (StudentDetail) -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var nameAr by rememberScreenDraft("edit-name-ar") { mutableStateOf(initial.nameAr.orEmpty()) }
    var nameLatin by rememberScreenDraft("edit-name-latin") { mutableStateOf(initial.nameLatin.orEmpty()) }
    var sex by rememberScreenDraft("edit-sex") { mutableStateOf(initial.sex ?: Sex.Male) }
    var dob by rememberScreenDraft("edit-dob") { mutableStateOf(initial.dateOfBirth.orEmpty()) }
    var schoolNumber by rememberScreenDraft("edit-school-number") { mutableStateOf(initial.schoolNumber) }
    var adultLearner by rememberScreenDraft("edit-adult") { mutableStateOf(initial.adultLearner) }
    var reason by rememberScreenDraft("edit-reason") { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    var fieldErrors by remember { mutableStateOf<Map<String, String>>(emptyMap()) }
    var errorBanner by remember { mutableStateOf<String?>(null) }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.students_edit_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (errorBanner != null) MbBanner(kind = MbBannerKind.Error, text = errorBanner!!)
            MbTextField(
                value = nameAr,
                onValueChange = { nameAr = it },
                label = stringResource(R.string.field_name_ar),
                error = fieldErrors["name_ar"],
            )
            MbTextField(
                value = nameLatin,
                onValueChange = { nameLatin = it },
                label = stringResource(R.string.field_name_latin),
                kind = MbFieldKind.Ltr,
                error = fieldErrors["name_latin"],
            )
            MbRadioGroup(
                options = Sex.entries.map { MbOption(it.wire, stringResource(StudentLabels.sex(it))) },
                selectedId = sex.wire,
                onSelect = { w -> Sex.fromWire(w)?.let { sex = it } },
                legend = stringResource(R.string.students_field_sex),
            )
            MbDateField(
                value = dob,
                onValueChange = { dob = it },
                label = stringResource(R.string.students_field_dob),
                error = fieldErrors["date_of_birth"],
                optional = true,
            )
            MbTextField(
                value = schoolNumber,
                onValueChange = { schoolNumber = it },
                label = stringResource(R.string.students_field_school_number),
                kind = MbFieldKind.Ltr,
                error = fieldErrors["school_number"],
            )
            MbSwitch(
                checked = adultLearner,
                onCheckedChange = { adultLearner = it },
                label = stringResource(R.string.students_field_adult),
            )
            MbTextArea(
                value = reason,
                onValueChange = { reason = it },
                label = stringResource(R.string.field_reason),
                help = stringResource(R.string.students_reason_help),
                error = fieldErrors["reason"],
            )
            MbButton(
                text = stringResource(R.string.students_submit_save),
                size = MbButtonSize.Wide,
                loading = saving,
                onClick = {
                    val req = StudentUpdate(
                        nameAr = nameAr.trim(),
                        nameLatin = nameLatin.trim().ifEmpty { null },
                        clearNameLatin = nameLatin.trim().isEmpty() && !initial.nameLatin.isNullOrEmpty(),
                        sex = sex,
                        dateOfBirth = dob.trim().ifEmpty { null },
                        schoolNumber = schoolNumber.trim().ifEmpty { null },
                        adultLearner = adultLearner,
                        reason = reason.trim().ifEmpty { null },
                    )
                    saving = true
                    scope.launch {
                        try {
                            when (val r = studentRequest { api.updateStudent(membershipId, initial.studentId, req) }) {
                                is ApiResult.Ok -> onSaved(r.value)
                                is ApiResult.Err -> {
                                    fieldErrors = r.problem.errors
                                    errorBanner = r.problem.title
                                }
                            }
                        } finally {
                            saving = false
                        }
                    }
                },
            )
        }
    }
}
