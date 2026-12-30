package com.manbitna.app.paper

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.PaperApi
import com.manbitna.app.api.PaperAvailWindow
import com.manbitna.app.api.PaperExtrasEntry
import com.manbitna.app.api.PaperNewExercise
import com.manbitna.app.api.PaperTermRowInput
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.util.UUID

/** Mirrors Rust `domain::paper::compose_term_note` so preview matches saved text. */
internal fun composeTermNote(
    labels: List<String>,
    prefixWell: String,
    prefixImprove: String,
    chosen: Set<Int>,
    feedbackTyped: String,
    homeTyped: String,
): Pair<String, String>? {
    val indices = chosen.filter { it in 0 until minOf(labels.size, 9) }.sorted()
    val well = indices.filter { it < 3 }.map { labels[it] }
    val improve = indices.filter { it in 3..5 }.map { labels[it] }
    val home = indices.filter { it >= 6 }.map { labels[it] }
    val fbParts = mutableListOf<String>()
    if (well.isNotEmpty()) fbParts.add("$prefixWell: ${well.joinToString("، ")}")
    if (improve.isNotEmpty()) fbParts.add("$prefixImprove: ${improve.joinToString("، ")}")
    var feedback = fbParts.joinToString(". ")
    val ft = feedbackTyped.trim()
    if (ft.isNotEmpty()) feedback = if (feedback.isNotEmpty()) "$feedback. $ft" else ft
    var homeActivity = home.joinToString("، ")
    val ht = homeTyped.trim()
    if (ht.isNotEmpty()) homeActivity = if (homeActivity.isNotEmpty()) "$homeActivity. $ht" else ht
    if (feedback.length > 280 || homeActivity.length > 280) return null
    return feedback to homeActivity
}

internal fun slotsToWindows(selected: Set<Pair<Int, Int>>): List<PaperAvailWindow> {
    val days = listOf(7, 1, 2, 3, 4, 5, 6)
    val out = mutableListOf<PaperAvailWindow>()
    for (day in days) {
        val hours = selected.filter { it.first == day }.map { it.second }.sorted()
        if (hours.isEmpty()) continue
        var start = hours.first()
        var end = start + 1
        for (h in hours.drop(1)) {
            if (h == end) {
                end = h + 1
            } else {
                out.add(PaperAvailWindow(day, "%02d:00".format(start), "%02d:00".format(end)))
                start = h
                end = h + 1
            }
        }
        out.add(PaperAvailWindow(day, "%02d:00".format(start), "%02d:00".format(end)))
    }
    return out
}

