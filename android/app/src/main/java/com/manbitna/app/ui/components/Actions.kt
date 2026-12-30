package com.manbitna.app.ui.components

import androidx.compose.ui.unit.Density
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

enum class MbButtonVariant {
    Primary,
    Secondary,
    /** Tinted secondary action: school tint ground, school text (012 FR-032). */
    Tinted,
    Quiet,
    Danger,
    DangerFill,
}

enum class MbButtonSize {
    Default,
    Wide,
}

/** #1 Button · زر. */
@Composable
fun MbButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    variant: MbButtonVariant = MbButtonVariant.Primary,
    @DrawableRes icon: Int? = null,
    size: MbButtonSize = MbButtonSize.Default,
    loading: Boolean = false,
    enabled: Boolean = true,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()
    val interactive = enabled && !loading
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
    val loadingWord = stringResource(R.string.loading)

    val bg = when {
        !enabled -> colors.surface
        variant == MbButtonVariant.Primary -> if (pressed) colors.mainPressed else colors.main
        variant == MbButtonVariant.DangerFill -> colors.absent
        variant == MbButtonVariant.Quiet -> if (pressed) colors.surface else Color.Transparent
        variant == MbButtonVariant.Tinted -> if (pressed) colors.mainTint.copy(alpha = 0.8f) else colors.mainTint
        else -> if (pressed) colors.neutrals.sunken else colors.raised
    }
    val fg = when {
        !enabled -> colors.stone
        variant == MbButtonVariant.Primary -> colors.onMain
        variant == MbButtonVariant.DangerFill -> colors.onStatus
        variant == MbButtonVariant.Quiet -> colors.mainText
        variant == MbButtonVariant.Tinted -> colors.mainText
        variant == MbButtonVariant.Danger -> colors.absent
        else -> colors.fg
    }
    val borderColor = when {
        !enabled -> Color.Transparent
        variant == MbButtonVariant.Secondary -> colors.neutrals.lineStrong
        variant == MbButtonVariant.Danger -> colors.absent
        else -> Color.Transparent
    }

    val minHeight = if (size == MbButtonSize.Wide) space.controlLg else space.control
    val sizeMod = if (size == MbButtonSize.Wide) {
        modifier.fillMaxWidth().defaultMinSize(minHeight = minHeight)
    } else {
        modifier.defaultMinSize(minWidth = space.touchTarget, minHeight = minHeight)
    }

    Row(
        modifier = sizeMod
            .clip(shape)
            .background(bg)
            .then(
                if (borderColor != Color.Transparent) {
                    Modifier.border(space.hair, borderColor, shape)
                } else {
                    Modifier
                },
            )
            .clickable(
                interactionSource = interactionSource,
                indication = null,
                enabled = interactive,
                role = Role.Button,
                onClick = onClick,
            )
            .semantics {
                if (loading) stateDescription = loadingWord
            }
            .padding(horizontal = space.s4, vertical = space.s2),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s2, Alignment.CenterHorizontally),
    ) {
        if (loading) {
            MbSpinner(size = MbTokens.Size.iconMd, color = fg)
        } else if (icon != null) {
            Icon(
                painter = painterResource(icon),
                contentDescription = null,
                tint = fg,
                modifier = Modifier.size(MbTokens.Size.iconMd),
            )
        }
        BasicText(
            text = text,
            style = type.bodyStrong.copy(
                color = fg,
                textDecoration = if (variant == MbButtonVariant.Quiet && pressed) {
                    TextDecoration.Underline
                } else {
                    TextDecoration.None
                },
            ),
        )
    }
}

enum class MbIconButtonVariant {
    Plain,
    OnMain,
    Danger,
}

/** #2 Icon button · زر أيقونة. 48 dp square target; mandatory Arabic contentDescription. */
@Composable
fun MbIconButton(
    @DrawableRes icon: Int,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    variant: MbIconButtonVariant = MbIconButtonVariant.Plain,
    badgeCount: Int? = null,
    showBadgeDot: Boolean = false,
    enabled: Boolean = true,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()

    val tint = when {
        !enabled -> colors.stone
        variant == MbIconButtonVariant.OnMain -> colors.onMain
        variant == MbIconButtonVariant.Danger -> colors.absent
        else -> colors.fg
    }
    val bg = if (pressed && enabled) colors.surface else Color.Transparent

    Box(
        modifier = modifier
            .size(space.touchTarget)
            .clip(CircleShape)
            .background(bg)
            .clickable(
                interactionSource = interactionSource,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .semantics {
                this.contentDescription = contentDescription
            },
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painter = painterResource(icon),
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(MbTokens.Size.iconLg),
        )
        if (badgeCount != null && badgeCount > 0) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(top = 4.dp, end = 4.dp),
            ) {
                // The icon does not grow with the text, so neither does the badge: grown, it covers the icon.
                val density = LocalDensity.current
                CompositionLocalProvider(LocalDensity provides Density(density.density, minOf(density.fontScale, 1f))) {
                    MbBadge(count = badgeCount)
                }
            }
        } else if (showBadgeDot) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(top = 8.dp, end = 8.dp),
            ) {
                MbBadge(count = null)
            }
        }
    }
}

/** #3 Link · رابط. */
@Composable
fun MbLink(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()

    Box(
        modifier = modifier
            .defaultMinSize(minWidth = space.touchTarget, minHeight = space.touchTarget)
            .clickable(
                interactionSource = interactionSource,
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = space.s1),
        contentAlignment = Alignment.CenterStart,
    ) {
        BasicText(
            text = text,
            style = type.body.copy(
                color = if (!enabled) colors.stone else if (pressed) colors.mainPressed else colors.mainText,
                textDecoration = TextDecoration.Underline,
            ),
        )
    }
}

/**
 * One row of equal buttons, the primary last, wrapping when the text is large (DESIGN.md "Never stack buttons").
 * [more] holds what does not fit beside them, and anything destructive, behind «⋮» at the start.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MbButtonRow(modifier: Modifier = Modifier, more: List<MbDataAction> = emptyList(), content: @Composable (Modifier) -> Unit) {
    val space = LocalMbSpacing.current
    var menu by remember { mutableStateOf(false) }
    FlowRow(
        modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(space.s2),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        if (more.isNotEmpty()) MbIconButton(R.drawable.ic_ellipsis_vertical, stringResource(R.string.nav_more), { menu = true }, Modifier.align(Alignment.CenterVertically))
        content(Modifier.weight(1f).widthIn(min = 120.dp).fillMaxRowHeight())
    }
    if (menu) {
        MbBottomSheet(onDismiss = { menu = false }, title = stringResource(R.string.nav_more)) {
            MbRowMenu(MbDataRow(id = "", title = "", menu = more)) { menu = false }
        }
    }
}

/** The end of a sheet: Cancel beside its one action (DESIGN.md "Never stack buttons"). */
@Composable
fun MbSheetButtons(
    confirm: String,
    onConfirm: () -> Unit,
    onCancel: () -> Unit,
    loading: Boolean = false,
    enabled: Boolean = true,
    danger: Boolean = false,
) = MbButtonRow { button ->
    MbButton(stringResource(R.string.action_cancel), onCancel, button, MbButtonVariant.Secondary)
    MbButton(confirm, onConfirm, button, if (danger) MbButtonVariant.DangerFill else MbButtonVariant.Primary, loading = loading, enabled = enabled)
}
