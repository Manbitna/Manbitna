package com.manbitna.app.reading

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.PaperApi
import com.manbitna.app.api.PaperEntry
import com.manbitna.app.api.PaperReview
import com.manbitna.app.paper.rememberCalls
import com.manbitna.app.paper.sheetNumber
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbAttendanceMark
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.attendanceWords
import com.manbitna.app.ui.components.markColor
import com.manbitna.app.ui.components.markIcon
import com.manbitna.app.ui.components.statusKind
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.util.UUID

/** Converts an in-memory grayscale crop to a Compose bitmap without touching disk (FR-021, FR-022). */
internal fun ImageCrop.toImageBitmap(): ImageBitmap {
    val total = width * height
    val argb = IntArray(total) { idx ->
        val v = pixels[idx].toInt() and 0xFF
        (0xFF shl 24) or (v shl 16) or (v shl 8) or v
    }
    return Bitmap.createBitmap(argb, width, height, Bitmap.Config.ARGB_8888).asImageBitmap()
}

private val REVIEW_MARKS = listOf(
    MbAttendanceMark.Present,
    MbAttendanceMark.Absent,
    MbAttendanceMark.Late,
    MbAttendanceMark.Excused,
)

private val CROP_INDEX_BY_CODE = mapOf("absent" to 0, "late" to 1, "excused" to 2)

@Composable
private fun doubtReasonText(reason: DoubtReason?): String = stringResource(
    when (reason) {
        DoubtReason.Multiple -> R.string.paper_photo_reason_double
        DoubtReason.MultipleUnderlined -> R.string.paper_photo_reason_double_underlined
        DoubtReason.Faint -> R.string.paper_photo_reason_faint
        DoubtReason.Unread, null -> R.string.paper_photo_reason_unread
    },
)

/**
 * Attendance photo review screen (060 Slice 1 — US2, FR-011..FR-017):
 * - Folded/unread rows first with re-scan option that preserves settled answers.
 * - Doubtful rows expanded with paper circle crops and tappable reason opening the 3-row zoom strip.
 * - Roster drift: departed pupils omitted; joined pupils surfaced for manual selection.
 * - Clear rows collapsed by default (absent -> late -> excused -> present), expandable to override.
 * - Footer blocked until every pupil for the selected open day is settled; submits via 061 review modal
 *   with `fromPhoto = true`.
 */
