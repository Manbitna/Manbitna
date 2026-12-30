package com.manbitna.app.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbReducedMotion
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

enum class MbBannerKind {
    Info,
    Success,
    Warning,
    Error,
}

/** #33 Banner · تنبيه. 1 dp border + 4 dp start bar + status icon. */
@Composable
fun MbBanner(
    kind: MbBannerKind,
    text: String,
    modifier: Modifier = Modifier,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
    onClose: (() -> Unit)? = null,
    closeLabel: String = stringResource(R.string.action_close),
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
    val stackAction = LocalDensity.current.fontScale >= 1.3f && actionLabel != null && onAction != null

    val (accent, iconRes) = when (kind) {
        MbBannerKind.Info -> colors.excused to R.drawable.ic_info
        MbBannerKind.Success -> colors.present to R.drawable.ic_circle_check
        MbBannerKind.Warning -> colors.late to R.drawable.ic_triangle_alert
        MbBannerKind.Error -> colors.absent to R.drawable.ic_circle_x
    }

    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .clip(shape)
            .background(colors.bg)
            .border(space.hair, accent, shape)
            .semantics {
                liveRegion = if (kind == MbBannerKind.Error) LiveRegionMode.Assertive else LiveRegionMode.Polite
            },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .width(4.dp)
                .fillMaxHeight()
                .background(accent),
        )
        Row(
            modifier = Modifier
                .weight(1f)
                .padding(horizontal = space.s3, vertical = space.s3),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            Icon(
                painter = painterResource(iconRes),
                contentDescription = null,
                tint = accent,
                modifier = Modifier.size(MbTokens.Size.iconMd),
            )
            if (stackAction) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                    BasicText(text, style = type.small.copy(color = colors.fg))
                    MbButton(text = actionLabel, onClick = onAction, variant = MbButtonVariant.Quiet)
                }
            } else {
                BasicText(text, style = type.small.copy(color = colors.fg), modifier = Modifier.weight(1f))
            }
            if (!stackAction && !actionLabel.isNullOrEmpty() && onAction != null) {
                MbButton(
                    text = actionLabel,
                    onClick = onAction,
                    variant = MbButtonVariant.Quiet,
                )
            }
            if (onClose != null) {
                MbIconButton(
                    icon = R.drawable.ic_x,
                    contentDescription = closeLabel,
                    onClick = onClose,
                )
            }
        }
    }
}

/** #34 Toast · رسالة عابرة. `fg` fill, `bg` text, 6 dp radius. */
@Composable
fun MbToastHost(
    hostState: SnackbarHostState,
    modifier: Modifier = Modifier,
) {
    SnackbarHost(hostState = hostState, modifier = modifier) { data ->
        MbToastBar(
            message = data.visuals.message,
            actionLabel = data.visuals.actionLabel,
            onAction = { data.performAction() },
        )
    }
}

@Composable
fun MbToastBar(
    message: String,
    modifier: Modifier = Modifier,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = space.s4, vertical = space.s2)
            .clip(shape)
            .background(colors.fg)
            .semantics { liveRegion = LiveRegionMode.Polite }
            .padding(horizontal = space.s4, vertical = space.s3),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        BasicText(
            text = message,
            style = type.small.copy(color = colors.bg),
            modifier = Modifier.weight(1f),
        )
        if (!actionLabel.isNullOrEmpty() && onAction != null) {
            MbLink(
                text = actionLabel,
                onClick = onAction,
            )
        }
    }
}

/**
 * #35 Dialog · نافذة تأكيد.
 * Flat `raised` panel (12 dp radius, max 440 dp). When `reasonRequired` is true, confirm stays
 * disabled until `reason.trim().length >= 3` (FR-025).
 */
@Composable
fun MbDialog(
    title: String,
    body: String,
    confirmLabel: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    cancelLabel: String = stringResource(R.string.action_cancel),
    destructive: Boolean = false,
    reasonRequired: Boolean = false,
    reason: String = "",
    onReasonChange: ((String) -> Unit)? = null,
    reasonLabel: String = stringResource(R.string.field_reason_required),
) {
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        MbDialogContent(
            title = title,
            body = body,
            confirmLabel = confirmLabel,
            onConfirm = onConfirm,
            onDismiss = onDismiss,
            modifier = modifier,
            cancelLabel = cancelLabel,
            destructive = destructive,
            reasonRequired = reasonRequired,
            reason = reason,
            onReasonChange = onReasonChange,
            reasonLabel = reasonLabel,
        )
    }
}

