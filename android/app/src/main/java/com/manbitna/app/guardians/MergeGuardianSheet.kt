package com.manbitna.app.guardians

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.GuardianCandidate
import com.manbitna.api.students.GuardianDetail
import com.manbitna.api.students.GuardianMerge
import com.manbitna.api.students.GuardianMergeReview
import com.manbitna.api.students.MergeChild
import com.manbitna.api.students.StudentsApi
import com.manbitna.api.students.VerificationDocument
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSearchField
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSheetButtons
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.moneyText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.launch

/** Merging a duplicate guardian into the record the office keeps (002 FR-026). It cannot be undone from the app. */
class MergeGuardianState(private val api: StudentsApi, private val membershipId: String, private val duplicateId: String) {
    var candidates by mutableStateOf<List<GuardianCandidate>>(emptyList())
        private set
    var searched by mutableStateOf("")
        private set
    var keep by mutableStateOf<GuardianCandidate?>(null)
        private set
    var review by mutableStateOf<GuardianMergeReview?>(null)
        private set
    var uniteFlags by mutableStateOf<Boolean?>(null)
    var verified by mutableStateOf(false)
    var document by mutableStateOf<VerificationDocument?>(null)
    var reason by mutableStateOf("")
    var busy by mutableStateOf(false)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set
    /** The kept record, once the merge is done. */
    var merged by mutableStateOf<String?>(null)
        private set

    /** The server asks what happens to the flags of a child both are linked to. */
    val asksFlags: Boolean get() = review?.children.orEmpty().any { it.flagsDiffer } || problem?.code == "merge_flags_differ"
    val ready: Boolean get() = review != null && reason.trim().length >= 3 && (!asksFlags || uniteFlags != null) && (!verified || document != null)

    fun search(query: String) {
        candidates = if (query.trim().length < 2) emptyList() else {
            (api.listGuardianCandidates(membershipId, query.trim()) as? ApiResult.Ok)?.value.orEmpty()
                .filter { it.guardianId != null && it.guardianId != duplicateId }
        }
        searched = query.trim()
    }

    fun choose(candidate: GuardianCandidate) {
        val id = candidate.guardianId ?: return
        busy = true
        problem = null
        when (val r = api.reviewGuardianMerge(membershipId, duplicateId, id)) {
            is ApiResult.Ok -> { keep = candidate; review = r.value }
            is ApiResult.Err -> problem = r.problem
        }
        busy = false
    }

    fun chooseAnother() {
        keep = null
        review = null
        uniteFlags = null
        problem = null
    }

    /**
     * Merges once. When no answer came back, or the school says it is merged already, the duplicate's own record says into
     * whom: the same person means this merge is done.
     */
    @Synchronized
    fun merge() {
        val into = keep?.guardianId ?: return
        if (merged != null || !ready) return
        busy = true
        problem = null
        val request = GuardianMerge(
            into, reason.trim(), uniteFlags.takeIf { asksFlags }, document.takeIf { verified },
        )
        when (val r = api.mergeGuardian(membershipId, duplicateId, request)) {
            is ApiResult.Ok -> merged = into
            is ApiResult.Err -> {
                val done = (r.problem.status == 0 || r.problem.code == "guardian_merged") &&
                    (api.getGuardian(membershipId, duplicateId) as? ApiResult.Ok)?.value?.mergedInto?.guardianId == into
                if (done) merged = into else problem = r.problem
            }
        }
        busy = false
    }
}

