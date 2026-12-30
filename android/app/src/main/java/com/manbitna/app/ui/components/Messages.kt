package com.manbitna.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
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
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

data class MbNoticeData(
    val id: String,
    val sender: String,
    val title: String,
    val time: String,
    val body: String = "",
    val chips: List<String> = emptyList(),
    val unread: Boolean = false,
    val important: Boolean = false,
    val pinned: Boolean = false,
    val correctionNote: String? = null,
    val requiresAck: Boolean = false,
    val acknowledgedAt: String? = null,
)

/** #28 Notice list item · عنصر إشعار. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MbNoticeItem(
    notice: MbNoticeData,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    val spokenPrefix = buildString {
        if (notice.unread) append("غير مقروء، ")
        if (notice.important) append("مهم، ")
        if (notice.pinned) append("مثبّت، ")
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(colors.bg)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) {
                contentDescription = "$spokenPrefix${notice.sender}، ${notice.title}، ${notice.time}"
            },
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = space.s4, vertical = space.s3),
            verticalAlignment = Alignment.Top,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            if (notice.unread) {
                Box(modifier = Modifier.padding(top = 8.dp)) {
                    MbBadge(count = null)
                }
            }
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(space.s1),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    BasicText(
                        text = notice.sender,
                        style = type.small.copy(color = colors.fg2),
                    )
                    BasicText(
                        text = notice.time,
                        style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
                    )
                }
                BasicText(
                    text = notice.title,
                    style = type.heading.copy(color = colors.fg),
                )
                if (notice.important || notice.pinned || notice.chips.isNotEmpty()) {
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(space.s2),
                        verticalArrangement = Arrangement.spacedBy(space.s1),
                    ) {
                        if (notice.important) {
                            MbStatusChip(kind = MbStatusKind.Late, label = "مهم")
                        }
                        if (notice.pinned) {
                            MbStatusChip(kind = MbStatusKind.Neutral, label = "مثبّت")
                        }
                        notice.chips.forEach { chip ->
                            MbStatusChip(kind = MbStatusKind.Neutral, label = chip)
                        }
                    }
                }
            }
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(space.hair)
                .background(colors.line),
        )
    }
}

/** #28 Notice detail · تفاصيل الإشعار with correction note and acknowledgement block. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MbNotice(
    notice: MbNoticeData,
    modifier: Modifier = Modifier,
    onAcknowledge: (() -> Unit)? = null,
    onPrivateReply: (() -> Unit)? = null,
    contentPadding: androidx.compose.ui.unit.Dp = LocalMbSpacing.current.s4,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(contentPadding),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            BasicText(text = notice.sender, style = type.small.copy(color = colors.fg2))
            BasicText(text = notice.time, style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"))
        }
        // A notice without a title has only its text.
        if (notice.title.isNotBlank()) BasicText(
            text = notice.title,
            style = type.title.copy(color = colors.fg),
            modifier = Modifier.semantics { heading() },
        )
        if (!notice.correctionNote.isNullOrEmpty()) {
            MbBanner(kind = MbBannerKind.Info, text = notice.correctionNote)
        }
        if (notice.chips.isNotEmpty()) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(space.s2),
                verticalArrangement = Arrangement.spacedBy(space.s1),
            ) {
                notice.chips.forEach { chip ->
                    MbStatusChip(kind = MbStatusKind.Neutral, label = chip)
                }
            }
        }
        BasicText(
            text = notice.body,
            style = type.body.copy(color = colors.fg, textDirection = TextDirection.Content),
        )
        if (notice.requiresAck || !notice.acknowledgedAt.isNullOrEmpty()) {
            val ackShape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(ackShape)
                    .background(colors.surface)
                    .border(space.hair, colors.line, ackShape)
                    .padding(space.s3)
                    .semantics { liveRegion = LiveRegionMode.Polite },
            ) {
                if (!notice.acknowledgedAt.isNullOrEmpty()) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_check),
                            contentDescription = null,
                            tint = colors.present,
                            modifier = Modifier.size(MbTokens.Size.iconMd),
                        )
                        BasicText(
                            text = notice.acknowledgedAt,
                            style = type.bodyStrong.copy(color = colors.present),
                        )
                    }
                } else {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        if (onAcknowledge != null) {
                            MbButton(
                                text = stringResource(R.string.inbox_acknowledge),
                                onClick = onAcknowledge,
                                variant = MbButtonVariant.Primary,
                            )
                        }
                        if (onPrivateReply != null) {
                            MbButton(
                                text = stringResource(R.string.inbox_private_reply),
                                onClick = onPrivateReply,
                                variant = MbButtonVariant.Secondary,
                            )
                        }
                    }
                }
            }
        }
    }
}

data class MbThreadMessage(
    val id: String,
    val author: String,
    val role: String,
    val time: String,
    val body: String,
    val isMine: Boolean = false,
    val failedOffline: Boolean = false,
)

/** #29 Message thread · محادثة خاصة (flat blocks, no bubbles or tails). */
@Composable
fun MbThread(
    messages: List<MbThreadMessage>,
    modifier: Modifier = Modifier,
    onRetry: ((MbThreadMessage) -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val blockShape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        messages.forEach { msg ->
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(blockShape)
                    .background(if (msg.isMine) colors.mainTint else colors.surface)
                    .border(space.hair, colors.line, blockShape)
                    .padding(space.s3),
                verticalArrangement = Arrangement.spacedBy(space.s1),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    BasicText(
                        text = listOf(msg.author, msg.role).filter { it.isNotBlank() }.joinToString(" · "),
                        style = type.caption.copy(color = colors.fg2),
                    )
                    BasicText(
                        text = msg.time,
                        style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
                    )
                }
                BasicText(
                    text = msg.body,
                    style = type.body.copy(color = colors.fg, textDirection = TextDirection.Content),
                )
                if (msg.failedOffline) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_x),
                            contentDescription = null,
                            tint = colors.absent,
                            modifier = Modifier.size(14.dp),
                        )
                        BasicText(
                            text = "لم يُرسَل",
                            style = type.small.copy(color = colors.absent),
                        )
                        if (onRetry != null) {
                            MbLink(text = "إعادة المحاولة", onClick = { onRetry(msg) })
                        }
                    }
                }
            }
        }
    }
}

/** #29 Message composer · محرر الرد. */
@Composable
fun MbComposer(
    value: String,
    onValueChange: (String) -> Unit,
    onSend: () -> Unit,
    modifier: Modifier = Modifier,
    label: String = "الردّ",
    sendLabel: String = "إرسال",
    enabled: Boolean = true,
) {
    val space = LocalMbSpacing.current
    Row(
        modifier = modifier.fillMaxWidth(),
        verticalAlignment = Alignment.Bottom,
        horizontalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        MbTextArea(
            value = value,
            onValueChange = onValueChange,
            label = label,
            enabled = enabled,
            modifier = Modifier.weight(1f),
        )
        MbIconButton(
            icon = R.drawable.ic_send,
            contentDescription = sendLabel,
            onClick = onSend,
            enabled = enabled && value.isNotBlank(),
        )
    }
}