@Composable
internal fun MbDialogContent(
    title: String,
    body: String,
    confirmLabel: String,
    onConfirm: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    cancelLabel: String = stringResource(R.string.action_cancel),
    destructive: Boolean = false,
    reasonRequired: Boolean = false,
    reason: String = "",
    onReasonChange: ((String) -> Unit)? = null,
    reasonLabel: String = stringResource(R.string.field_reason_required),
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusPanel)
    val canConfirm = !reasonRequired || reason.trim().length >= 3

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = space.s4)
            .widthIn(max = 440.dp)
            .clip(shape)
            .background(colors.raised)
            .border(space.hair, colors.line, shape)
            .padding(space.s5),
        verticalArrangement = Arrangement.spacedBy(space.s4),
    ) {
        BasicText(
            text = title,
            style = type.title.copy(color = colors.fg),
            modifier = Modifier.semantics { heading() },
        )
        if (body.isNotEmpty()) BasicText(
            text = body,
            style = type.body.copy(color = colors.fg),
        )
        if (reasonRequired && onReasonChange != null) {
            MbTextArea(
                value = reason,
                onValueChange = onReasonChange,
                label = reasonLabel,
                required = true,
            )
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(space.s2, Alignment.End),
        ) {
            MbButton(
                text = cancelLabel,
                onClick = onDismiss,
                variant = MbButtonVariant.Secondary,
            )
            MbButton(
                text = confirmLabel,
                onClick = onConfirm,
                variant = if (destructive) MbButtonVariant.DangerFill else MbButtonVariant.Primary,
                enabled = canConfirm,
            )
        }
    }
}

/** #36 Bottom sheet · لوحة سفلية. Flat `raised` surface, top 12 dp corners, grab handle, sticky footer. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MbBottomSheet(
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    title: String? = null,
    footer: (@Composable () -> Unit)? = null,
    content: @Composable () -> Unit,
) {
    val colors = LocalMbColors.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        shape = RoundedCornerShape(topStart = LocalMbSpacing.current.radiusPanel, topEnd = LocalMbSpacing.current.radiusPanel),
        containerColor = colors.raised,
        scrimColor = colors.scrim,
        tonalElevation = 0.dp,
        dragHandle = null,
        modifier = modifier,
    ) {
        MbBottomSheetSurface(title = title, footer = footer, content = content)
    }
}

@Composable
internal fun MbBottomSheetSurface(
    title: String? = null,
    footer: (@Composable () -> Unit)? = null,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val topShape = RoundedCornerShape(topStart = LocalMbSpacing.current.radiusPanel, topEnd = LocalMbSpacing.current.radiusPanel)

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(topShape)
            .background(colors.raised),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = space.s2, bottom = space.s2),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                modifier = Modifier
                    .size(width = 36.dp, height = 4.dp)
                    .clip(RoundedCornerShape(MbTokens.Radius.pill))
                    .background(colors.stone),
            )
        }
        if (!title.isNullOrEmpty()) {
            BasicText(
                text = title,
                style = type.heading.copy(color = colors.fg),
                modifier = Modifier
                    .padding(horizontal = space.s4, vertical = space.s2)
                    .semantics { heading() },
            )
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                // The body gives way to the keyboard, never the footer.
                .weight(1f, fill = false)
                .heightIn(max = 520.dp)
                .verticalScroll(rememberScrollState()),
        ) {
            // Rows wear the sheet's white ground, as in a card.
            CompositionLocalProvider(LocalMbInCard provides true, content = content)
        }
        if (footer != null) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(space.hair)
                    .background(colors.line),
            )
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(space.s4),
            ) {
                footer()
            }
        }
    }
}

/** #37 Empty state · حالة فارغة. */
@Composable
fun MbEmptyState(
    text: String,
    modifier: Modifier = Modifier,
    detail: String? = null,
    @DrawableRes icon: Int? = null,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(space.s6),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        // 012: the empty-state glyph sits in a school-tinted disc.
        Box(
            modifier = Modifier.size(64.dp).clip(CircleShape).background(colors.mainTint),
            contentAlignment = Alignment.Center,
        ) {
            if (icon != null) {
                Icon(
                    painter = painterResource(icon),
                    contentDescription = null,
                    tint = colors.mainText,
                    modifier = Modifier.size(28.dp),
                )
            } else {
                MarkGlyph(size = 32.dp, bookColor = colors.mainText, pagesColor = colors.mainText)
            }
        }
        BasicText(
            text = text,
            style = type.bodyStrong.copy(color = colors.fg, textAlign = TextAlign.Center),
        )
        if (!detail.isNullOrEmpty()) {
            BasicText(
                text = detail,
                style = type.small.copy(color = colors.fg2, textAlign = TextAlign.Center),
            )
        }
        if (!actionLabel.isNullOrEmpty() && onAction != null) {
            Spacer(Modifier.height(space.s2))
            MbButton(text = actionLabel, onClick = onAction)
        }
    }
}

