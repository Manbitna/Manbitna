package com.manbitna.app.reading

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.PaperSheet
import com.manbitna.app.paper.sheetNumber
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/** Status chip shared by the check-in pile rows and the confirmation queue (p_pile, p_queue, FR-020). */
@Composable
fun QueuedSheetChip(item: QueuedSheetReading) {
    val digits = LocalMbDigits.current
    when (item.state) {
        QueuedState.Saved -> MbStatusChip(MbStatusKind.Present, stringResource(R.string.paper_state_entered), icon = R.drawable.ic_check)
        QueuedState.Ready -> MbStatusChip(MbStatusKind.Present, stringResource(R.string.paper_photo_queue_ready), icon = R.drawable.ic_check)
        QueuedState.NeedsConfirm -> MbStatusChip(
            MbStatusKind.Late,
            digits.format(pluralStringResource(R.plurals.paper_photo_queue_confirm, item.pendingCount, item.pendingCount)),
            icon = R.drawable.ic_circle_help,
        )
        QueuedState.NeedsTyping -> MbStatusChip(
            MbStatusKind.Late,
            digits.format(pluralStringResource(R.plurals.paper_photo_queue_handwriting, item.handwritingCount, item.handwritingCount)),
            icon = R.drawable.ic_pencil,
        )
        QueuedState.Failed -> MbStatusChip(MbStatusKind.Absent, stringResource(R.string.paper_error_register), icon = R.drawable.ic_triangle_alert)
    }
}

/** Confirmation queue for sheets read during check-in (p_queue, US5.2, FR-020). */
@Composable
fun PileQueueScreen(
    items: List<QueuedSheetReading>,
    onSelect: (QueuedSheetReading) -> Unit,
    onStart: () -> Unit,
    onDone: () -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val hasPending = items.any { it.reading != null && it.state != QueuedState.Saved }

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(title = stringResource(R.string.paper_photo_queue_title), onBack = onBack)
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbListCard {
                items.forEachIndexed { i, item ->
                    val openable = item.reading != null && item.state != QueuedState.Saved
                    MbListRow(
                        item.sheet.name,
                        secondary = item.sheet.teacher,
                        dataRow = true,
                        showDivider = i < items.lastIndex,
                        trailing = { QueuedSheetChip(item) },
                        onClick = if (openable) { { onSelect(item) } } else null,
                    )
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                Icon(painterResource(R.drawable.ic_info), contentDescription = null, tint = colors.fg2, modifier = Modifier.size(16.dp))
                BasicText(stringResource(R.string.paper_photo_queue_privacy), style = type.caption.copy(color = colors.fg2))
            }
        }
        Box(Modifier.fillMaxWidth().background(colors.raised).padding(space.s3)) {
            if (hasPending) {
                MbButton(stringResource(R.string.paper_photo_queue_start), onStart, Modifier.fillMaxWidth(), size = MbButtonSize.Wide)
            } else {
                MbButton(stringResource(R.string.paper_done), onDone, Modifier.fillMaxWidth(), size = MbButtonSize.Wide)
            }
        }
    }
}

/** Confirmation summary shown after saving one sheet from the pile queue (p_sent, US5.3). */
@Composable
fun PileSentScreen(
    savedSheet: PaperSheet,
    nextItem: QueuedSheetReading?,
    onNext: () -> Unit,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(title = savedSheet.name, onBack = onDone)
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbBanner(MbBannerKind.Success, stringResource(R.string.paper_day_sent))
            MbListCard {
                Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                    FactRow(stringResource(R.string.records_teacher), savedSheet.teacher)
                    FactRow(
                        stringResource(R.string.paper_source_label),
                        "${stringResource(R.string.paper_sheet)} ${sheetNumber(savedSheet.number)}",
                    )
                    FactRow(
                        stringResource(R.string.paper_photo_method_label),
                        stringResource(R.string.paper_photo_method_read),
                    )
                }
            }
            nextItem?.let { next ->
                MbListCard {
                    Column {
                        BasicText(
                            stringResource(R.string.paper_photo_sent_next),
                            Modifier.padding(horizontal = space.s4, vertical = space.s3),
                            style = type.bodyStrong.copy(color = colors.fg),
                        )
                        MbListRow(
                            next.sheet.name,
                            secondary = next.sheet.teacher,
                            dataRow = true,
                            showDivider = false,
                            trailing = { QueuedSheetChip(next) },
                            onClick = onNext,
                        )
                    }
                }
            }
        }
        Box(Modifier.fillMaxWidth().background(colors.raised).padding(space.s3)) {
            if (nextItem != null) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                    MbButton(stringResource(R.string.paper_done), onDone, Modifier.weight(1f), MbButtonVariant.Secondary, size = MbButtonSize.Wide)
                    MbButton(stringResource(R.string.paper_photo_next_sheet), onNext, Modifier.weight(1f), size = MbButtonSize.Wide)
                }
            } else {
                MbButton(stringResource(R.string.paper_done), onDone, Modifier.fillMaxWidth(), size = MbButtonSize.Wide)
            }
        }
    }
}

@Composable
private fun FactRow(label: String, value: String) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
        BasicText(label, style = type.caption.copy(color = colors.fg2))
        BasicText(value, style = type.bodyStrong.copy(color = colors.fg))
    }
}