@Composable
fun MergeGuardianSheet(
    api: StudentsApi,
    membershipId: String,
    duplicate: GuardianDetail,
    currency: String,
    onMerged: (keptId: String) -> Unit,
    onDismiss: () -> Unit,
) {
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val colors = LocalMbColors.current
    val scope = rememberCoroutineScope()
    val state = remember(api, duplicate.guardianId) { MergeGuardianState(api, membershipId, duplicate.guardianId) }
    var query by remember { mutableStateOf("") }
    var asking by remember { mutableStateOf(false) }
    val send: (() -> Unit) -> Unit = { request -> scope.launch { studentRequest(request) } }
    LaunchedEffect(query) {
        if (query.isNotBlank()) kotlinx.coroutines.delay(300)
        studentRequest { state.search(query) }
    }
    LaunchedEffect(state.merged) { state.merged?.let(onMerged) }

    val review = state.review
    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.guardians_merge_title, duplicate.displayName),
        footer = if (review == null) null else ({
            Column(verticalArrangement = Arrangement.spacedBy(space.s3)) {
                state.problem?.let { MbBanner(MbBannerKind.Error, (listOf(it.title) + it.errors.values).distinct().joinToString(" ")) }
                MbSheetButtons(
                    confirm = stringResource(R.string.guardians_merge_confirm),
                    onConfirm = { asking = true },
                    onCancel = onDismiss,
                    loading = state.busy,
                    enabled = state.ready,
                )
            }
        }),
    ) {
        Column(Modifier.fillMaxWidth().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            BasicText(stringResource(R.string.guardians_merge_intro), style = type.body.copy(color = colors.fg))
            if (review == null) {
                state.problem?.let { MbBanner(MbBannerKind.Error, it.title) }
                MbSearchField(
                    query = query,
                    onQueryChange = { query = it },
                    label = stringResource(R.string.guardians_merge_search),
                    clearLabel = stringResource(R.string.action_close),
                    loading = state.busy,
                )
                state.candidates.forEach { c -> CandidateRow(c) { send { state.choose(c) } } }
                if (state.searched.length >= 2 && state.searched == query.trim() && state.candidates.isEmpty()) {
                    MbEmptyState(stringResource(R.string.guardians_directory_empty))
                }
                return@Column
            }
            MbSectionHeader(stringResource(R.string.guardians_merge_keep), horizontalPadding = 0.dp)
            MbListRow(
                primary = review.keep.name.ifBlank { state.keep?.displayName.orEmpty() },
                secondary = state.keep?.let { childrenLine(it.childrenNames, it.childrenCount) },
                trailing = { MbButton(stringResource(R.string.guardians_merge_other), state::chooseAnother, variant = MbButtonVariant.Quiet) },
            )
            MbSectionHeader(stringResource(R.string.guardians_merge_children), horizontalPadding = 0.dp)
            if (review.children.isEmpty()) BasicText(stringResource(R.string.guardians_merge_no_children), style = type.body.copy(color = colors.fg))
            review.children.forEach { c ->
                MbListRow(primary = "${c.name} · ${stringResource(StudentLabels.relationship(c.relationship))}", secondary = movingNote(c))
            }
            if (review.duplicateHasAccount) MbBanner(MbBannerKind.Warning, stringResource(R.string.guardians_merge_account))
            if (review.pendingInvitation) MbBanner(MbBannerKind.Warning, stringResource(R.string.guardians_merge_invitation))
            review.outstanding?.takeIf { it > 0 }?.let {
                MbBanner(MbBannerKind.Warning, stringResource(R.string.guardians_merge_balance, moneyText(it, currency)))
            }
            if (state.asksFlags) MbRadioGroup(
                options = listOf(
                    MbOption("yes", stringResource(R.string.guardians_merge_unite_yes)),
                    MbOption("no", stringResource(R.string.guardians_merge_unite_no)),
                ),
                selectedId = state.uniteFlags?.let { if (it) "yes" else "no" },
                onSelect = { state.uniteFlags = it == "yes" },
                legend = stringResource(R.string.guardians_merge_unite),
                required = true,
            )
            if (review.children.isNotEmpty()) {
                MbCheckbox(state.verified, { state.verified = it }, stringResource(R.string.guardians_merge_verify))
                MbFieldMessage(stringResource(R.string.guardians_merge_verify_help))
                if (state.verified) MbRadioGroup(
                    options = VerificationDocument.entries.map { MbOption(it.wire, stringResource(StudentLabels.document(it))) },
                    selectedId = state.document?.wire,
                    onSelect = { state.document = VerificationDocument.fromWire(it) },
                    legend = stringResource(R.string.guardians_verify_document),
                    required = true,
                )
            }
            MbTextArea(state.reason, { state.reason = it }, stringResource(R.string.field_reason_required), required = true, error = state.problem?.errors?.get("reason"))
        }
    }

    if (asking && review != null) {
        val kept = review.keep.name.ifBlank { state.keep?.displayName.orEmpty() }
        val moving = if (review.children.isEmpty()) stringResource(R.string.guardians_merge_no_children)
        else stringResource(R.string.guardians_merge_children) + ": " + review.children.joinToString("، ") { it.name }
        // Two copies often carry one name: the children tell them apart.
        val keeps = stringResource(R.string.guardians_merge_keep) + ": " + kept + " · " + state.keep?.let { childrenLine(it.childrenNames, it.childrenCount) }.orEmpty()
        MbDialog(
            title = stringResource(R.string.guardians_merge_sure, duplicate.displayName, kept),
            body = listOf(moving, keeps, stringResource(R.string.guardians_merge_intro), stringResource(R.string.guardians_merge_final)).joinToString("\n\n"),
            confirmLabel = stringResource(R.string.guardians_merge_confirm),
            cancelLabel = stringResource(R.string.action_back),
            destructive = true,
            onConfirm = { asking = false; send(state::merge) },
            onDismiss = { asking = false },
        )
    }
}

/** What moves with the link, or that only the copy's link ends. */
@Composable
private fun movingNote(c: MergeChild): String = if (c.shared) stringResource(R.string.guardians_merge_shared) else listOfNotNull(
    stringResource(R.string.guardians_flag_attendance).takeIf { c.flags.receivesAttendance == true },
    stringResource(R.string.guardians_flag_charges).takeIf { c.flags.canSeeCharges },
    stringResource(R.string.guardians_flag_payer).takeIf { c.flags.isPayer },
).joinToString(" · ")
