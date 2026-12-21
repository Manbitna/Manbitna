package com.manbitna.app.students

import com.manbitna.app.ui.components.MbProfilePhotoPicker
import com.manbitna.app.ui.components.ProfilePhotoDraft
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ContactLanguage
import com.manbitna.api.students.Relationship
import com.manbitna.api.students.Sex
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.VerificationDocument
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSwitch
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/**
 * Student enrolment screen (002 T045; US1, FR-001..FR-008):
 * search before add, student details, adult learner toggle, 1..3 guardian sections (existing or new),
 * link flags, optional desk verification (document kind only, never number), and 409 conflict confirmation.
 */
@Composable
fun EnrolStudentScreen(
    viewModel: EnrolStudentViewModel,
    onEnrolled: (StudentDetail) -> Unit,
    onOpenExistingStudent: (String) -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val photo = androidx.compose.runtime.remember { ProfilePhotoDraft() }
    val state = viewModel.uiState
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()

    LaunchedEffect(state.created) {
        state.created?.takeIf { it.invitationStatus == null }?.let(onEnrolled)
    }

    LaunchedEffect(state.searchQuery) {
        val query = state.searchQuery
        if (query.isNotBlank()) kotlinx.coroutines.delay(300)
        studentRequest { viewModel.search(query) }
    }

    LaunchedEffect(state.nameAr) {
        val query = state.nameAr
        if (query.isNotBlank()) kotlinx.coroutines.delay(300)
        studentRequest { viewModel.searchName(query) }
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.students_new_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )

        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s4),
        ) {
            state.created?.takeIf { it.invitationStatus != null }?.let { record ->
                val message = when (record.invitationStatus) {
                    "submitted" -> R.string.students_invite_submitted
                    "held" -> R.string.students_invite_held
                    "replayed" -> R.string.students_invite_replayed
                    else -> R.string.students_invite_unconfirmed
                }
                MbBanner(kind = MbBannerKind.Info, text = stringResource(message))
                MbButton(text = stringResource(R.string.action_continue), onClick = { onEnrolled(record) })
                return@Column
            }
            if (state.errorBanner != null) {
                MbBanner(kind = MbBannerKind.Error, text = state.errorBanner)
            }

            // 2. Student details
            MbSectionHeader(text = stringResource(R.string.students_section_student))
            MbProfilePhotoPicker(photo)
            MbTextField(
                value = state.nameAr,
                onValueChange = { viewModel.updateStudent(nameAr = it) },
                label = stringResource(R.string.field_name_ar),
                error = state.fieldErrors["name_ar"],
            )
            state.nameMatches.forEach { student ->
                MbListRow(
                    primary = student.displayName,
                    secondary = "\u2066${student.schoolNumber}\u2069",
                    onClick = { onOpenExistingStudent(student.studentId) },
                )
            }
            MbTextField(
                value = state.nameLatin,
                onValueChange = { viewModel.updateStudent(nameLatin = it) },
                label = stringResource(R.string.field_name_latin),
                kind = MbFieldKind.Ltr,
                error = state.fieldErrors["name_latin"],
            )
            MbRadioGroup(
                options = Sex.entries.map { MbOption(it.wire, stringResource(StudentLabels.sex(it))) },
                selectedId = state.sex.wire,
                onSelect = { wire -> Sex.fromWire(wire)?.let { viewModel.updateStudent(sex = it) } },
                legend = stringResource(R.string.students_field_sex),
            )
            MbTextField(
                value = state.dateOfBirth,
                onValueChange = { viewModel.updateStudent(dateOfBirth = it) },
                label = stringResource(R.string.students_field_dob),
                kind = MbFieldKind.Ltr,
                help = stringResource(R.string.students_validation_dob),
                error = state.fieldErrors["date_of_birth"],
                required = true,
            )
            MbTextField(
                value = state.schoolNumber,
                onValueChange = { viewModel.updateStudent(schoolNumber = it) },
                label = stringResource(R.string.students_field_school_number),
                kind = MbFieldKind.Ltr,
                help = stringResource(R.string.students_school_number_help),
                error = state.fieldErrors["school_number"],
            )
            MbSwitch(
                checked = state.adultLearner,
                onCheckedChange = { viewModel.updateStudent(adultLearner = it) },
                label = stringResource(R.string.students_field_adult),
            )
            MbRadioGroup(
                options = listOf(StudentStatus.Enrolled, StudentStatus.Applicant).map {
                    MbOption(it.wire, stringResource(StudentLabels.status(it, state.sex)))
                },
                selectedId = state.status.wire,
                onSelect = { wire -> StudentStatus.fromWire(wire)?.let { viewModel.updateStudent(status = it) } },
                legend = stringResource(R.string.students_field_status),
            )

            // 3. Guardian sections
            MbSectionHeader(text = stringResource(R.string.students_section_guardians))
            // 1. Search before adding (US5-3, FR-018)
            MbSectionHeader(text = stringResource(R.string.students_search_people))
            MbSearchField(
                query = state.searchQuery,
                onQueryChange = viewModel::setSearchQuery,
                label = stringResource(R.string.students_search_label),
                clearLabel = stringResource(R.string.action_close),
            )
            state.searchStudents.forEach { s ->
                MbListRow(
                    primary = s.displayName,
                    secondary = "\u2066${s.schoolNumber}\u2069",
                    onClick = { onOpenExistingStudent(s.studentId) },
                )
            }
            state.searchCandidates.forEach { c ->
                MbListRow(
                    primary = c.displayName,
                    secondary = stringResource(R.string.guardians_use_for_student),
                    onClick = { viewModel.linkCandidate(c) },
                )
            }

            state.guardians.forEachIndexed { idx, g ->
                GuardianDraftSection(
                    index = idx,
                    draft = g,
                    canEnterPhone = state.canEnterPhone,
                    canInvite = viewModel.canInvite,
                    fieldErrors = state.fieldErrors,
                    onChange = { transform -> viewModel.updateGuardian(idx, transform) },
                )
            }
            if (state.guardians.size < 3) {
                MbButton(
                    text = stringResource(R.string.guardians_add_action),
                    variant = MbButtonVariant.Secondary,
                    onClick = viewModel::addGuardianSlot,
                )
            }

            // 4. 409 Advisory confirmation section
            val conflict = state.pendingConflict
            if (conflict != null) {
                MbBanner(kind = MbBannerKind.Warning, text = stringResource(R.string.students_conflict_hint))
                if ("distinct_from" in conflict.needs) {
                    conflict.matches.mapNotNull { it.student }.forEach { m ->
                        MbListRow(primary = m.displayName, secondary = "\u2066${m.schoolNumber}\u2069")
                    }
                    MbCheckbox(
                        checked = state.confirmDistinct,
                        onCheckedChange = { viewModel.setConflictConfirmations(distinct = it) },
                        label = stringResource(R.string.students_confirm_distinct),
                    )
                }
                if ("shared_phone" in conflict.needs) {
                    conflict.matches.mapNotNull { it.guardian }.forEach { m ->
                        MbListRow(primary = m.displayName)
                    }
                    MbCheckbox(
                        checked = state.confirmSharedPhone,
                        onCheckedChange = { viewModel.setConflictConfirmations(sharedPhone = it) },
                        label = stringResource(R.string.students_confirm_phone),
                    )
                }
            }

            if (state.created == null) MbButton(
                text = stringResource(R.string.students_submit_enrol),
                size = MbButtonSize.Wide,
                loading = state.submitting,
                enabled = !photo.loading,
                onClick = { scope.launch { studentRequest { viewModel.submit(photo.jpeg) } } },
            )
        }
    }
}

