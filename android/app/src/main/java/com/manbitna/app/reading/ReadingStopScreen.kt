package com.manbitna.app.reading

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/** Draws green corner-found markers where the paper lies (no alignment frame, FR-006). */
@Composable
fun CornerDotsOverlay(cornersNormalized: List<Point2D>, modifier: Modifier = Modifier) {
    val dotColor = LocalMbColors.current.present
    Canvas(modifier.fillMaxSize()) {
        cornersNormalized.forEach { pt ->
            val pos = Offset((pt.x * size.width).toFloat(), (pt.y * size.height).toFloat())
            drawCircle(color = dotColor, radius = 8.dp.toPx(), center = pos)
        }
    }
}

/** Shows which pages of a multi-page sheet are read and which is next (FR-009, p_pages). */
@Composable
fun MultiPageStrip(
    totalPages: Int,
    readPages: Set<Int>,
    pageSize: Int,
    duplicatePage: Int?,
    onManualPage: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val nextPage = (1..totalPages).firstOrNull { it !in readPages } ?: totalPages
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(space.s2)) {
        if (duplicatePage != null) {
            BasicText(
                stringResource(R.string.paper_photo_page_duplicate, digits.format(duplicatePage.toString()), digits.format(nextPage.toString())),
                style = type.caption.copy(color = colors.late),
            )
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
            (1..totalPages).forEach { p ->
                val done = p in readPages
                val from = (p - 1) * pageSize + 1
                val to = p * pageSize
                MbListCard(Modifier.weight(1f)) {
                    Column(Modifier.padding(space.s3), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                        Row(horizontalArrangement = Arrangement.spacedBy(space.s1), verticalAlignment = Alignment.CenterVertically) {
                            Icon(
                                painterResource(if (done) R.drawable.ic_circle_check else R.drawable.ic_camera),
                                contentDescription = null,
                                tint = if (done) colors.present else colors.mainText,
                                modifier = Modifier.size(16.dp),
                            )
                            BasicText(stringResource(R.string.paper_photo_page_title, digits.format(p.toString())), style = type.bodyStrong.copy(color = colors.fg))
                        }
                        BasicText(
                            stringResource(R.string.paper_photo_page_range, digits.format(from.toString()), digits.format(to.toString())),
                            style = type.caption.copy(color = colors.fg2),
                        )
                    }
                }
            }
        }
        if (nextPage !in readPages) {
            MbButton(
                stringResource(R.string.paper_photo_page_manual, digits.format(nextPage.toString())),
                { onManualPage(nextPage) }, Modifier.fillMaxWidth(), MbButtonVariant.Secondary, size = MbButtonSize.Wide, icon = R.drawable.ic_pencil,
            )
        }
    }
}

/** Result overlay over the camera once a sheet is read (p_done, US2 scenario 2). */
@Composable
fun ReadingDoneOverlay(
    sheetName: String,
    subtitle: String,
    absent: Int,
    late: Int,
    excused: Int,
    present: Int,
    toConfirm: Int,
    onAnother: () -> Unit,
    onReview: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    MbListCard(modifier.fillMaxWidth()) {
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                BasicText(sheetName, style = type.bodyStrong.copy(color = colors.fg))
                BasicText(subtitle, style = type.caption.copy(color = colors.fg2))
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                if (absent > 0) MbStatusChip(MbStatusKind.Absent, digits.format(stringResource(R.string.paper_photo_count_absent, absent)))
                if (late > 0) MbStatusChip(MbStatusKind.Late, digits.format(stringResource(R.string.paper_photo_count_late, late)))
                if (excused > 0) MbStatusChip(MbStatusKind.Neutral, digits.format(stringResource(R.string.paper_photo_count_excused, excused)))
                MbStatusChip(MbStatusKind.Present, digits.format(stringResource(R.string.paper_photo_count_present, present)))
                if (toConfirm > 0) MbStatusChip(MbStatusKind.Late, digits.format(stringResource(R.string.paper_photo_count_confirm, toConfirm)))
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                MbButton(stringResource(R.string.paper_photo_another_sheet), onAnother, Modifier.weight(1f), MbButtonVariant.Secondary)
                MbButton(stringResource(R.string.paper_photo_review), onReview, Modifier.weight(1f), icon = R.drawable.ic_clipboard_check)
            }
        }
    }
}

/** One stop message and one clear way on (FR-018: p_doubt, p_replaced, p_layout, p_slip, p_nocam). */
sealed interface StopKind {
    data class MostlyDoubtful(val clear: Int, val total: Int, val onRetry: () -> Unit, val onManual: () -> Unit) : StopKind
    data class Replaced(val newNumber: Int, val date: String, val onOpenReplacement: () -> Unit, val onClose: () -> Unit) : StopKind
    data class NewerLayout(val onUpdate: () -> Unit, val onManual: () -> Unit) : StopKind
    data class HandwrittenForm(val isSlip: Boolean, val teacher: String, val onOpenForm: () -> Unit, val onClose: () -> Unit) : StopKind
    data class CameraDenied(val onOpenSettings: () -> Unit, val onPaperSheets: () -> Unit) : StopKind
}