/** #38 Loading skeleton · هيكل تحميل. Static when reduced motion is enabled. */
@Composable
fun MbSkeleton(
    rows: Int = 3,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val reducedMotion = LocalMbReducedMotion.current
    val pulseAlpha = if (reducedMotion) {
        1f
    } else {
        val transition = rememberInfiniteTransition(label = "skeleton")
        val a by transition.animateFloat(
            initialValue = 0.55f,
            targetValue = 1f,
            animationSpec = infiniteRepeatable(
                animation = tween(durationMillis = 1200, easing = LinearEasing),
                repeatMode = RepeatMode.Reverse,
            ),
            label = "skeleton_alpha",
        )
        a
    }

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        repeat(rows) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp)
                    .alpha(pulseAlpha)
                    .clip(RoundedCornerShape(LocalMbSpacing.current.radiusControl))
                    .background(colors.surface),
            )
        }
    }
}

/** #38 Loading spinner · مؤشر تحميل. Inline inside buttons and fields only (never full-screen). */
@Composable
fun MbSpinner(
    modifier: Modifier = Modifier,
    size: Dp = 20.dp,
    color: Color? = null,
) {
    val colors = LocalMbColors.current
    val reducedMotion = LocalMbReducedMotion.current
    val strokeColor = color ?: colors.main
    val startAngle = if (reducedMotion) {
        0f
    } else {
        val transition = rememberInfiniteTransition(label = "spinner")
        val angle by transition.animateFloat(
            initialValue = 0f,
            targetValue = 360f,
            animationSpec = infiniteRepeatable(
                animation = tween(durationMillis = 900, easing = LinearEasing),
            ),
            label = "spinner_angle",
        )
        angle
    }

    Canvas(modifier = modifier.size(size)) {
        val strokePx = 2.dp.toPx()
        drawCircle(
            color = strokeColor.copy(alpha = 0.25f),
            style = Stroke(width = strokePx),
        )
        drawArc(
            color = strokeColor,
            startAngle = startAngle,
            sweepAngle = 90f,
            useCenter = false,
            style = Stroke(width = strokePx, cap = StrokeCap.Round),
        )
    }
}

enum class MbSyncState {
    SavedLocal,
    Sending,
    Sent,
    Failed,
}

/** #39 Sync indicator · حالة المزامنة (offline register, feature 004). */
@Composable
fun MbSyncIndicator(
    state: MbSyncState,
    modifier: Modifier = Modifier,
    time: String? = null,
    textOverride: String? = null,
    onRetry: (() -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    val label = textOverride ?: when (state) {
        MbSyncState.SavedLocal -> "محفوظ على الهاتف · سيُرسل عند الاتصال"
        MbSyncState.Sending -> "جارٍ الإرسال"
        MbSyncState.Sent -> if (!time.isNullOrEmpty()) "وصل إلى المدرسة $time" else "وصل إلى المدرسة"
        MbSyncState.Failed -> "تعذّر الإرسال · إعادة المحاولة"
    }
    val textColor = when (state) {
        MbSyncState.SavedLocal -> colors.late
        MbSyncState.Sending -> colors.fg2
        MbSyncState.Sent -> colors.present
        MbSyncState.Failed -> colors.absent
    }

    Row(
        modifier = modifier
            .defaultMinSize(minHeight = 32.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        when (state) {
            MbSyncState.SavedLocal -> Icon(
                painter = painterResource(R.drawable.ic_clock),
                contentDescription = null,
                tint = colors.late,
                modifier = Modifier.size(MbTokens.Size.iconSm),
            )
            MbSyncState.Sending -> MbSpinner(size = MbTokens.Size.iconSm, color = colors.main)
            MbSyncState.Sent -> Icon(
                painter = painterResource(R.drawable.ic_check),
                contentDescription = null,
                tint = colors.present,
                modifier = Modifier.size(MbTokens.Size.iconSm),
            )
            MbSyncState.Failed -> Icon(
                painter = painterResource(R.drawable.ic_x),
                contentDescription = null,
                tint = colors.absent,
                modifier = Modifier.size(MbTokens.Size.iconSm),
            )
        }
        BasicText(
            text = label,
            style = type.small.copy(color = textColor, fontFeatureSettings = "tnum"),
        )
        if (state == MbSyncState.Failed && onRetry != null) {
            MbLink(text = "إعادة المحاولة", onClick = onRetry)
        }
    }
}