@Composable
private fun GuardianDraftSection(
    index: Int,
    draft: GuardianDraft,
    canEnterPhone: Boolean,
    canInvite: Boolean,
    fieldErrors: Map<String, String>,
    onChange: ((GuardianDraft) -> GuardianDraft) -> Unit,
) {
    val space = LocalMbSpacing.current
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        MbSectionHeader(text = stringResource(R.string.guardians_section_n, (index + 1).toString()))
        if (draft.existingLabel != null) {
            MbBanner(
                kind = MbBannerKind.Info,
                text = stringResource(
                    if (draft.existingGuardianId != null) R.string.guardians_existing_note else R.string.guardians_person_note,
                    draft.existingLabel,
                ),
            )
        } else {
            MbTextField(
                value = draft.nameAr,
                onValueChange = { v -> onChange { it.copy(nameAr = v) } },
                label = stringResource(R.string.field_name_ar),
                error = fieldErrors["guardians.$index.name_ar"],
            )
            MbTextField(
                value = draft.nameLatin,
                onValueChange = { v -> onChange { it.copy(nameLatin = v) } },
                label = stringResource(R.string.field_name_latin),
                kind = MbFieldKind.Ltr,
            )
            if (canEnterPhone) {
                MbTextField(
                    value = draft.phone,
                    onValueChange = { v -> onChange { it.copy(phone = v) } },
                    label = stringResource(R.string.guardians_field_phone),
                    kind = MbFieldKind.Ltr,
                    help = stringResource(R.string.guardians_phone_help),
                    error = fieldErrors["guardians.$index.phone"],
                )
            }
            MbTextField(
                value = draft.email,
                onValueChange = { v -> onChange { it.copy(email = v) } },
                label = stringResource(R.string.guardians_field_email),
                kind = MbFieldKind.Ltr,
                error = fieldErrors["guardians.$index.email"],
            )
            if (canInvite && draft.email.isNotBlank()) {
                MbCheckbox(
                    checked = draft.sendInvitation,
                    onCheckedChange = { value -> onChange { it.copy(sendInvitation = value) } },
                    label = stringResource(R.string.creation_invite_guardian),
                )
            }
            MbSelect(
                options = ContactLanguage.entries.map { MbOption(it.wire, stringResource(StudentLabels.language(it))) },
                selectedId = draft.language.wire,
                onSelect = { wire -> ContactLanguage.fromWire(wire)?.let { l -> onChange { it.copy(language = l) } } },
                label = stringResource(R.string.guardians_field_language),
            )
        }

        MbSelect(
            options = Relationship.assignable.map { MbOption(it.wire, stringResource(StudentLabels.relationship(it))) },
            selectedId = draft.relationship.wire,
            onSelect = { wire -> Relationship.fromWire(wire)?.let { r -> onChange { it.copy(relationship = r) } } },
            label = stringResource(R.string.guardians_field_relationship),
            error = fieldErrors["guardians.$index.relationship"],
        )
        MbCheckbox(
            checked = draft.receivesAttendance,
            onCheckedChange = { v -> onChange { it.copy(receivesAttendance = v) } },
            label = stringResource(R.string.guardians_flag_attendance),
        )
        MbCheckbox(
            checked = draft.canSeeCharges,
            onCheckedChange = { v -> onChange { it.copy(canSeeCharges = v) } },
            label = stringResource(R.string.guardians_flag_charges),
        )
        MbCheckbox(
            checked = draft.isPayer,
            onCheckedChange = { v -> onChange { it.copy(isPayer = v) } },
            label = stringResource(R.string.guardians_flag_payer),
        )
        MbSelect(
            options = listOf(MbOption("", stringResource(R.string.status_none))) +
                VerificationDocument.entries.map { MbOption(it.wire, stringResource(StudentLabels.document(it))) },
            selectedId = draft.verificationDocument?.wire.orEmpty(),
            onSelect = { wire -> onChange { it.copy(verificationDocument = VerificationDocument.fromWire(wire.ifEmpty { null })) } },
            label = stringResource(R.string.guardians_verify_document),
        )
    }
}
