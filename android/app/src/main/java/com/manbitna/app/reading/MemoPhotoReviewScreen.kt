package com.manbitna.app.reading

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.PaperApi
import com.manbitna.app.api.PaperChoice
import com.manbitna.app.api.PaperMemo
import com.manbitna.app.api.PaperMemoPupil
import com.manbitna.app.api.PaperMemoRow
import com.manbitna.app.paper.rememberCalls
import com.manbitna.app.paper.sheetNumber
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.util.UUID

/**
 * Recitation and start sheet photo review (060 Slice 2 — US3 part 1, p_read_rec, p_read_start).
 * Only crossed circles prefill answers; handwritten cells are displayed as crops beside empty fields (FR-008).
 */
@Composable
fun MemoPhotoReviewScreen(
    api: PaperApi,
    memo: PaperMemo,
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
    val isStart = memo.sheet.kind == "start"
    val batch = rememberSaveable(memo.sheet.id) { UUID.randomUUID().toString() }
    var keepOpen by rememberSaveable(memo.sheet.id) { mutableStateOf(false) }
    var at by rememberSaveable(memo.sheet.id) { mutableIntStateOf(0) }
    val expandedClear = remember { mutableStateMapOf<String, Boolean>() }

    val owedMap = remember(memo.pupils) {
        memo.pupils.mapNotNull { p -> p.owed?.let { p.id to it } }.toMap()
    }
    val pupilIndexById = remember(memo.pupils) {
        memo.pupils.mapIndexed { idx, p -> p.id to idx }.toMap()
    }
    val rows = remember(memo.sheet.id) {
        mutableStateMapOf<String, PaperMemoRow>().apply {
            val prefill = ReadingRules.buildMemoPrefill(reading, owedMap, isStart)
            memo.pupils.forEach { p ->
                val f = prefill[p.id].orEmpty()
                put(
                    p.id,
                    if (isStart) {
                        // Handwritten size/surah/verse stay empty (FR-008).
                        PaperMemoRow(unit = f["unit"] ?: p.unit.orEmpty())
                    } else {
                        PaperMemoRow(
                            done = f["done"].orEmpty(),
                            new = f["new"].orEmpty(),
                            review = f["review"].orEmpty(),
                            repeat = f["repeat"].orEmpty(),
                        )
                    },
                )
            }
        }
    }

    val unresolved = ReadingRules.unresolvedMemoAnswers(reading)
    val pageSize = memo.pageSize.coerceAtLeast(1)

    fun cropFor(pupilId: String, colKey: String): ImageCrop? {
        val globalIdx = pupilIndexById[pupilId] ?: return null
        val pageNo = (globalIdx / pageSize) + 1
        val localRow = globalIdx % pageSize
        return reading.pages[pageNo]?.handwritingCrops?.get("$localRow:$colKey")
    }

    val labelAll = stringResource(R.string.paper_col_all)
    val labelHalf = stringResource(R.string.paper_col_half)

    fun optionsFor(field: String): List<PaperChoice> = when (field) {
        "owed" -> listOf(
            PaperChoice("all", labelAll),
            PaperChoice("half", labelHalf),
        )
        "new_grade", "review_grade" -> memo.words
        "next_repeat" -> listOf("5", "10", "20").map { PaperChoice(it, digits.format(it)) }
        "unit" -> memo.units
        else -> emptyList()
    }

    fun applyChoice(pageNumber: Int, answer: AnswerReading, value: String) {
        onUpdateReading(ReadingRules.settleMemoAnswer(reading, pageNumber, answer.row, answer.field, value))
        val studentId = answer.studentId ?: return
        val current = rows[studentId] ?: PaperMemoRow()
        rows[studentId] = when (answer.field) {
            "owed" -> owedMap[studentId]?.let { asked -> current.copy(done = (if (value == "all") asked else asked / 2).toString()) } ?: current
            "new_grade" -> current.copy(new = value)
            "review_grade" -> current.copy(review = value)
            "next_repeat" -> current.copy(repeat = value)
            "unit" -> current.copy(unit = value)
            else -> current
        }
    }

    val canSave = unresolved.isEmpty() && memo.note == null && memo.sheet.state != "entered"

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(title = memo.sheet.name, onBack = onBack)
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
            Row(horizontalArrangement = Arrangement.spacedBy(space.s1), verticalAlignment = Alignment.CenterVertically) {
                Icon(painterResource(R.drawable.ic_file_text), contentDescription = null, tint = colors.fg2, modifier = Modifier.size(16.dp))
                BasicText(
                    "${stringResource(R.string.paper_sheet)} ${sheetNumber(memo.sheet.number)} · ${memo.sheet.teacher}",
                    style = type.caption.copy(color = colors.fg2),
                )
            }
            memo.note?.let { MbBanner(MbBannerKind.Info, it) }

            // Doubtful circle groups always come first and block save until settled (FR-012, FR-013).
            if (unresolved.isNotEmpty()) {
                MbListCard {
                    Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                            Icon(painterResource(R.drawable.ic_circle_help), contentDescription = null, tint = colors.late, modifier = Modifier.size(20.dp))
                            BasicText(
                                digits.format(stringResource(R.string.paper_photo_to_confirm_count, unresolved.size)),
                                style = type.bodyStrong.copy(color = colors.fg),
                            )
                        }
                        unresolved.forEach { (pageNo, ans) ->
                            val pupilName = memo.pupils.firstOrNull { it.id == ans.studentId }?.name
                                ?: digits.format((ans.row + 1).toString())
                            val fieldLabel = memoFieldLabel(ans.field)
                            val opts = optionsFor(ans.field)
                            Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                                    BasicText("$pupilName · $fieldLabel", style = type.bodyStrong.copy(color = colors.fg), maxLines = 2, overflow = TextOverflow.Ellipsis)
                                    BasicText(
                                        stringResource(
                                            when (ans.doubtReason) {
                                                DoubtReason.Multiple -> R.string.paper_photo_reason_double
                                                DoubtReason.MultipleUnderlined -> R.string.paper_photo_reason_double_underlined
                                                DoubtReason.Faint -> R.string.paper_photo_reason_faint
                                                DoubtReason.Unread, null -> R.string.paper_photo_reason_unread
                                            },
                                        ),
                                        style = type.caption.copy(color = colors.late),
                                    )
                                }
                                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s1)) {
                                    opts.take(4).forEachIndexed { idx, opt ->
                                        val selected = ans.confirmed && ans.settledValue == opt.value
                                        val suggested = !ans.confirmed && ans.proposedValue == opt.value
                                        val crop = ans.circleCrops.getOrNull(idx)
                                        val shape = RoundedCornerShape(space.radiusControl)
                                        Column(
                                            Modifier
                                                .weight(1f)
                                                .defaultMinSize(minHeight = 48.dp)
                                                .clip(shape)
                                                .background(if (selected) colors.main else colors.bg)
                                                .border(if (suggested) 2.dp else 1.dp, if (selected || suggested) colors.main else colors.line, shape)
                                                .clickable(role = Role.RadioButton) { applyChoice(pageNo, ans, opt.value) }
                                                .padding(space.s1),
                                            horizontalAlignment = Alignment.CenterHorizontally,
                                            verticalArrangement = Arrangement.spacedBy(space.s1),
                                        ) {
                                            if (crop != null) {
                                                val bmp = remember(crop) { crop.toImageBitmap() }
                                                Image(bmp, null, contentScale = ContentScale.Crop, modifier = Modifier.size(28.dp).clip(RoundedCornerShape(6.dp)))
                                            }
                                            BasicText(
                                                opt.label,
                                                style = type.caption.copy(color = if (selected) colors.onMain else colors.fg),
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if (isStart && memo.pupils.isNotEmpty()) {
                val index = at.coerceIn(0, memo.pupils.lastIndex)
                val pupil = memo.pupils[index]
                val row = rows[pupil.id] ?: PaperMemoRow()
                val none = MbOption("", stringResource(R.string.action_choose))
                BasicText(
                    stringResource(R.string.paper_pupil_of, digits.format("${index + 1}"), digits.format("${memo.pupils.size}")),
                    style = type.caption.copy(color = colors.fg2),
                )
                MbListCard {
                    Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                        BasicText(pupil.name, style = type.bodyStrong.copy(color = colors.fg))
                        MbSelect(
                            listOf(none) + memo.units.map { MbOption(it.value, it.label) },
                            row.unit,
                            { rows[pupil.id] = row.copy(unit = it) },
                            stringResource(R.string.progress_unit),
                        )
                        HandwritingCropBox(cropFor(pupil.id, "unit_size"), stringResource(R.string.progress_unit_size))
                        if (row.unit == "verses" || cropFor(pupil.id, "unit_size") != null) {
                            MbTextField(row.size, { rows[pupil.id] = row.copy(size = it) }, stringResource(R.string.progress_unit_size))
                        }
                        HandwritingCropBox(cropFor(pupil.id, "start_surah"), stringResource(R.string.progress_surah))
                        MbSelect(
                            listOf(none) + memo.surahs.map { MbOption(it.value, it.label) },
                            row.surah,
                            { rows[pupil.id] = row.copy(surah = it) },
                            stringResource(R.string.progress_surah),
                        )
                        HandwritingCropBox(cropFor(pupil.id, "start_verse"), stringResource(R.string.paper_col_verse))
                        MbTextField(row.verse, { rows[pupil.id] = row.copy(verse = it) }, stringResource(R.string.paper_col_verse))
                    }
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                    MbButton(stringResource(R.string.paper_previous_pupil), { at = index - 1 }, Modifier.weight(1f), MbButtonVariant.Secondary, enabled = index > 0)
                    MbButton(stringResource(R.string.paper_next_pupil), { at = index + 1 }, Modifier.weight(2f), MbButtonVariant.Secondary, enabled = index < memo.pupils.lastIndex)
                }
            } else if (!isStart) {
                val handwrittenPupils = memo.pupils.mapNotNull { p -> cropFor(p.id, "other_passage")?.let { p to it } }
                if (handwrittenPupils.isNotEmpty()) {
                    MbListCard {
                        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                            Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                                Icon(painterResource(R.drawable.ic_pencil), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(20.dp))
                                BasicText(
                                    digits.format(stringResource(R.string.paper_photo_handwriting_count, handwrittenPupils.size)),
                                    style = type.bodyStrong.copy(color = colors.fg),
                                )
                            }
                            handwrittenPupils.forEach { (pupil, crop) ->
                                Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                                    BasicText(pupil.name, style = type.bodyStrong.copy(color = colors.fg))
                                    HandwritingCropBox(crop, stringResource(R.string.paper_photo_handwriting_other))
                                }
                            }
                        }
                    }
                }
                MbListCard {
                    Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                            Icon(painterResource(R.drawable.ic_circle_check), contentDescription = null, tint = colors.present, modifier = Modifier.size(20.dp))
                            BasicText(
                                digits.format(stringResource(R.string.paper_photo_clear_count, memo.pupils.size)),
                                style = type.bodyStrong.copy(color = colors.fg),
                            )
                        }
                        memo.pupils.forEach { pupil ->
                            val row = rows[pupil.id] ?: PaperMemoRow()
                            val expanded = expandedClear[pupil.id] == true
                            Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                                Row(
                                    Modifier.fillMaxWidth().defaultMinSize(minHeight = 44.dp).clickable { expandedClear[pupil.id] = !expanded },
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    BasicText(pupil.name, Modifier.weight(1f), style = type.bodyStrong.copy(color = colors.fg))
                                    val summary = recitationSummary(memo, row, digits)
                                    if (summary.isNotEmpty()) MbStatusChip(MbStatusKind.Present, summary)
                                    Icon(
                                        painterResource(if (expanded) R.drawable.ic_chevron_up else R.drawable.ic_chevron_down),
                                        contentDescription = null,
                                        tint = colors.fg2,
                                        modifier = Modifier.size(18.dp),
                                    )
                                }
                                if (expanded && pupil.open) {
                                    val none = MbOption("", stringResource(R.string.action_choose))
                                    val wordOpts = listOf(none) + memo.words.map { MbOption(it.value, it.label) }
                                    pupil.owed?.let {
                                        MbTextField(row.done, { rows[pupil.id] = row.copy(done = it) }, stringResource(R.string.paper_done_count), help = digits.format("/ $it"))
                                    }
                                    pupil.new?.let {
                                        MbSelect(wordOpts, row.new, { w -> rows[pupil.id] = row.copy(new = w) }, "${stringResource(R.string.progress_kind_new)}: $it")
                                    }
                                    pupil.review?.let {
                                        MbSelect(wordOpts, row.review, { w -> rows[pupil.id] = row.copy(review = w) }, "${stringResource(R.string.paper_col_review)}: $it")
                                    }
                                    MbTextField(row.repeat, { rows[pupil.id] = row.copy(repeat = it) }, stringResource(R.string.paper_col_next))
                                }
                            }
                        }
                    }
                }
                MbCheckbox(keepOpen, { keepOpen = it }, stringResource(R.string.paper_keep_open))
            }
        }
        Box(Modifier.fillMaxWidth().background(colors.raised).padding(space.s3)) {
            val label = if (unresolved.isNotEmpty()) {
                digits.format(pluralStringResource(R.plurals.paper_photo_remaining_pupils, unresolved.size, unresolved.size))
            } else {
                stringResource(R.string.paper_save)
            }
            MbButton(
                label,
                {
                    calls.run {
                        api.saveMemo(memo.sheet.id, batch, keepOpen = keepOpen, start = isStart, rows = rows.toMap(), fromPhoto = true)
                        onSaved()
                    }
                },
                Modifier.fillMaxWidth(),
                size = MbButtonSize.Wide,
                icon = if (canSave) R.drawable.ic_check else null,
                enabled = canSave,
                loading = calls.busy,
            )
        }
    }
}