@Composable
fun AttendancePhotoReviewScreen(
    api: PaperApi,
    entry: PaperEntry,
    reading: SheetReading,
    onUpdateReading: (SheetReading) -> Unit,
    onRescanUnread: (() -> Unit)?,
    onSaved: (PaperReview) -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val words = attendanceWords()
    val calls = rememberCalls()

    val pupilNames = remember(entry.students) { entry.students.associate { it.id to it.name } }
    var pickedDayIndex by rememberSaveable(entry.sheet.id) {
        mutableIntStateOf(ReadingRules.pickInitialDayIndex(entry.sessions, reading))
    }
    var sentDays by remember { mutableStateOf<Set<Int>>(emptySet()) }
    val joinedMarks = remember { mutableStateMapOf<String, String>() }
    val expandedClearKeys = remember { mutableStateMapOf<String, Boolean>() }
    var zoomTarget by remember { mutableStateOf<DayReviewRow?>(null) }
    var zoomPick by remember { mutableStateOf<String?>(null) }
    var review by remember { mutableStateOf<PaperReview?>(null) }
    var taken by remember { mutableStateOf(false) }
    var batch by rememberSaveable(entry.sheet.id) { mutableStateOf(UUID.randomUUID().toString()) }

    val dayModel = ReadingRules.buildDayReview(entry, reading, pickedDayIndex, joinedMarks)
    val session = dayModel?.session
    val isSent = session?.state == "sent" || pickedDayIndex in sentDays
    val isOpen = session?.state == "open" && !isSent
    val exceptionMarks = if (isOpen) {
        ReadingRules.exceptionMarksForDay(entry, reading, pickedDayIndex, joinedMarks)
    } else {
        emptyMap()
    }

    fun pupilLabel(row: DayReviewRow): String =
        row.answer.studentId?.let { pupilNames[it] } ?: digits.format((row.answer.row + 1).toString())

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(title = entry.sheet.name, onBack = onBack)
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            calls.problem?.let { MbBanner(MbBannerKind.Error, it) }

            Row(horizontalArrangement = Arrangement.spacedBy(space.s1), verticalAlignment = Alignment.CenterVertically) {
                Icon(painterResource(R.drawable.ic_file_text), contentDescription = null, tint = colors.fg2, modifier = Modifier.size(16.dp))
                val subtitle = listOfNotNull(
                    "${stringResource(R.string.paper_sheet)} ${sheetNumber(entry.sheet.number)}",
                    entry.sheet.teacher.takeIf { it.isNotBlank() },
                    session?.day,
                ).joinToString(" · ")
                BasicText(subtitle, style = type.caption.copy(color = colors.fg2))
            }

            if (entry.sessions.isNotEmpty()) {
                Row(
                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(space.s1),
                ) {
                    entry.sessions.forEachIndexed { idx, s ->
                        val active = idx == pickedDayIndex
                        val done = s.state == "sent" || idx in sentDays
                        Row(
                            Modifier
                                .clip(RoundedCornerShape(space.radiusControl))
                                .background(if (active) colors.mainTint else colors.bg)
                                .clickable {
                                    pickedDayIndex = idx
                                    joinedMarks.clear()
                                    expandedClearKeys.clear()
                                    zoomTarget = null
                                    batch = UUID.randomUUID().toString()
                                }
                                .alpha(if (s.state == "upcoming" || s.state == "cancelled") 0.5f else 1f)
                                .padding(horizontal = space.s2, vertical = space.s3),
                            horizontalArrangement = Arrangement.spacedBy(space.s1),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            BasicText(s.day, style = type.caption.copy(color = if (active) colors.mainText else colors.fg2))
                            if (done) {
                                Icon(painterResource(R.drawable.ic_check), contentDescription = null, tint = colors.fg2, modifier = Modifier.size(14.dp))
                            }
                        }
                    }
                }
            }

            when {
                isSent -> MbBanner(MbBannerKind.Success, stringResource(R.string.paper_day_sent))
                session?.state == "cancelled" -> MbBanner(MbBannerKind.Info, stringResource(R.string.paper_error_cancelled))
                session?.state == "upcoming" -> MbBanner(MbBannerKind.Info, stringResource(R.string.paper_error_upcoming))
                isOpen && dayModel != null -> {
                    if (!dayModel.takenProposed) {
                        MbBanner(MbBannerKind.Warning, stringResource(R.string.paper_taken))
                    }

                    // Card 1: Unread / Folded pupils (p_fold, FR-017)
                    if (dayModel.unread.isNotEmpty()) {
                        MbListCard {
                            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                                Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                                    Icon(painterResource(R.drawable.ic_triangle_alert), contentDescription = null, tint = colors.late, modifier = Modifier.size(20.dp))
                                    BasicText(
                                        digits.format(stringResource(R.string.paper_photo_unread_count, dayModel.unread.size)),
                                        style = type.bodyStrong.copy(color = colors.fg),
                                    )
                                }
                                BasicText(stringResource(R.string.paper_photo_fold_note), style = type.body.copy(color = colors.fg2))
                                dayModel.unread.forEach { row ->
                                    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                                        Row(
                                            Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            BasicText(pupilLabel(row), style = type.bodyStrong.copy(color = colors.fg), maxLines = 2, overflow = TextOverflow.Ellipsis)
                                            BasicText(stringResource(R.string.paper_photo_reason_unread), style = type.caption.copy(color = colors.late))
                                        }
                                        ChoiceStrip(
                                            selectedCode = row.answer.settledValue.takeIf { row.answer.confirmed },
                                            suggestedCode = null,
                                            circleCrops = emptyList(),
                                            onSelect = { code ->
                                                onUpdateReading(ReadingRules.settleAnswer(reading, row.pageNumber, row.answer.row, pickedDayIndex, code))
                                            },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    // Card 2: Doubtful pupils open first with paper circle crops (p_read, FR-012..FR-015)
                    if (dayModel.doubtful.isNotEmpty()) {
                        MbListCard {
                            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                                Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                                    Icon(painterResource(R.drawable.ic_circle_help), contentDescription = null, tint = colors.late, modifier = Modifier.size(20.dp))
                                    BasicText(
                                        digits.format(stringResource(R.string.paper_photo_to_confirm_count, dayModel.doubtful.size)),
                                        style = type.bodyStrong.copy(color = colors.fg),
                                    )
                                }
                                dayModel.doubtful.forEach { row ->
                                    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                                        Row(
                                            Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            BasicText(
                                                pupilLabel(row),
                                                Modifier.weight(1f),
                                                style = type.bodyStrong.copy(color = colors.fg),
                                                maxLines = 2,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Row(
                                                Modifier
                                                    .clip(RoundedCornerShape(space.radiusControl))
                                                    .clickable {
                                                        zoomTarget = row
                                                        zoomPick = row.answer.settledValue ?: row.answer.proposedValue
                                                    }
                                                    .padding(horizontal = space.s2, vertical = space.s1),
                                                horizontalArrangement = Arrangement.spacedBy(space.s1),
                                                verticalAlignment = Alignment.CenterVertically,
                                            ) {
                                                BasicText(doubtReasonText(row.answer.doubtReason), style = type.caption.copy(color = colors.mainText))
                                                Icon(painterResource(R.drawable.ic_image), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(16.dp))
                                            }
                                        }
                                        ChoiceStrip(
                                            selectedCode = row.answer.settledValue.takeIf { row.answer.confirmed },
                                            suggestedCode = row.answer.proposedValue.takeIf { !row.answer.confirmed },
                                            circleCrops = row.answer.circleCrops,
                                            onSelect = { code ->
                                                onUpdateReading(ReadingRules.settleAnswer(reading, row.pageNumber, row.answer.row, pickedDayIndex, code))
                                            },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    // Card 3: Roster drift — pupils joined after printing
                    if (dayModel.joined.isNotEmpty()) {
                        MbListCard {
                            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                                Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                                    Icon(painterResource(R.drawable.ic_circle_help), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(20.dp))
                                    BasicText(stringResource(R.string.paper_photo_joined_pupils), style = type.bodyStrong.copy(color = colors.fg))
                                }
                                dayModel.joined.forEach { pupil ->
                                    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                                        BasicText(pupil.name, style = type.bodyStrong.copy(color = colors.fg))
                                        ChoiceStrip(
                                            selectedCode = joinedMarks[pupil.id],
                                            suggestedCode = null,
                                            circleCrops = emptyList(),
                                            onSelect = { code -> joinedMarks[pupil.id] = code },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    // Card 4: Clear pupils collapsed by default, ordered absent -> late -> excused -> present (US2.3, US2.4)
                    if (dayModel.clear.isNotEmpty()) {
                        MbListCard {
                            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                                Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                                    Icon(painterResource(R.drawable.ic_circle_check), contentDescription = null, tint = colors.present, modifier = Modifier.size(20.dp))
                                    BasicText(
                                        digits.format(stringResource(R.string.paper_photo_clear_count, dayModel.clear.size)),
                                        style = type.bodyStrong.copy(color = colors.fg),
                                    )
                                }
                                dayModel.clear.forEach { row ->
                                    val key = "${row.pageNumber}:${row.answer.row}:${row.answer.day}"
                                    val expanded = expandedClearKeys[key] == true
                                    val currentCode = row.answer.settledValue ?: row.answer.proposedValue
                                    val currentMark = MbAttendanceMark.fromCode(currentCode)
                                    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                                        Row(
                                            Modifier
                                                .fillMaxWidth()
                                                .defaultMinSize(minHeight = 44.dp)
                                                .clickable { expandedClearKeys[key] = !expanded }
                                                .padding(vertical = space.s1),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            BasicText(
                                                pupilLabel(row),
                                                Modifier.weight(1f),
                                                style = type.bodyStrong.copy(color = colors.fg),
                                                maxLines = 2,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                                                MbStatusChip(currentMark.statusKind(), words.labelOf(currentMark), icon = markIcon(currentMark))
                                                Icon(
                                                    painterResource(if (expanded) R.drawable.ic_chevron_up else R.drawable.ic_chevron_down),
                                                    contentDescription = null,
                                                    tint = colors.fg2,
                                                    modifier = Modifier.size(18.dp),
                                                )
                                            }
                                        }
                                        if (expanded) {
                                            ChoiceStrip(
                                                selectedCode = currentCode,
                                                suggestedCode = null,
                                                circleCrops = row.answer.circleCrops,
                                                onSelect = { code ->
                                                    onUpdateReading(ReadingRules.settleAnswer(reading, row.pageNumber, row.answer.row, pickedDayIndex, code))
                                                },
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if (isOpen && dayModel != null && session != null) {
            Box(Modifier.fillMaxWidth().background(colors.raised).padding(space.s3)) {
                val ready = dayModel.remaining == 0
                val sendLabel = if (ready) {
                    stringResource(R.string.paper_review_send)
                } else {
                    digits.format(pluralStringResource(R.plurals.paper_photo_remaining_pupils, dayModel.remaining, dayModel.remaining))
                }
                val startReview = {
                    calls.run {
                        taken = false
                        review = api.attendance(
                            entry.sheet.id, batch, session.id,
                            taken = true, preview = true, marks = exceptionMarks, fromPhoto = true,
                        )
                    }
                }
                if (dayModel.unread.isNotEmpty() && onRescanUnread != null) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbButton(
                            stringResource(R.string.paper_photo_rescan),
                            onRescanUnread,
                            Modifier.weight(1f),
                            MbButtonVariant.Secondary,
                            size = MbButtonSize.Wide,
                            icon = R.drawable.ic_camera,
                        )
                        MbButton(
                            sendLabel,
                            startReview,
                            Modifier.weight(1f),
                            size = MbButtonSize.Wide,
                            icon = if (ready) R.drawable.ic_clipboard_check else null,
                            enabled = ready,
                            loading = calls.busy,
                        )
                    }
                } else {
                    MbButton(
                        sendLabel,
                        startReview,
                        Modifier.fillMaxWidth(),
                        size = MbButtonSize.Wide,
                        icon = if (ready) R.drawable.ic_clipboard_check else null,
                        enabled = ready,
                        loading = calls.busy,
                    )
                }
            }
        }
    }

    // Zoom bottom sheet showing the 3-row strip (p_zoom, FR-015)
    zoomTarget?.let { target ->
        val title = listOfNotNull(pupilLabel(target), session?.day).joinToString(" · ")
        val pickedMark = MbAttendanceMark.fromCode(zoomPick)
        val confirmText = if (pickedMark != null) {
            stringResource(R.string.paper_photo_confirm_choice, words.labelOf(pickedMark))
        } else {
            stringResource(R.string.action_confirm)
        }
        MbBottomSheet(
            onDismiss = { zoomTarget = null },
            title = title,
            footer = {
                Row(Modifier.padding(space.s3), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                    MbButton(stringResource(R.string.action_close), { zoomTarget = null }, Modifier.weight(1f), MbButtonVariant.Secondary)
                    MbButton(
                        confirmText,
                        {
                            val chosen = zoomPick ?: return@MbButton
                            onUpdateReading(ReadingRules.settleAnswer(reading, target.pageNumber, target.answer.row, pickedDayIndex, chosen))
                            zoomTarget = null
                        },
                        Modifier.weight(1f),
                        icon = R.drawable.ic_check,
                        enabled = zoomPick != null,
                    )
                }
            },
        ) {
            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                val strip = target.answer.rowContextCrop
                if (strip != null) {
                    val bitmap = remember(strip) { strip.toImageBitmap() }
                    Box(
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = 96.dp, max = 160.dp)
                            .clip(RoundedCornerShape(space.radiusControl))
                            .background(colors.bg)
                            .border(1.dp, colors.line, RoundedCornerShape(space.radiusControl))
                            .padding(space.s2),
                        contentAlignment = Alignment.Center,
                    ) {
                        Image(
                            bitmap = bitmap,
                            contentDescription = title,
                            contentScale = ContentScale.Fit,
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                }
                BasicText(stringResource(R.string.paper_photo_zoom_underline_hint), style = type.caption.copy(color = colors.fg2))
                ChoiceStrip(
                    selectedCode = zoomPick,
                    suggestedCode = null,
                    circleCrops = emptyList(),
                    onSelect = { zoomPick = it },
                )
            }
        }
    }

    // 061 Review bottom sheet before committing the register (US2.10)
    review?.let { r ->
        MbBottomSheet(
            onDismiss = { review = null },
            title = stringResource(R.string.paper_review),
            footer = {
                Box(Modifier.padding(space.s3)) {
                    MbButton(
                        stringResource(R.string.paper_confirm),
                        {
                            val currentSession = session ?: return@MbButton
                            calls.run {
                                val saved = api.attendance(
                                    entry.sheet.id, batch, currentSession.id,
                                    taken = taken, preview = false, marks = exceptionMarks, fromPhoto = true,
                                )
                                sentDays = sentDays + pickedDayIndex
                                review = null
                                batch = UUID.randomUUID().toString()
                                val hasMoreOpen = entry.sessions.indices.any { idx ->
                                    idx !in sentDays && entry.sessions[idx].state == "open"
                                }
                                if (!hasMoreOpen) {
                                    onSaved(saved)
                                }
                            }
                        },
                        Modifier.fillMaxWidth(),
                        size = MbButtonSize.Wide,
                        enabled = taken && ReadingRules.canSendDay(entry, reading, pickedDayIndex, joinedMarks, takenConfirmed = taken),
                        loading = calls.busy,
                    )
                }
            },
        ) {
            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
                BasicText(
                    stringResource(R.string.paper_review_counts, digits.format(r.present.toString()), digits.format(r.exceptions.toString())),
                    style = type.bodyStrong.copy(color = colors.fg),
                )
                MbBanner(MbBannerKind.Info, stringResource(if (r.alerts) R.string.paper_review_alerts else R.string.paper_review_quiet))
                MbCheckbox(taken, { taken = it }, stringResource(R.string.paper_taken))
            }
        }
    }
}

@Composable
private fun ChoiceStrip(
    selectedCode: String?,
    suggestedCode: String?,
    circleCrops: List<ImageCrop>,
    onSelect: (String) -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val words = attendanceWords()
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s1)) {
        REVIEW_MARKS.forEach { mark ->
            val isSelected = selectedCode == mark.code
            val isSuggested = !isSelected && suggestedCode == mark.code
            val tint = colors.markColor(mark)
            val cropIdx = CROP_INDEX_BY_CODE[mark.code]
            val crop = cropIdx?.let { circleCrops.getOrNull(it) }
            val shape = RoundedCornerShape(space.radiusControl)
            Column(
                Modifier
                    .weight(1f)
                    .defaultMinSize(minHeight = 52.dp)
                    .clip(shape)
                    .background(if (isSelected) tint else colors.bg)
                    .border(
                        width = if (isSuggested) 2.dp else 1.dp,
                        color = if (isSelected || isSuggested) tint else colors.line,
                        shape = shape,
                    )
                    .clickable(role = Role.RadioButton) { onSelect(mark.code) }
                    .semantics { selected = isSelected }
                    .padding(horizontal = space.s1, vertical = space.s2),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(space.s1),
            ) {
                if (crop != null) {
                    val bitmap = remember(crop) { crop.toImageBitmap() }
                    Image(
                        bitmap = bitmap,
                        contentDescription = null,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.size(32.dp).clip(RoundedCornerShape(6.dp)),
                    )
                } else {
                    Icon(
                        painterResource(markIcon(mark)),
                        contentDescription = null,
                        tint = if (isSelected) colors.onMain else tint,
                        modifier = Modifier.size(18.dp),
                    )
                }
                BasicText(
                    words.labelOf(mark),
                    style = type.caption.copy(color = if (isSelected) colors.onMain else colors.fg),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
