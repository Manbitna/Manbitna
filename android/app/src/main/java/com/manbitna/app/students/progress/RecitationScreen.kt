package com.manbitna.app.students.progress

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.ProgressApi
import com.manbitna.app.api.RecitationPupil
import com.manbitna.app.api.RecitationSheet
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbNoStretch
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** تسميع المجموعة (029 FR-032 to FR-036): one pupil after the other, each saved on their own. */
@Composable
internal fun RecitationScreen(api: ProgressApi, groupId: String, onBack: () -> Unit, modifier: Modifier = Modifier) {
    val vm = rememberKept("recitation", api, groupId) { RecitationViewModel(api, groupId) }
    LoadEffect("recitation", vm, failed = { vm.failure != null }) { vm.load() }
    RecitationContent(vm, api, onBack, modifier)
}

@Composable
internal fun RecitationContent(vm: RecitationViewModel, api: ProgressApi, onBack: () -> Unit, modifier: Modifier = Modifier) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val list = rememberLazyListState()
    val firstFocus = remember { FocusRequester() }
    val sheet = vm.sheet
    // Saving leads to the next pupil: on screen, with the keyboard in their first field (FR-033).
    LaunchedEffect(vm.advancedTo) {
        val at = sheet?.pupils?.indexOfFirst { it.studentId == vm.advancedTo } ?: -1
        if (at >= 0) {
            list.animateScrollToItem(at + if (sheet?.missing.isNullOrEmpty()) 1 else 2)
            runCatching { firstFocus.requestFocus() }
        }
    }
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(stringResource(R.string.recitation_title), subtitle = sheet?.groupLabel, onBack = onBack)
        MbNoStretch {
            LazyColumn(Modifier.fillMaxSize(), list, PaddingValues(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                item(key = "date") {
                    Column(verticalArrangement = Arrangement.spacedBy(space.s3)) {
                        vm.failure?.let {
                            MbBanner(
                                MbBannerKind.Error, failureText(it),
                                actionLabel = stringResource(R.string.sync_retry), onAction = { scope.launch { vm.load() } },
                            )
                        }
                        when {
                            sheet == null -> if (vm.failure == null) MbSkeleton()
                            sheet.pupils.isEmpty() -> MbEmptyState(text = stringResource(R.string.sched_empty_roster))
                            else -> MbDateField(sheet.date, { scope.launch { vm.setDate(it) } }, stringResource(R.string.progress_date))
                        }
                    }
                }
                if (sheet != null && sheet.missing.isNotEmpty()) item(key = "unit") {
                    GroupUnit(vm, sheet) { scope.launch { vm.applyGroupUnit() } }
                }
                if (sheet != null) items(sheet.pupils, key = { it.studentId }) { pupil ->
                    PupilCard(
                        vm, sheet, pupil,
                        firstFocus = firstFocus.takeIf { vm.advancedTo == pupil.studentId },
                        onSave = { scope.launch { vm.save(pupil.studentId) } },
                        onStep = { to -> scope.launch { vm.drafts[pupil.studentId]?.step(api, pupil.studentId, to) } },
                    )
                }
            }
        }
    }
}

/** One unit for the pupils nobody chose one for (061 FR-032). */
@Composable
private fun GroupUnit(vm: RecitationViewModel, sheet: RecitationSheet, onApply: () -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusPanel)
    Column(
        Modifier.fillMaxWidth().clip(shape).background(colors.surface).border(space.hair, colors.line, shape).padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        Line(sheet.missing, strong = true)
        MbSelect(
            sheet.unitChoices.map { MbOption(it.value, it.label) },
            vm.groupUnit, { vm.groupUnit = it }, stringResource(R.string.progress_unit),
        )
        if (vm.groupUnit == "verses") {
            MbTextField(
                vm.groupSize, { vm.groupSize = it }, stringResource(R.string.progress_unit_size), kind = MbFieldKind.Number,
                help = stringResource(R.string.progress_unit_size_help),
            )
        }
        MbButton(
            stringResource(R.string.progress_group_apply), onApply, Modifier.fillMaxWidth(),
            loading = vm.groupSaving, enabled = vm.groupUnit.isNotEmpty() && (vm.groupUnit != "verses" || vm.groupSize.isNotEmpty()),
        )
    }
}

/** One pupil: who, what the date already holds, and the fields when it is their turn. */
@Composable
private fun PupilCard(
    vm: RecitationViewModel,
    sheet: RecitationSheet,
    pupil: RecitationPupil,
    firstFocus: FocusRequester?,
    onSave: () -> Unit,
    onStep: (com.manbitna.app.api.PassageRef) -> Unit,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusPanel)
    val writable = vm.writable(pupil)
    val open = writable && vm.open == pupil.studentId
    Column(
        Modifier.fillMaxWidth().clip(shape).background(colors.surface).border(space.hair, colors.line, shape),
    ) {
        Row(
            Modifier.fillMaxWidth().defaultMinSize(minHeight = space.touchTarget)
                .then(if (writable) Modifier.clickable(role = Role.Button) { vm.toggle(pupil.studentId) } else Modifier)
                .padding(space.s4),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                Line(pupil.name, strong = true)
                if (!pupil.absent) Line(pupil.unitLabel, secondary = true)
                pupil.recorded.forEach { lesson ->
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbStatusChip(MbStatusKind.Present, stringResource(R.string.recitation_recorded))
                        Line(listOfNotNull(lesson.label.takeIf { it.isNotEmpty() }, lesson.mark).joinToString(" · "), Modifier.weight(1f))
                    }
                }
                if (writable && !open && pupil.recorded.isNotEmpty()) Line(stringResource(R.string.recitation_again), secondary = true)
            }
            if (pupil.absent) MbStatusChip(MbStatusKind.Absent, sheet.absentLabel)
            if (writable) {
                Icon(
                    painterResource(if (open) R.drawable.ic_chevron_up else R.drawable.ic_chevron_down), null,
                    tint = colors.fg2, modifier = Modifier.size(16.dp),
                )
            }
        }
        val draft = vm.drafts[pupil.studentId]
        if (open && draft != null) {
            Column(
                Modifier.fillMaxWidth().padding(start = space.s4, end = space.s4, bottom = space.s4),
                verticalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                LessonFields(draft, sheet.kinds, sheet.surahs, onStep, firstFocus, onDone = onSave)
                // Beside the button that was tapped: the top of a tall form is off the screen by then.
                SaveMessage(draft, onSave, dateHere = true)
                MbButton(stringResource(R.string.recitation_save), onSave, Modifier.fillMaxWidth(), loading = draft.saving)
            }
        }
    }
}
