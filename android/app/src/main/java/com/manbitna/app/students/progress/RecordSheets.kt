package com.manbitna.app.students.progress

import android.widget.Toast
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.foundation.text.BasicText
import com.manbitna.app.R
import com.manbitna.app.api.PassageRef
import com.manbitna.app.api.RecitationKind
import com.manbitna.app.api.RecitationSurah
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * Records, corrects, voids or practises one lesson of the pupil on screen (029 FR-031). The saves run in [scope], the
 * page's, so closing the sheet does not cut one short.
 */
@Composable
internal fun RecordSheet(vm: StudentProgressViewModel, task: RecordTask, scope: CoroutineScope) {
    val space = LocalMbSpacing.current
    val context = LocalContext.current
    val draft = task.draft
    val lessonForm = task.kind == RecordTask.Kind.Record || task.kind == RecordTask.Kind.Correct
    val done = stringResource(
        when (task.kind) {
            RecordTask.Kind.Record -> R.string.progress_notice_recorded
            RecordTask.Kind.Correct -> R.string.progress_notice_corrected
            RecordTask.Kind.Void -> R.string.progress_notice_voided
            RecordTask.Kind.Practise -> R.string.progress_notice_practised
        },
    )
    val save: () -> Unit = { scope.launch { if (vm.save(task)) Toast.makeText(context, done, Toast.LENGTH_SHORT).show() } }
    val voidLabel = stringResource(R.string.progress_void)
    val practiceLabel = stringResource(R.string.progress_add_practice)
    val lesson = task.lesson
    val more = if (task.kind != RecordTask.Kind.Correct || lesson == null) emptyList() else listOfNotNull(
        MbDataAction(practiceLabel, R.drawable.ic_refresh_cw) { vm.practise(lesson, task.about, task.options?.today ?: draft.date) }.takeIf { task.assigned },
        MbDataAction(voidLabel, R.drawable.ic_circle_x, danger = true) { vm.void(lesson, task.about) },
    )
    MbBottomSheet(
        onDismiss = vm::closeTask,
        title = stringResource(
            when (task.kind) {
                RecordTask.Kind.Record -> R.string.progress_add
                RecordTask.Kind.Correct -> R.string.progress_correct
                RecordTask.Kind.Void -> R.string.progress_void
                RecordTask.Kind.Practise -> R.string.progress_add_practice
            },
        ),
        footer = {
            Column(verticalArrangement = Arrangement.spacedBy(space.s3)) {
                SaveMessage(draft, save, dateHere = false)
                MbButtonRow(more = more) { button ->
                    MbButton(stringResource(R.string.action_cancel), vm::closeTask, button, MbButtonVariant.Secondary)
                    MbButton(
                        when (task.kind) {
                            RecordTask.Kind.Void -> voidLabel
                            else -> stringResource(R.string.progress_save)
                        },
                        save, button, if (task.kind == RecordTask.Kind.Void) MbButtonVariant.DangerFill else MbButtonVariant.Primary,
                        loading = draft.saving, enabled = !lessonForm || task.options != null,
                    )
                }
            }
        },
    ) {
        Column(Modifier.fillMaxWidth().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            if (task.about.isNotBlank()) Line(task.about, strong = true)
            val options = task.options
            when {
                !lessonForm -> {}
                options != null -> {
                    MbDateField(draft.date, { draft.date = it }, stringResource(R.string.progress_date), error = draft.refused["date"])
                    LessonFields(draft, options.kinds, options.surahs, onStep = { scope.launch { vm.step(task, it) } })
                }
                task.failure != null -> MbBanner(
                    MbBannerKind.Error, failureText(requireNotNull(task.failure)),
                    actionLabel = stringResource(R.string.sync_retry), onAction = { scope.launch { vm.prepare(task) } },
                )
                else -> MbSkeleton()
            }
            if (task.kind == RecordTask.Kind.Void) Line(stringResource(R.string.progress_void_effect), secondary = true)
            if (task.kind == RecordTask.Kind.Practise) {
                MbTextField(
                    draft.count, { draft.count = it }, stringResource(R.string.progress_count), kind = MbFieldKind.Number,
                    help = stringResource(R.string.progress_count_help), error = draft.refused["count"], required = true,
                )
                MbDateField(draft.date, { draft.date = it }, stringResource(R.string.progress_date), error = draft.refused["date"])
            }
            if (task.kind != RecordTask.Kind.Record && (!lessonForm || options != null)) {
                MbTextField(
                    draft.reason, { draft.reason = it }, stringResource(R.string.progress_reason), error = draft.refused["reason"],
                    required = task.kind != RecordTask.Kind.Practise,
                )
            }
        }
    }
}