@Composable
fun ReadingStopCard(stop: StopKind, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    MbListCard(modifier.fillMaxWidth()) {
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            when (stop) {
                is StopKind.MostlyDoubtful -> {
                    Icon(painterResource(R.drawable.ic_circle_help), contentDescription = null, tint = colors.late, modifier = Modifier.size(24.dp))
                    BasicText(stringResource(R.string.paper_photo_mostly_doubtful_title), style = type.bodyStrong.copy(color = colors.fg))
                    BasicText(stringResource(R.string.paper_photo_mostly_doubtful_body), style = type.body.copy(color = colors.fg2))
                    val ratio = if (stop.total == 0) 0f else stop.clear.toFloat() / stop.total.toFloat()
                    Box(Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(4.dp)).background(colors.bg)) {
                        Box(Modifier.fillMaxWidth(ratio.coerceIn(0f, 1f)).height(8.dp).background(colors.main))
                    }
                    BasicText(
                        stringResource(R.string.paper_photo_clear_of_total, digits.format(stop.clear.toString()), digits.format(stop.total.toString())),
                        style = type.caption.copy(color = colors.fg2),
                    )
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbButton(stringResource(R.string.paper_photo_manual_entry), stop.onManual, Modifier.weight(1f), MbButtonVariant.Secondary)
                        MbButton(stringResource(R.string.paper_photo_rescan), stop.onRetry, Modifier.weight(1f), icon = R.drawable.ic_camera)
                    }
                }
                is StopKind.Replaced -> {
                    Icon(painterResource(R.drawable.ic_refresh_cw), contentDescription = null, tint = colors.late, modifier = Modifier.size(24.dp))
                    BasicText(stringResource(R.string.paper_photo_replaced_title), style = type.bodyStrong.copy(color = colors.fg))
                    BasicText(
                        stringResource(R.string.paper_photo_replaced_body, digits.format(stop.newNumber.toString()), stop.date),
                        style = type.body.copy(color = colors.fg2),
                    )
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbButton(stringResource(R.string.action_close), stop.onClose, Modifier.weight(1f), MbButtonVariant.Secondary)
                        MbButton(stringResource(R.string.paper_photo_open_sheet, digits.format(stop.newNumber.toString())), stop.onOpenReplacement, Modifier.weight(1f))
                    }
                }
                is StopKind.NewerLayout -> {
                    Icon(painterResource(R.drawable.ic_download), contentDescription = null, tint = colors.late, modifier = Modifier.size(24.dp))
                    BasicText(stringResource(R.string.paper_photo_layout_new_title), style = type.bodyStrong.copy(color = colors.fg))
                    BasicText(stringResource(R.string.paper_photo_layout_new_body), style = type.body.copy(color = colors.fg2))
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbButton(stringResource(R.string.paper_photo_update_app), stop.onUpdate, Modifier.weight(1f), MbButtonVariant.Secondary)
                        MbButton(stringResource(R.string.paper_photo_manual_entry), stop.onManual, Modifier.weight(1f), icon = R.drawable.ic_pencil)
                    }
                }
                is StopKind.HandwrittenForm -> {
                    Icon(painterResource(R.drawable.ic_pencil), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(24.dp))
                    BasicText(stringResource(if (stop.isSlip) R.string.paper_photo_slip_title else R.string.paper_photo_request_title), style = type.bodyStrong.copy(color = colors.fg))
                    BasicText(
                        stringResource(if (stop.isSlip) R.string.paper_photo_slip_body else R.string.paper_photo_request_body, stop.teacher),
                        style = type.body.copy(color = colors.fg2),
                    )
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbButton(stringResource(R.string.action_close), stop.onClose, Modifier.weight(1f), MbButtonVariant.Secondary)
                        MbButton(stringResource(R.string.paper_photo_open_form), stop.onOpenForm, Modifier.weight(1f), icon = R.drawable.ic_pencil)
                    }
                }
                is StopKind.CameraDenied -> {
                    Icon(painterResource(R.drawable.ic_camera), contentDescription = null, tint = colors.late, modifier = Modifier.size(24.dp))
                    BasicText(stringResource(R.string.paper_photo_nocam_title), style = type.bodyStrong.copy(color = colors.fg))
                    BasicText(stringResource(R.string.paper_photo_nocam_android), style = type.body.copy(color = colors.fg2))
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                        MbButton(stringResource(R.string.paper_title), stop.onPaperSheets, Modifier.weight(1f), MbButtonVariant.Secondary)
                        MbButton(stringResource(R.string.paper_photo_open_settings), stop.onOpenSettings, Modifier.weight(1f), icon = R.drawable.ic_settings)
                    }
                }
            }
        }
    }
}
