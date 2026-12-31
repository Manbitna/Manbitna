package com.manbitna.app.timetable

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.transportFailure
import com.manbitna.app.extrasessions.ExtraChipRow
import com.manbitna.app.extrasessions.ExtraChoiceChip
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSheetButtons
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTimePicker
import com.manbitna.app.ui.components.grouped
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val NONE = "none"

/** «+» on the office day (064 FR-026, FR-027): group, teacher, room, day and time, and «متى؟». */
@Composable
internal fun LessonAddSheet(
    vm: LessonAddViewModel,
    groups: List<GroupRef>,
    staff: SlotChoices,
    onDismiss: () -> Unit,
    onAdded: (Added) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val space = LocalMbSpacing.current
    LaunchedEffect(vm) { vm.load() }
    // The school says whether it fits, 300 ms after the last change of what it reads.
    LaunchedEffect(vm.groupId, vm.teacherId, vm.roomId, vm.date, vm.start, vm.end, vm.weekly, vm.typeId) {
        delay(300)
        vm.refresh()
    }
    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.change_add_title),
        footer = {
            MbSheetButtons(
                stringResource(if (vm.weekly) R.string.change_add_confirm_weekly else R.string.change_add_confirm_once),
                onConfirm = { scope.launch { vm.confirm()?.let(onAdded) } },
                onCancel = onDismiss,
                loading = vm.busy,
                enabled = vm.canConfirm,
            )
        },
    ) {
        Column(Modifier.padding(horizontal = space.s4, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            vm.problem?.let {
                MbBanner(MbBannerKind.Error, if (it.transportFailure != null) stringResource(R.string.change_not_saved) else changeProblemText(it))
            }
            MbSelect(
                groups.map { MbOption(it.id, it.label) }, vm.groupId.ifBlank { null }, { vm.groupId = it },
                stringResource(R.string.extra_field_group),
            )
            MbSelect(
                staff.teachers.map { MbOption(it.id, it.name) }
                    .grouped(stringResource(R.string.staff_other_employees), staff.others.map { MbOption(it.id, it.name) }),
                vm.shownTeacher, { vm.teacherId = it }, stringResource(R.string.extra_field_teacher),
            )
            MbSelect(
                listOf(MbOption(NONE, stringResource(R.string.extra_room_none))) + staff.rooms.map { MbOption(it.id, it.name) },
                vm.roomId ?: NONE, { id -> vm.roomId = id.takeIf { it != NONE } }, stringResource(R.string.extra_field_room),
            )
            MbDateField(vm.date, { vm.date = it }, stringResource(R.string.change_field_date))
            MbTimePicker(stringResource(R.string.change_field_start), vm.start, vm::pickStart)
            MbTimePicker(stringResource(R.string.change_field_end), vm.end, vm::pickEnd)

            val findings = if (vm.weekly) {
                vm.preview?.let { p -> (p.after.flatMap { it.warnings } + p.weekly.findings).distinct().map { it.severity to it.text } }
            } else vm.check?.findings?.filter { it.severity != "info" }?.map { it.severity to it.text }
            findings?.forEach { (severity, text) ->
                MbBanner(if (severity == "block") MbBannerKind.Error else MbBannerKind.Warning, text)
            }
            if (findings?.isEmpty() == true) MbBanner(MbBannerKind.Success, stringResource(R.string.change_fits))

            MbRadioGroup(
                options = listOf(
                    MbOption("once", stringResource(R.string.change_once)),
                    MbOption("weekly", stringResource(R.string.change_weekly)),
                ),
                selectedId = if (vm.weekly) "weekly" else "once",
                onSelect = { vm.weekly = it == "weekly" },
                legend = stringResource(R.string.change_when),
            )
            if (vm.weekly) {
                val told = vm.preview?.groups.orEmpty()
                if (told.isNotEmpty()) MbCheckbox(
                    vm.notifyFamilies, { vm.notifyFamilies = it },
                    stringResource(R.string.change_notify_families, told.joinToString("، ") { it.name }, vm.preview?.pupils ?: 0),
                )
            } else {
                // Families are always told of an extra session, so there is nothing to tick.
                BasicText(
                    stringResource(R.string.change_add_once_hint),
                    style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2),
                )
                ExtraChipRow { vm.types.forEach { t -> ExtraChoiceChip(t.label, vm.typeId == t.id, { vm.typeId = t.id }) } }
                MbTextArea(vm.note, { vm.note = it }, stringResource(R.string.extra_field_note), maxChars = 300)
            }
        }
    }
}
