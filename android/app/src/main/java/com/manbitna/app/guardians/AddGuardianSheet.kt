package com.manbitna.app.guardians

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.Confirmations
import com.manbitna.api.students.GuardianAttach
import com.manbitna.api.students.GuardianCandidate
import com.manbitna.api.students.GuardianCreate
import com.manbitna.api.students.LinkSettings
import com.manbitna.api.students.Relationship
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentsApi
import com.manbitna.api.students.VerificationDocument
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/**
 * Add-guardian bottom sheet (002 T045; US1-2, FR-006): searches existing guardians and school
 * persons (`GET /guardian-candidates`) to reuse rather than duplicate, or creates a new guardian.
 */
@Composable
fun AddGuardianSheet(
    api: StudentsApi,
    membershipId: String,
    studentId: String,
    canEnterPhone: Boolean,
    onAdded: (StudentDetail) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var query by remember { mutableStateOf("") }
    var candidates by remember { mutableStateOf<List<GuardianCandidate>>(emptyList()) }
    var picked by remember { mutableStateOf<GuardianCandidate?>(null) }
    var nameAr by remember { mutableStateOf("") }
    var nameLatin by remember { mutableStateOf("") }
    var phone by remember { mutableStateOf("") }
    var relationship by remember { mutableStateOf(Relationship.Mother) }
    var receivesAttendance by remember { mutableStateOf(true) }
    var canSeeCharges by remember { mutableStateOf(false) }
    var isPayer by remember { mutableStateOf(false) }
    var document by remember { mutableStateOf<VerificationDocument?>(null) }
    var needsSharedPhone by remember { mutableStateOf(false) }
    var confirmSharedPhone by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var adding by remember { mutableStateOf(false) }

    LaunchedEffect(query) {
        candidates = emptyList()
        if (query.isNotBlank()) kotlinx.coroutines.delay(300)
        candidates = if (query.isBlank()) emptyList() else {
            when (val result = studentRequest { api.listGuardianCandidates(membershipId, query.trim()) }) {
                is ApiResult.Ok -> result.value
                is ApiResult.Err -> emptyList()
            }
        }
    }

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.guardians_add_title),
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (error != null) MbBanner(kind = MbBannerKind.Error, text = error!!)
            MbSearchField(
                query = query,
                onQueryChange = { query = it },
                label = stringResource(R.string.guardians_search_label),
                clearLabel = stringResource(R.string.action_close),
            )
            candidates.forEach { c ->
                MbListRow(
                    primary = c.displayName,
                    secondary = c.roles.joinToString(" · ").ifEmpty { null },
                    selected = picked?.personId == c.personId,
                    onClick = { picked = c },
                )
            }
            if (picked == null) {
                MbTextField(value = nameAr, onValueChange = { nameAr = it }, label = stringResource(R.string.field_name_ar))
                MbTextField(
                    value = nameLatin,
                    onValueChange = { nameLatin = it },
                    label = stringResource(R.string.field_name_latin),
                    kind = MbFieldKind.Ltr,
                )
                if (canEnterPhone) {
                    MbTextField(
                        value = phone,
                        onValueChange = { phone = it },
                        label = stringResource(R.string.guardians_field_phone),
                        kind = MbFieldKind.Ltr,
                    )
                }
            } else {
                MbBanner(kind = MbBannerKind.Info, text = picked!!.displayName)
            }

            MbSelect(
                options = Relationship.assignable.map { MbOption(it.wire, stringResource(StudentLabels.relationship(it))) },
                selectedId = relationship.wire,
                onSelect = { w -> Relationship.fromWire(w)?.let { relationship = it } },
                label = stringResource(R.string.guardians_field_relationship),
            )
            MbCheckbox(checked = receivesAttendance, onCheckedChange = { receivesAttendance = it }, label = stringResource(R.string.guardians_flag_attendance))
            MbCheckbox(checked = canSeeCharges, onCheckedChange = { canSeeCharges = it }, label = stringResource(R.string.guardians_flag_charges))
            MbCheckbox(checked = isPayer, onCheckedChange = { isPayer = it }, label = stringResource(R.string.guardians_flag_payer))
            MbSelect(
                options = listOf(MbOption("", stringResource(R.string.status_none))) +
                    VerificationDocument.entries.map { MbOption(it.wire, stringResource(StudentLabels.document(it))) },
                selectedId = document?.wire.orEmpty(),
                onSelect = { w -> document = VerificationDocument.fromWire(w.ifEmpty { null }) },
                label = stringResource(R.string.guardians_verify_document),
            )
            if (needsSharedPhone) {
                MbCheckbox(
                    checked = confirmSharedPhone,
                    onCheckedChange = { confirmSharedPhone = it },
                    label = stringResource(R.string.students_confirm_phone),
                )
            }

            MbButton(
                text = stringResource(R.string.guardians_add_submit),
                size = MbButtonSize.Wide,
                onClick = {
                    val chosen = picked
                    val link = LinkSettings(
                        relationship = relationship,
                        receivesAttendance = receivesAttendance,
                        canSeeCharges = canSeeCharges,
                        isPayer = isPayer,
                    )
                    val req = if (chosen?.guardianId != null) {
                        GuardianAttach(guardianId = chosen.guardianId, link = link, verificationDocument = document)
                    } else {
                        GuardianAttach(
                            newGuardian = GuardianCreate(
                                nameAr = if (chosen == null) nameAr.trim().ifEmpty { null } else null,
                                nameLatin = if (chosen == null) nameLatin.trim().ifEmpty { null } else null,
                                personId = chosen?.personId,
                                phone = if (canEnterPhone) phone.trim().ifEmpty { null } else null,
                            ),
                            link = link,
                            verificationDocument = document,
                            confirmations = if (confirmSharedPhone) Confirmations(sharedPhone = true) else null,
                        )
                    }
                    adding = true
                    scope.launch {
                        try {
                            when (val res = studentRequest { api.addStudentGuardian(membershipId, studentId, req) }) {
                                is ApiResult.Ok -> onAdded(res.value)
                                is ApiResult.Err -> {
                                    needsSharedPhone = res.problem.status == 409 && "shared_phone" in res.problem.needs
                                    error = res.problem.title
                                }
                            }
                        } finally {
                            adding = false
                        }
                    }
                },
                loading = adding,
            )
        }
    }
}
