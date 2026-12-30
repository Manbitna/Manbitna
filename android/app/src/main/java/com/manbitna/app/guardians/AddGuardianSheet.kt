package com.manbitna.app.guardians

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.Confirmations
import com.manbitna.api.students.ConflictMatch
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
import com.manbitna.app.students.GuardianDraft
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSheetButtons
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.revealOnError
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** The fields of the sheet from top to bottom. */
private val FIELDS = listOf("name_ar", "name_latin", "phone", "relationship", "verification")

/** What the add-guardian sheet holds: one person, new or already of the school (002 FR-006, FR-025). */
class AddGuardianState(private val api: StudentsApi, private val membershipId: String, private val studentId: String, private val canEnterPhone: Boolean) {
    var draft by mutableStateOf(GuardianDraft())
        private set
    var confirmSharedPhone by mutableStateOf(false)
    var problem by mutableStateOf<ApiProblem?>(null)
        private set
    var busy by mutableStateOf(false)
        private set
    /** Counts the refusals, so that the same field is shown again. */
    var attempt by mutableIntStateOf(0)
        private set
    var added by mutableStateOf<StudentDetail?>(null)
        private set

    val errors: Map<String, String> get() = problem?.errors.orEmpty().mapKeys { it.key.removePrefix("guardians.0.") }
    val needsSharedPhone: Boolean get() = problem?.let { it.status == 409 && "shared_phone" in it.needs } == true
    val firstError: String? get() = FIELDS.firstOrNull { it in errors }

    /** Any change withdraws the last answer: it was about what was typed before. */
    fun edit(change: (GuardianDraft) -> GuardianDraft) {
        val next = change(draft)
        draft = if (next.isPayer && !draft.isPayer) next.copy(canSeeCharges = true) else next
        problem = null
        confirmSharedPhone = false
    }

    fun pick(c: GuardianCandidate) = edit {
        it.copy(
            existingGuardianId = c.guardianId, existingPersonId = c.personId.takeIf { c.guardianId == null }, existingLabel = c.displayName,
            nameAr = "", nameLatin = "", phone = "",
        )
    }

    /** «هي نفس الشخص»: that guardian is linked, and what was typed about a new person goes. */
    fun link(match: ConflictMatch) {
        val g = match.guardian ?: return
        edit { it.copy(existingGuardianId = g.guardianId, existingPersonId = null, existingLabel = g.displayName, nameAr = "", nameLatin = "", phone = "") }
        submit()
    }

    /** What was sent when no answer came back: the school may have it already. */
    private var lost: GuardianDraft? = null

    /** A second press while the first is on its way does nothing. */
    @Synchronized
    fun submit() {
        if (added != null) return
        busy = true
        val confirmations = Confirmations(sharedPhone = true).takeIf { confirmSharedPhone }
        problem = null
        lost?.let { alreadyThere(it) }?.let {
            added = it
            busy = false
            return
        }
        val d = draft
        val request = GuardianAttach(
            guardianId = d.existingGuardianId,
            newGuardian = if (d.existingGuardianId != null) null else GuardianCreate(
                nameAr = d.nameAr.trim().ifEmpty { null },
                nameLatin = d.nameLatin.trim().ifEmpty { null },
                personId = d.existingPersonId,
                phone = if (canEnterPhone) d.phone.trim().ifEmpty { null } else null,
            ),
            link = LinkSettings(
                relationship = d.relationship, receivesAttendance = d.receivesAttendance,
                canSeeCharges = d.canSeeCharges, isPayer = d.isPayer,
            ),
            verificationDocument = d.verificationDocument,
            confirmations = confirmations,
        )
        when (val r = api.addStudentGuardian(membershipId, studentId, request)) {
            is ApiResult.Ok -> added = r.value
            is ApiResult.Err -> { problem = r.problem; attempt++; lost = d.takeIf { r.problem.status == 0 } }
        }
        busy = false
    }

