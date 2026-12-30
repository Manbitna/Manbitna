package com.manbitna.app.groups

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
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.GroupPlacement
import com.manbitna.app.api.GroupSummary
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbSheetButtons
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/** The group chosen in a form, and why when it is full (002 FR-024). An empty id is no group. */
data class GroupPick(val groupId: String = "", val reason: String = "", val label: String = "")

val GroupSummary.isFull: Boolean get() = capacity != null && studentCount >= capacity

/** Whether [adding] more pupils go over the places of the picked group. */
internal fun List<GroupSummary>.needsReason(groupId: String, adding: Int): Boolean =
    firstOrNull { it.id == groupId }?.let { it.capacity != null && it.studentCount + adding > it.capacity } == true

/** «الصف الثالث · 14/14 · ممتلئة»; the programme and the period too when another group has the same label. */
internal fun groupChoiceLabel(g: GroupSummary, all: List<GroupSummary>, full: String): String = listOfNotNull(
    g.label,
    "${g.programmeName} · ${g.periodLabel}".takeIf { all.any { o -> o.id != g.id && o.label == g.label } },
    g.capacity?.let { "${g.studentCount}/$it" },
    full.takeIf { g.isFull },
).joinToString(" · ")

/** The active groups, null while they load or when they could not be read. */
@Composable
fun rememberOpenGroups(api: SchedulingApi): Pair<List<GroupSummary>?, Boolean> {
    var groups by remember(api) { mutableStateOf<List<GroupSummary>?>(null) }
    var failed by remember(api) { mutableStateOf(false) }
    LaunchedEffect(api) {
        try {
            groups = api.listGroups().filterNot { it.archived }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            failed = true
        }
    }
    return groups to failed
}

/**
 * The group select shared by enrolment, approval, the pupil's page and a selection (002 FR-024, 003 FR-010a). Every
 * choice says its places; a full one asks for the reason at once. [required] when the group is the point of the form.
 */
@Composable
fun GroupField(
    api: SchedulingApi,
    pick: GroupPick,
    onPick: (GroupPick) -> Unit,
    errors: Map<String, String>,
    modifier: Modifier = Modifier,
    required: Boolean = false,
    adding: Int = 1,
) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val (groups, failed) = rememberOpenGroups(api)
    val full = stringResource(R.string.groups_full_chip)
    val none = MbOption("", stringResource(R.string.students_filter_no_group))
    val options = groups.orEmpty().map { MbOption(it.id, digits.format(groupChoiceLabel(it, groups.orEmpty(), full))) }
    val reasonError = errors["capacity_override_reason"]
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(space.s1)) {
        MbSelect(
            options = if (required) options else listOf(none) + options,
            selectedId = pick.groupId.takeIf { !required || it.isNotEmpty() },
            onSelect = { id -> onPick(GroupPick(id, pick.reason, groups.orEmpty().firstOrNull { it.id == id }?.label.orEmpty())) },
            label = stringResource(if (required) R.string.import_field_student_group else R.string.students_field_group),
            error = errors["group_id"] ?: stringResource(R.string.android_school_work_unavailable).takeIf { failed },
            enabled = groups != null,
        )
        if (!required && pick.groupId.isEmpty()) MbFieldMessage(stringResource(R.string.students_group_help))
        if (pick.groupId.isNotEmpty() && (reasonError != null || groups.orEmpty().needsReason(pick.groupId, adding))) {
            MbTextField(
                value = pick.reason,
                onValueChange = { onPick(pick.copy(reason = it)) },
                label = stringResource(R.string.groups_override_reason),
                help = stringResource(R.string.groups_override_help),
                error = reasonError,
                required = true,
            )
        }
    }
}

/** Adds the pupils of a record or of a selection to one group (003 FR-010a). */
class AddToGroupState(private val api: SchedulingApi, private val studentIds: suspend () -> List<String>) {
    var pick by mutableStateOf(GroupPick())
    var busy by mutableStateOf(false)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set
    /** The server refused the size after all: somebody took the last place. */
    val errors: Map<String, String> get() = problem?.let { p ->
        if (p.code == "capacity_exceeded" && p.canOverride) mapOf("capacity_override_reason" to p.title) else p.errors
    }.orEmpty()
    /** What no field of the sheet shows. */
    val banner: String? get() = problem?.takeIf { p -> errors.keys.none { it in setOf("group_id", "starts_on", "capacity_override_reason") } }
        ?.let { p -> p.errors.values.firstOrNull() ?: p.title }

    suspend fun submit(startsOn: String): GroupPlacement? {
        if (busy) return null
        busy = true
        problem = null
        return try {
            api.addStudentsToGroup(pick.groupId, studentIds(), startsOn, pick.reason.trim().ifEmpty { null })
        } catch (refused: ProblemException) {
            problem = refused.problem
            null
        } finally {
            busy = false
        }
    }
}

@Composable
fun AddToGroupSheet(
    api: SchedulingApi,
    /** The pupil's name, or how many are selected. */
    who: String,
    count: Int,
    studentIds: suspend () -> List<String>,
    onAdded: (GroupPlacement, groupLabel: String) -> Unit,
    onDismiss: () -> Unit,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val state = remember(api) { AddToGroupState(api, studentIds) }
    val zone = LocalMbDateSettings.current.zoneId
    var startsOn by remember { mutableStateOf(LocalDate.now(zone).toString()) }
    val title = stringResource(R.string.students_add_to_group)
    MbBottomSheet(
        onDismiss = onDismiss,
        title = title,
        footer = {
            MbSheetButtons(
                confirm = stringResource(R.string.students_add_to_group),
                onConfirm = { scope.launch { state.submit(startsOn)?.let { onAdded(it, state.pick.label) } } },
                onCancel = onDismiss,
                loading = state.busy,
                enabled = state.pick.groupId.isNotEmpty() && startsOn.isNotBlank(),
            )
        },
    ) {
        Column(Modifier.fillMaxWidth().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            BasicText(who, style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg))
            state.banner?.let { MbBanner(MbBannerKind.Error, it) }
            GroupField(api, state.pick, { state.pick = it }, state.errors, required = true, adding = count)
            MbDateField(
                startsOn, { startsOn = it }, stringResource(R.string.groups_add_from),
                help = stringResource(R.string.groups_add_from_help), error = state.errors["starts_on"], required = true,
            )
        }
    }
}

/** What the toast says: how many were added to which group, and how many were in it already. */
@Composable
internal fun rememberPlacedText(): (GroupPlacement, String) -> String {
    val resources = androidx.compose.ui.platform.LocalContext.current.resources
    return { placed, label ->
        listOfNotNull(
            resources.getQuantityString(R.plurals.students_grouped_count, placed.added, placed.added, label),
            placed.already.takeIf { it > 0 }?.let { resources.getQuantityString(R.plurals.groups_notice_already, it, it) },
        ).joinToString(" ")
    }
}