@Composable
private fun HandwritingCropBox(crop: ImageCrop?, label: String) {
    if (crop == null) return
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val bitmap = remember(crop) { crop.toImageBitmap() }
    Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
        BasicText(label, style = type.caption.copy(color = colors.fg2))
        Box(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 44.dp, max = 96.dp)
                .clip(RoundedCornerShape(space.radiusControl))
                .background(colors.bg)
                .border(1.dp, colors.line, RoundedCornerShape(space.radiusControl))
                .padding(space.s1),
            contentAlignment = Alignment.Center,
        ) {
            Image(bitmap, contentDescription = label, contentScale = ContentScale.Fit, modifier = Modifier.fillMaxWidth())
        }
    }
}

@Composable
private fun memoFieldLabel(field: String): String = stringResource(
    when (field) {
        "owed" -> R.string.paper_col_owed
        "new_grade" -> R.string.progress_kind_new
        "review_grade" -> R.string.paper_col_review
        "next_repeat" -> R.string.paper_col_next
        "unit" -> R.string.progress_unit
        else -> R.string.paper_sheet
    },
)

private fun recitationSummary(memo: PaperMemo, row: PaperMemoRow, digits: com.manbitna.app.ui.MbDigits): String {
    val wordLabels = memo.words.associate { it.value to it.label }
    return listOfNotNull(
        row.new.takeIf { it.isNotEmpty() }?.let { wordLabels[it] ?: it },
        row.review.takeIf { it.isNotEmpty() }?.let { wordLabels[it] ?: it },
        row.repeat.takeIf { it.isNotEmpty() }?.let { digits.format(it) },
    ).joinToString(" · ")
}