/** Exercises, end-of-term and availability sheet entry (061 US5). */
@Composable
internal fun PaperExtrasScreen(api: PaperApi, sheetId: String, modifier: Modifier, onBack: () -> Unit) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val digits = LocalMbDigits.current
    val calls = rememberCalls()
    var entry by remember { mutableStateOf<PaperExtrasEntry?>(null) }
    var at by rememberSaveable { mutableIntStateOf(0) }
    var keep by rememberSaveable { mutableStateOf(false) }
    var saved by rememberSaveable { mutableStateOf(false) }
    val batch = rememberSaveable { UUID.randomUUID().toString() }

    val handedIn = remember { mutableStateMapOf<String, Set<String>>() }
    var newTitle by rememberSaveable { mutableStateOf("") }
    var newSubject by rememberSaveable { mutableStateOf("") }
    var newDue by rememberSaveable { mutableStateOf("") }
    val termRows = remember { mutableStateMapOf<String, PaperTermRowInput>() }
    val availSlots = remember { mutableStateMapOf<Pair<Int, Int>, Boolean>() }

    LaunchedEffect(api, sheetId) {
        calls.run {
            val loaded = api.extras(sheetId)
            loaded.windows.forEach { w ->
                val startH = w.start.take(2).toIntOrNull() ?: return@forEach
                val endH = w.end.take(2).toIntOrNull() ?: return@forEach
                for (h in startH until endH) availSlots[w.weekday to h] = true
            }
            entry = loaded
        }
    }

    val loaded = entry
    val open = loaded != null && !saved && loaded.sheet.state != "entered"
    val kind = loaded?.sheet?.kind.orEmpty()

    Page(
        loaded?.sheet?.name ?: stringResource(R.string.paper_title), onBack, modifier,
        foot = if (!open) null else {
            {
                MbButton(
                    stringResource(R.string.paper_save),
                    {
                        calls.run {
                            when (kind) {
                                "exercises" -> {
                                    val newEx = if (newTitle.isNotBlank() && newSubject.isNotBlank() && newDue.isNotBlank()) {
                                        listOf(PaperNewExercise(newTitle, newSubject, newDue))
                                    } else {
                                        emptyList()
                                    }
                                    api.saveExercises(sheetId, batch, keep, handedIn.toMap(), newEx)
                                }
                                "term" -> api.saveTerm(sheetId, batch, keep, termRows.toMap())
                                "availability" -> {
                                    val chosen = availSlots.filterValues { it }.keys
                                    api.saveAvailability(sheetId, batch, keep, slotsToWindows(chosen))
                                }
                            }
                            saved = true
                        }
                    },
                    Modifier.fillMaxWidth(), size = MbButtonSize.Wide, icon = R.drawable.ic_check, loading = calls.busy,
                )
            }
        },
    ) {
        calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
        if (loaded == null) return@Page
        BasicText(
            stringResource(R.string.paper_sheet) + " ${sheetNumber(loaded.sheet.number)} · ${loaded.sheet.teacher}",
            style = type.caption.copy(color = colors.fg2),
        )
        if (saved) MbBanner(MbBannerKind.Success, stringResource(R.string.paper_notice_saved))
        if (!open) return@Page

        when (kind) {
            "exercises" -> {
                loaded.pupils.forEach { pupil ->
                    val already = pupil.handedIn.toSet()
                    val picked = handedIn[pupil.id].orEmpty()
                    MbListCard {
                        Column(Modifier.padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                            BasicText(pupil.name, style = type.bodyStrong.copy(color = colors.fg))
                            loaded.exercises.forEach { ex ->
                                val done = ex.id in already
                                MbCheckbox(
                                    done || ex.id in picked,
                                    { on ->
                                        if (!done) {
                                            handedIn[pupil.id] = if (on) picked + ex.id else picked - ex.id
                                        }
                                    },
                                    "${ex.title} · ${ex.due}",
                                )
                            }
                        }
                    }
                }
                MbListCard {
                    Column(Modifier.padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                        BasicText(stringResource(R.string.paper_exercises_new), style = type.bodyStrong.copy(color = colors.fg))
                        MbTextField(newTitle, { newTitle = it }, stringResource(R.string.paper_exercises_title))
                        MbTextField(newSubject, { newSubject = it }, stringResource(R.string.paper_exercises_subject))
                        MbTextField(newDue, { newDue = it }, stringResource(R.string.paper_exercises_due))
                    }
                }
            }
            "term" -> if (loaded.pupils.isNotEmpty()) {
                val index = at.coerceIn(0, loaded.pupils.lastIndex)
                val pupil = loaded.pupils[index]
                val row = termRows[pupil.id] ?: PaperTermRowInput()
                val labels = loaded.labels
                val pWell = loaded.groupPrefixes.getOrElse(0) { stringResource(R.string.paper_term_group_well) }
                val pImprove = loaded.groupPrefixes.getOrElse(1) { stringResource(R.string.paper_term_group_improve) }
                val pHome = loaded.groupPrefixes.getOrElse(2) { stringResource(R.string.paper_term_group_home) }
                BasicText(
                    stringResource(R.string.paper_pupil_of, digits.format("${index + 1}"), digits.format("${loaded.pupils.size}")),
                    style = type.caption.copy(color = colors.fg2),
                )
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
                        MbTextField(row.goalNew, { termRows[pupil.id] = row.copy(goalNew = it) }, stringResource(R.string.paper_term_goal_new))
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
                    MbButton(stringResource(R.string.paper_next_pupil), { at = index + 1 }, Modifier.weight(1f), MbButtonVariant.Secondary, enabled = index < loaded.pupils.lastIndex)
                }
            }
            "availability" -> {
                BasicText(stringResource(R.string.paper_availability_hint), style = type.caption.copy(color = colors.fg2))
                loaded.days.forEach { day ->
                    MbListCard {
                        Column(Modifier.padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                            BasicText(day.label, style = type.bodyStrong.copy(color = colors.fg))
                            loaded.hours.chunked(4).forEach { chunk ->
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
        MbCheckbox(keep, { keep = it }, stringResource(R.string.paper_keep_open))
    }
}

/** Settings screen for the school's nine end-of-term choices (061 FR-028). */
@Composable
internal fun PaperChoicesScreen(api: PaperApi, modifier: Modifier, onBack: () -> Unit) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val calls = rememberCalls()
    val labels = remember { mutableStateMapOf<Int, String>() }
    var saved by rememberSaveable { mutableStateOf(false) }

    LaunchedEffect(api) {
        calls.run {
            api.choices().forEachIndexed { i, lb -> labels[i] = lb }
        }
    }

    Page(
        stringResource(R.string.paper_choices_title), onBack, modifier,
        foot = {
            MbButton(
                stringResource(R.string.paper_save),
                {
                    calls.run {
                        saved = false
                        api.setChoices((0 until 9).map { labels[it].orEmpty().trim() })
                        saved = true
                    }
                },
                Modifier.fillMaxWidth(), size = MbButtonSize.Wide, icon = R.drawable.ic_check, loading = calls.busy,
            )
        },
    ) {
        calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
        if (saved) MbBanner(MbBannerKind.Success, stringResource(R.string.paper_choices_saved))
        BasicText(stringResource(R.string.paper_choices_hint), style = type.caption.copy(color = colors.fg2))
        val groups = listOf(
            stringResource(R.string.paper_term_group_well) to 0..2,
            stringResource(R.string.paper_term_group_improve) to 3..5,
            stringResource(R.string.paper_term_group_home) to 6..8,
        )
        groups.forEach { (heading, range) ->
            MbListCard {
                Column(Modifier.padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    BasicText(heading, style = type.bodyStrong.copy(color = colors.fg))
                    range.forEach { i ->
                        MbTextField(labels[i].orEmpty(), { labels[i] = it }, heading)
                    }
                }
            }
        }
    }
}