    /** The pupil's page when the parent of an unanswered request is on it: sending again would create a second one. */
    private fun alreadyThere(sent: GuardianDraft): StudentDetail? = (api.getStudent(membershipId, studentId) as? ApiResult.Ok)?.value?.takeIf { s ->
        s.guardians.any { g ->
            g.guardianId == sent.existingGuardianId || g.personId == sent.existingPersonId ||
                (sent.existingLabel == null && g.nameAr.orEmpty() == sent.nameAr.trim() && g.nameLatin.orEmpty() == sent.nameLatin.trim())
        }
    }
}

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
    val state = remember(api, studentId) { AddGuardianState(api, membershipId, studentId, canEnterPhone) }
    var query by remember { mutableStateOf("") }
    var candidates by remember { mutableStateOf<List<GuardianCandidate>>(emptyList()) }
    val draft = state.draft
    // The search field and the typed name look for the same thing: is this person already here? (FR-025)
    val asked = query.ifBlank { draft.nameAr }
    LaunchedEffect(asked) {
        if (asked.trim().length < 2) {
            candidates = emptyList()
            return@LaunchedEffect
        }
        kotlinx.coroutines.delay(300)
        candidates = (studentRequest { api.listGuardianCandidates(membershipId, asked.trim()) } as? ApiResult.Ok)?.value.orEmpty()
    }
    LaunchedEffect(state.added) { state.added?.let(onAdded) }
    val send: (() -> Unit) -> Unit = { request -> scope.launch { studentRequest(request) } }

    @Composable
    fun Modifier.at(key: String): Modifier = revealOnError(state.firstError == key, state.attempt)

    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.guardians_add_title),
        modifier = modifier,
        footer = {
            Column(verticalArrangement = Arrangement.spacedBy(space.s3)) {
                state.problem?.takeIf { !state.needsSharedPhone }?.let { p ->
                    val hidden = state.errors.filterKeys { it !in FIELDS }.values
                    MbBanner(kind = MbBannerKind.Error, text = (listOf(p.title) + hidden).distinct().joinToString(" "))
                }
                MbSheetButtons(
                    confirm = stringResource(R.string.guardians_add_submit),
                    onConfirm = { send(state::submit) },
                    onCancel = onDismiss,
                    loading = state.busy,
                )
            }
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbSearchField(
                query = query,
                onQueryChange = { query = it },
                label = stringResource(R.string.guardians_search_label),
                clearLabel = stringResource(R.string.action_close),
            )
            if (draft.existingLabel == null) {
                if (query.isNotBlank()) candidates.forEach { c -> CandidateRow(c) { state.pick(c); query = "" } }
                MbTextField(
                    value = draft.nameAr, onValueChange = { v -> state.edit { it.copy(nameAr = v) } }, label = stringResource(R.string.field_name_ar),
                    error = state.errors["name_ar"], modifier = Modifier.at("name_ar"),
                )
                if (query.isBlank()) candidates.forEach { c -> CandidateRow(c) { state.pick(c) } }
                MbTextField(
                    value = draft.nameLatin,
                    onValueChange = { v -> state.edit { it.copy(nameLatin = v) } },
                    label = stringResource(R.string.field_name_latin),
                    kind = MbFieldKind.Ltr,
                    error = state.errors["name_latin"], modifier = Modifier.at("name_latin"),
                )
                if (canEnterPhone) {
                    MbTextField(
                        value = draft.phone,
                        onValueChange = { v -> state.edit { it.copy(phone = v) } },
                        label = stringResource(R.string.guardians_field_phone),
                        kind = MbFieldKind.Ltr,
                        error = state.errors["phone"], modifier = Modifier.at("phone"),
                    )
                }
            } else {
                MbBanner(
                    kind = MbBannerKind.Info,
                    text = stringResource(if (draft.existingGuardianId != null) R.string.guardians_existing_note else R.string.guardians_person_note, draft.existingLabel),
                )
            }
            if (state.needsSharedPhone) {
                MbBanner(kind = MbBannerKind.Warning, text = state.problem?.title.orEmpty(), modifier = Modifier.revealOnError(true, state.attempt))
                state.problem?.matches.orEmpty().filter { it.guardian != null }.forEach { m ->
                    GuardianMatchRow(m, draft.relationship, state.busy) { send { state.link(m) } }
                }
                MbCheckbox(
                    checked = state.confirmSharedPhone,
                    onCheckedChange = { state.confirmSharedPhone = it },
                    label = stringResource(R.string.students_confirm_phone),
                )
            }

            MbSelect(
                options = Relationship.assignable.map { MbOption(it.wire, stringResource(StudentLabels.relationship(it))) },
                selectedId = draft.relationship?.wire,
                onSelect = { w -> state.edit { it.copy(relationship = Relationship.fromWire(w)) } },
                label = stringResource(R.string.guardians_field_relationship),
                error = state.errors["relationship"], modifier = Modifier.at("relationship"),
            )
            MbCheckbox(checked = draft.receivesAttendance, onCheckedChange = { v -> state.edit { it.copy(receivesAttendance = v) } }, label = stringResource(R.string.guardians_flag_attendance))
            MbCheckbox(checked = draft.canSeeCharges, onCheckedChange = { v -> state.edit { it.copy(canSeeCharges = v) } }, label = stringResource(R.string.guardians_flag_charges))
            MbCheckbox(checked = draft.isPayer, onCheckedChange = { v -> state.edit { it.copy(isPayer = v) } }, label = stringResource(R.string.guardians_flag_payer))
            MbSelect(
                options = listOf(MbOption("", stringResource(R.string.status_none))) +
                    VerificationDocument.entries.map { MbOption(it.wire, stringResource(StudentLabels.document(it))) },
                selectedId = draft.verificationDocument?.wire.orEmpty(),
                onSelect = { w -> state.edit { it.copy(verificationDocument = VerificationDocument.fromWire(w.ifEmpty { null })) } },
                label = stringResource(R.string.guardians_verify_document),
                error = state.errors["verification"], modifier = Modifier.at("verification"),
            )
        }
    }
}
