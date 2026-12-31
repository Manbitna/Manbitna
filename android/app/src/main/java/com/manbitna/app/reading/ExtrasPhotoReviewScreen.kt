package com.manbitna.app.reading

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.PaperApi
import com.manbitna.app.api.PaperAvailWindow
import com.manbitna.app.api.PaperExtrasEntry
import com.manbitna.app.api.PaperNewExercise
import com.manbitna.app.api.PaperTermRowInput
import com.manbitna.app.paper.composeTermNote
import com.manbitna.app.paper.rememberCalls
import com.manbitna.app.paper.sheetNumber
import com.manbitna.app.paper.slotsToWindows
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.util.UUID

/**
 * Exercises, end-of-term and availability photo review (060 Slice 3 — p_read_ex, p_read_term, p_read_av).
 * Only crossed circles prefill answers; handwritten boxes are shown as crops beside empty fields (FR-008).
 */
@Composable
fun ExtrasPhotoReviewScreen(
    api: PaperApi,
    extras: PaperExtrasEntry,
    reading: SheetReading,
    onUpdateReading: (SheetReading) -> Unit,
    onSaved: () -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val calls = rememberCalls()
    val kind = extras.sheet.kind
    val batch = rememberSaveable(extras.sheet.id) { UUID.randomUUID().toString() }
    var keepOpen by rememberSaveable(extras.sheet.id) { mutableStateOf(false) }
    var at by rememberSaveable(extras.sheet.id) { mutableIntStateOf(0) }

    val exIds = remember(extras.exercises) { extras.exercises.map { it.id } }
    val handedIn = remember(extras.sheet.id) {
        mutableStateMapOf<String, Set<String>>().apply {
            putAll(ReadingRules.buildExercisesPrefill(reading, exIds))
        }
    }
    var newTitle by rememberSaveable(extras.sheet.id) { mutableStateOf("") }
    var newSubject by rememberSaveable(extras.sheet.id) { mutableStateOf("") }
    var newDue by rememberSaveable(extras.sheet.id) { mutableStateOf("") }

    val (initialTermChoices, backNoteStudents) = remember(extras.sheet.id) { ReadingRules.buildTermPrefill(reading) }
    val termRows = remember(extras.sheet.id) {
        mutableStateMapOf<String, PaperTermRowInput>().apply {
            extras.pupils.forEach { p ->
                // Handwritten feedback, home activity, and goal fields always start empty (FR-008).
                put(p.id, PaperTermRowInput(choices = initialTermChoices[p.id].orEmpty()))
            }
        }
    }
    val availSlots = remember(extras.sheet.id) {
        mutableStateMapOf<Pair<Int, Int>, Boolean>().apply {
            ReadingRules.buildAvailabilityPrefill(reading).forEach { put(it, true) }
        }
    }

    val unresolved = ReadingRules.unresolvedMemoAnswers(reading)
    val canSave = unresolved.isEmpty() && extras.sheet.state != "entered"

    fun resolveAnswer(pageNo: Int, ans: AnswerReading, value: String) {
        val next = ReadingRules.settleMemoAnswer(reading, pageNo, ans.row, ans.field, value)
        onUpdateReading(next)
        if (value == "1") {
            when (kind) {
                "exercises" -> if (ans.field.startsWith("ex_") && ans.studentId != null) {
                    val idx = ans.field.removePrefix("ex_").toIntOrNull()
                    val exId = idx?.let(exIds::getOrNull)
                    if (exId != null) handedIn[ans.studentId] = handedIn[ans.studentId].orEmpty() + exId
                }
                "term" -> if (ans.field.startsWith("ch_") && ans.studentId != null) {
                    val idx = ans.field.removePrefix("ch_").toIntOrNull()
                    if (idx != null) {
                        val cur = termRows[ans.studentId] ?: PaperTermRowInput()
                        termRows[ans.studentId] = cur.copy(choices = cur.choices + idx)
                    }
                }
                "availability" -> if (ans.field.startsWith("h_")) {
                    val hour = ans.field.removePrefix("h_").toIntOrNull()
                    val day = listOf(7, 1, 2, 3, 4, 5, 6).getOrNull(ans.row)
                    if (day != null && hour != null) availSlots[day to hour] = true
                }
            }
        }
    }

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(title = extras.sheet.name, onBack = onBack)
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
            BasicText(
                "${stringResource(R.string.paper_sheet)} ${sheetNumber(extras.sheet.number)} · ${extras.sheet.teacher}",
                style = type.caption.copy(color = colors.fg2),
            )
            if (unresolved.isNotEmpty()) {
                MbListCard {
                    Column(Modifier.padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                        BasicText(
                            digits.format(stringResource(R.string.paper_photo_to_confirm_count, unresolved.size)),
                            style = type.bodyStrong.copy(color = colors.fg),
                        )
                        unresolved.forEach { (pageNo, ans) ->
                            val who = extras.pupils.firstOrNull { it.id == ans.studentId }?.name
                                ?: extras.days.getOrNull(ans.row)?.label
                                ?: digits.format("${ans.row + 1}")
                            Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                                BasicText("$who · ${ans.field}", style = type.bodyStrong.copy(color = colors.fg))
                                Row(horizontalArrangement = Arrangement.spacedBy(space.s1)) {
                                    ans.circleCrops.forEach { crop ->
                                        crop.toImageBitmap()?.let { bmp ->
                                            Image(bmp, null, Modifier.clip(RoundedCornerShape(4.dp)), contentScale = ContentScale.Fit)
                                        }
                                    }
                                }
                                Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                                    MbButton(stringResource(R.string.paper_photo_confirm_choice, "✓"), { resolveAnswer(pageNo, ans, "1") }, Modifier.weight(1f), MbButtonVariant.Secondary)
                                    MbButton(stringResource(R.string.action_cancel), { resolveAnswer(pageNo, ans, "") }, Modifier.weight(1f), MbButtonVariant.Secondary)
                                }
                            }
                        }
                    }
                }
            }

            when (kind) {
                "exercises" -> {
                    extras.pupils.forEach { pupil ->
                        val already = pupil.handedIn.toSet()
                        val picked = handedIn[pupil.id].orEmpty()
                        MbListCard {
                            Column(Modifier.padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                                BasicText(pupil.name, style = type.bodyStrong.copy(color = colors.fg))
                                extras.exercises.forEach { ex ->
                                    val done = ex.id in already
                                    MbCheckbox(
                                        done || ex.id in picked,
                                        { on ->
                                            if (!done) handedIn[pupil.id] = if (on) picked + ex.id else picked - ex.id
                                        },
                                        "${ex.title} · ${ex.due}",
                                    )
                                }
                            }
                        }
                    }
                    val boxCrop = reading.pages.values.firstNotNullOfOrNull { it.handwritingCrops["sheet:new_exercises"] }
                    MbListCard {
                        Column(Modifier.padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                            BasicText(stringResource(R.string.paper_exercises_new), style = type.bodyStrong.copy(color = colors.fg))
                            boxCrop?.toImageBitmap()?.let { bmp ->
                                Image(bmp, null, Modifier.fillMaxWidth().heightIn(max = 120.dp).clip(RoundedCornerShape(4.dp)), contentScale = ContentScale.Fit)
                            }
                            MbTextField(newTitle, { newTitle = it }, stringResource(R.string.paper_exercises_title))
                            MbTextField(newSubject, { newSubject = it }, stringResource(R.string.paper_exercises_subject))
                            MbTextField(newDue, { newDue = it }, stringResource(R.string.paper_exercises_due))
                        }
                    }
                }
                "term" -> if (extras.pupils.isNotEmpty()) {
                    val index = at.coerceIn(0, extras.pupils.lastIndex)
                    val pupil = extras.pupils[index]
                    val row = termRows[pupil.id] ?: PaperTermRowInput()
                    val labels = extras.labels
                    val pWell = extras.groupPrefixes.getOrElse(0) { stringResource(R.string.paper_term_group_well) }
                    val pImprove = extras.groupPrefixes.getOrElse(1) { stringResource(R.string.paper_term_group_improve) }
                    val pHome = extras.groupPrefixes.getOrElse(2) { stringResource(R.string.paper_term_group_home) }
                    BasicText(
                        stringResource(R.string.paper_pupil_of, digits.format("${index + 1}"), digits.format("${extras.pupils.size}")),
                        style = type.caption.copy(color = colors.fg2),
                    )
                    if (pupil.id in backNoteStudents) {
                        MbBanner(MbBannerKind.Info, stringResource(R.string.paper_term_back_note))
                    }
                    val pageNo = index / 6 + 1
                    val pageRow = index % 6
                    val goalNewCrop = reading.pages[pageNo]?.handwritingCrops?.get("$pageRow:goal_new")
                    val goalRevCrop = reading.pages[pageNo]?.handwritingCrops?.get("$pageRow:goal_review")
                    MbListCard {
                        Column(Modifier.padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                            BasicText(pupil.name, style = type.bodyStrong.copy(color = colors.fg))
                            listOf(pWell to 0..2, pImprove to 3..5, pHome to 6..8).forEach { (heading, range) ->
                                BasicText(heading, style = type.bodyStrong.copy(color = colors.fg2))
                                range.forEach { i ->
                                    labels.getOrNull(i)?.let { lb ->
                                        MbCheckbox(i in row.choices, { on ->
                                            val next = if (on) row.choices + i else row.choices - i
                                            termRows[pupil.id] = row.copy(choices = next)
                                        }, lb)
                                    }
                                }
                            }
                            MbTextField(row.feedback, { termRows[pupil.id] = row.copy(feedback = it) }, stringResource(R.string.paper_term_feedback))
                            MbTextField(row.homeActivity, { termRows[pupil.id] = row.copy(homeActivity = it) }, stringResource(R.string.paper_term_home_activity))
                            goalNewCrop?.toImageBitmap()?.let { bmp ->
                                Image(bmp, null, Modifier.fillMaxWidth().heightIn(max = 80.dp).clip(RoundedCornerShape(4.dp)), contentScale = ContentScale.Fit)
                            }
                            MbTextField(row.goalNew, { termRows[pupil.id] = row.copy(goalNew = it) }, stringResource(R.string.paper_term_goal_new))
                            goalRevCrop?.toImageBitmap()?.let { bmp ->
                                Image(bmp, null, Modifier.fillMaxWidth().heightIn(max = 80.dp).clip(RoundedCornerShape(4.dp)), contentScale = ContentScale.Fit)
                            }
                            MbTextField(row.goalReview, { termRows[pupil.id] = row.copy(goalReview = it) }, stringResource(R.string.paper_term_goal_review))
                            val preview = composeTermNote(labels, pWell, pImprove, row.choices, row.feedback, row.homeActivity)
                            if (preview == null) {
                                MbBanner(MbBannerKind.Error, stringResource(R.string.paper_error_note_long))
                            } else {
                                val combined = listOf(preview.first, preview.second).filter { it.isNotEmpty() }.joinToString(" / ")
                                if (combined.isNotEmpty()) {
                                    BasicText("${stringResource(R.string.paper_term_preview)}: $combined", style = type.caption.copy(color = colors.fg2))
                                }
                            }
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbButton(stringResource(R.string.paper_previous_pupil), { at = index - 1 }, Modifier.weight(1f), MbButtonVariant.Secondary, enabled = index > 0)
                        MbButton(stringResource(R.string.paper_next_pupil), { at = index + 1 }, Modifier.weight(1f), MbButtonVariant.Secondary, enabled = index < extras.pupils.lastIndex)
                    }
                }
                "availability" -> {
                    extras.days.forEach { day ->
                        MbListCard {
                            Column(Modifier.padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                                BasicText(day.label, style = type.bodyStrong.copy(color = colors.fg))
                                extras.hours.chunked(4).forEach { chunk ->
                                    Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                                        chunk.forEach { h ->
                                            val key = day.weekday to h.hour
                                            MbCheckbox(availSlots[key] == true, { availSlots[key] = it }, h.label)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            MbCheckbox(keepOpen, { keepOpen = it }, stringResource(R.string.paper_keep_open))
        }
        Column(Modifier.fillMaxWidth().background(colors.raised).padding(space.s3)) {
            val label = if (unresolved.isEmpty()) stringResource(R.string.paper_save)
            else digits.format(pluralStringResource(R.plurals.paper_photo_remaining_pupils, unresolved.size, unresolved.size))
            MbButton(
                label,
                {
                    calls.run {
                        when (kind) {
                            "exercises" -> {
                                val newEx = if (newTitle.isNotBlank() && newSubject.isNotBlank() && newDue.isNotBlank()) {
                                    listOf(PaperNewExercise(newTitle, newSubject, newDue))
                                } else {
                                    emptyList()
                                }
                                api.saveExercises(extras.sheet.id, batch, keepOpen, handedIn.toMap(), newEx, fromPhoto = true)
                            }
                            "term" -> api.saveTerm(extras.sheet.id, batch, keepOpen, termRows.toMap(), fromPhoto = true)
                            "availability" -> {
                                val chosen = availSlots.filterValues { it }.keys
                                api.saveAvailability(extras.sheet.id, batch, keepOpen, slotsToWindows(chosen), fromPhoto = true)
                            }
                        }
                        onSaved()
                    }
                },
                Modifier.fillMaxWidth(), size = MbButtonSize.Wide, icon = if (canSave) R.drawable.ic_check else null,
                loading = calls.busy, enabled = canSave,
            )
        }
    }
}