/** Why the last save did not go through. Without a connection the values stay and are sent again (029 FR-036). */
@Composable
internal fun SaveMessage(draft: LessonDraft, onResend: () -> Unit, dateHere: Boolean) {
    when (val problem = draft.problem) {
        null -> {}
        SaveProblem.NotSaved -> MbBanner(
            MbBannerKind.Error, stringResource(R.string.recitation_not_saved),
            actionLabel = stringResource(R.string.recitation_resend), onAction = onResend,
        )
        SaveProblem.Reused -> MbBanner(MbBannerKind.Warning, stringResource(R.string.recitation_reused))
        is SaveProblem.Refused -> MbBanner(MbBannerKind.Error, failureText(problem.error))
    }
    if (dateHere) draft.refused["date"]?.let { MbFieldMessage(it, isError = true) }
}

/** The passage and the figures of one lesson, the same on the class sheet and on a pupil's page (029 FR-032, FR-034). */
@Composable
internal fun LessonFields(
    draft: LessonDraft,
    kinds: List<RecitationKind>,
    surahs: List<RecitationSurah>,
    onStep: (PassageRef) -> Unit,
    /** Given when a save led to this pupil: the mark takes the keyboard, or the page when no passage is proposed. */
    firstFocus: FocusRequester? = null,
    /** The keyboard's own «done» saves. */
    onDone: (() -> Unit)? = null,
) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    if (!draft.typedPassage && (draft.choice != null || !draft.choosing)) PassageStepper(draft, onStep)
    if (draft.choosing) {
        MbTextField(
            draft.page, { draft.page = it }, stringResource(R.string.progress_page),
            if (firstFocus != null && draft.choice == null) Modifier.focusRequester(firstFocus) else Modifier, MbFieldKind.Number,
        )
        MbSelect(
            listOf(MbOption("", stringResource(R.string.progress_surah_none))) +
                surahs.map { MbOption(it.number.toString(), "${digits.format(it.number)} · ${it.name}") },
            draft.surah, { draft.surah = it }, stringResource(R.string.progress_surah),
        )
        PairRow(
            { MbTextField(draft.from, { draft.from = it }, stringResource(R.string.progress_from), it, MbFieldKind.Number) },
            { MbTextField(draft.to, { draft.to = it }, stringResource(R.string.progress_to), it, MbFieldKind.Number) },
        )
    }
    draft.refused["passage"]?.let { MbFieldMessage(it, isError = true) }
    val ime = if (onDone == null) ImeAction.Default else ImeAction.Done
    val actions = KeyboardActions(onDone = { onDone?.invoke() })
    PairRow(
        {
            MbTextField(
                draft.mark, { draft.mark = it }, stringResource(R.string.progress_mark_short),
                if (firstFocus != null && draft.choice != null) it.focusRequester(firstFocus) else it, MbFieldKind.Number,
                error = draft.refused["mark"], imeAction = ime, keyboardActions = actions,
            )
        },
        {
            MbTextField(
                draft.errors, { draft.errors = it }, stringResource(R.string.recitation_errors), it, MbFieldKind.Number,
                error = draft.refused["errors"], imeAction = ime, keyboardActions = actions,
            )
        },
    )
    PairRow(
        {
            MbTextField(
                draft.prompts, { draft.prompts = it }, stringResource(R.string.recitation_prompts), it, MbFieldKind.Number,
                error = draft.refused["prompts"], imeAction = ime, keyboardActions = actions,
            )
        },
        {
            MbTextField(
                draft.target, { draft.target = it }, stringResource(R.string.progress_repetition), it, MbFieldKind.Number,
                error = draft.refused["target"], imeAction = ime, keyboardActions = actions,
            )
        },
    )
    MbSelect(
        kinds.map { MbOption(it.key, it.label) }, draft.kind, { draft.kind = it }, stringResource(R.string.progress_kind),
        Modifier.padding(bottom = space.s1), error = draft.refused["kind"],
    )
}

/** Two short fields side by side. */
@Composable
private fun PairRow(first: @Composable (Modifier) -> Unit, second: @Composable (Modifier) -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s3), verticalAlignment = Alignment.Top) {
        first(Modifier.weight(1f))
        second(Modifier.weight(1f))
    }
}

/** The passage between its neighbours in the pupil's learning unit, and the way to any other. */
@Composable
private fun PassageStepper(draft: LessonDraft, onStep: (PassageRef) -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val choice = draft.choice
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            RoundStep(R.drawable.ic_chevron_left, stringResource(R.string.recitation_previous), choice?.previous != null) { choice?.previous?.let(onStep) }
            BasicText(
                choice?.label ?: stringResource(R.string.recitation_no_passage),
                Modifier.weight(1f).padding(horizontal = LocalMbSpacing.current.s2),
                style = type.bodyStrong.copy(color = if (choice == null) colors.fg2 else colors.fg, fontWeight = FontWeight(700), textAlign = TextAlign.Center),
            )
            RoundStep(R.drawable.ic_chevron_right, stringResource(R.string.recitation_next), choice?.next != null) { choice?.next?.let(onStep) }
        }
        if (!draft.choosing) {
            MbButton(stringResource(R.string.progress_passage_other), { draft.choosing = true }, variant = MbButtonVariant.Quiet)
        }
    }
}
