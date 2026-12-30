package com.manbitna.app.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

/** #22 List row · سطر قائمة. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun MbListRow(
    primary: String,
    modifier: Modifier = Modifier,
    secondary: String? = null,
    leading: (@Composable () -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
    selected: Boolean = false,
    enabled: Boolean = true,
    showDivider: Boolean = true,
    @DrawableRes icon: Int? = null,
    chevron: Boolean = false,
    danger: Boolean = false,
    onClick: (() -> Unit)? = null,
    /** 046 list row: 72 dp or more, two lines at most for the name and for the text under it (009 FR-040). */
    dataRow: Boolean = false,
    onLongClick: (() -> Unit)? = null,
    accessibilityActions: List<CustomAccessibilityAction> = emptyList(),
    /** Third element under [secondary], for what does not fit beside the text at large sizes. */
    below: (@Composable () -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()

    val inCard = LocalMbInCard.current
    val bg = when {
        selected -> colors.mainTint
        pressed && onClick != null && enabled -> colors.surface
        inCard -> colors.raised
        else -> colors.bg
    }
    val minHeight = when {
        dataRow -> 72.dp - if (showDivider) space.hair else 0.dp
        secondary.isNullOrEmpty() -> 56.dp
        else -> 72.dp
    }

    Column(modifier = modifier.fillMaxWidth().background(bg)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = minHeight)
                .semantics {
                    if (accessibilityActions.isNotEmpty()) customActions = accessibilityActions
                }
                .then(
                    if (onClick != null && onLongClick != null) {
                        Modifier.combinedClickable(
                            interactionSource = interactionSource,
                            indication = null,
                            enabled = enabled,
                            role = Role.Button,
                            onLongClick = onLongClick,
                            onClick = onClick,
                        )
                    } else if (onClick != null) {
                        Modifier.clickable(
                            interactionSource = interactionSource,
                            indication = null,
                            enabled = enabled,
                            role = Role.Button,
                            onClick = onClick,
                        )
                    } else {
                        Modifier
                    },
                )
                .semantics {
                    if (selected) this.selected = true
                }
                .padding(start = space.s4, end = space.s4, top = if (dataRow) space.s2 else space.s3, bottom = if (below != null) space.s2 else if (dataRow) space.s2 else space.s3),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (icon != null) MbIconTile(icon, danger = danger)
            if (leading != null) {
                leading()
            }
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                BasicText(
                    text = primary,
                    style = type.bodyStrong.copy(color = if (!enabled) colors.stone else if (danger) colors.absent else colors.fg),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (!secondary.isNullOrEmpty()) {
                    BasicText(
                        text = secondary,
                        style = type.small.copy(color = if (enabled) colors.fg2 else colors.stone),
                        maxLines = if (dataRow) 2 else 4,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            if (trailing != null) {
                trailing()
            }
            if (chevron) {
                // ic_chevron_right mirrors in RTL, so it points onward in both directions.
                Icon(painterResource(R.drawable.ic_chevron_right), contentDescription = null, tint = colors.fg2, modifier = Modifier.size(MbTokens.Size.iconMd))
            }
        }
        if (below != null) {
            Box(Modifier.fillMaxWidth().padding(start = space.s4, end = space.s4, bottom = if (dataRow) space.s3 else space.s2)) {
                below()
            }
        }
        if (showDivider) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = space.s4, end = if (inCard) space.s4 else 0.dp)
                    .height(space.hair)
                    .background(colors.line),
            )
        }
    }
}

/** True inside [MbListCard]: rows sit on the card's raised ground with inset separators. */
internal val LocalMbInCard = staticCompositionLocalOf { false }

/** A white card of list rows (028 M01). */
@Composable
fun MbListCard(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    val space = LocalMbSpacing.current
    CompositionLocalProvider(LocalMbInCard provides true) {
        val shape = RoundedCornerShape(space.radiusCard)
        Column(
            modifier
                .fillMaxWidth()
                .clip(shape)
                .background(LocalMbColors.current.raised)
                .border(space.hair, LocalMbColors.current.line, shape),
            content = content,
        )
    }
}

/** The tinted square behind a row's icon. */
@Composable
fun MbIconTile(@DrawableRes icon: Int, modifier: Modifier = Modifier, danger: Boolean = false) {
    val colors = LocalMbColors.current
    Box(
        modifier.size(42.dp).clip(RoundedCornerShape(LocalMbSpacing.current.radiusControl)).background(if (danger) colors.absent.copy(alpha = 0.12f) else colors.mainTint),
        contentAlignment = Alignment.Center,
    ) {
        Icon(painterResource(icon), contentDescription = null, tint = if (danger) colors.absent else colors.mainText, modifier = Modifier.size(22.dp))
    }
}

/** #23 Section header · عنوان قسم. */
@Composable
fun MbSectionHeader(
    text: String,
    modifier: Modifier = Modifier,
    count: String? = null,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
    horizontalPadding: Dp? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val title = if (count.isNullOrEmpty()) text else "$text · $count"

    Row(
        modifier = modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = space.touchTarget)
            .padding(horizontal = horizontalPadding ?: space.s4),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        BasicText(
            text = title,
            style = type.heading.copy(color = colors.fg),
            modifier = Modifier.weight(1f).semantics { heading() },
        )
        if (!actionLabel.isNullOrEmpty() && onAction != null) {
            Row(
                Modifier.defaultMinSize(minWidth = space.touchTarget, minHeight = space.touchTarget).clickable(role = Role.Button, onClick = onAction),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(space.s1),
            ) {
                BasicText(actionLabel, style = type.bodyStrong.copy(color = colors.mainText))
                Icon(painterResource(R.drawable.ic_chevron_right), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(MbTokens.Size.iconSm))
            }
        }
    }
}

enum class MbStatusKind {
    Present,
    Absent,
    Late,
    Excused,
    Unmarked,
    Neutral,
}

@DrawableRes
internal fun statusIconRes(kind: MbStatusKind): Int = when (kind) {
    MbStatusKind.Present -> R.drawable.ic_check
    MbStatusKind.Absent -> R.drawable.ic_x
    MbStatusKind.Late -> R.drawable.ic_clock
    MbStatusKind.Excused -> R.drawable.ic_circle_minus
    MbStatusKind.Unmarked -> R.drawable.ic_circle_dashed
    MbStatusKind.Neutral -> R.drawable.ic_info
}

/** #24 Status chip · وسم الحالة. Tinted pill with icon and word (012 FR-031, FR-036); never colour alone. */
@Composable
fun MbStatusChip(
    kind: MbStatusKind,
    label: String,
    modifier: Modifier = Modifier,
    showIcon: Boolean = true,
    /** A mark of its own when [kind] only gives the colour (061 «عند المعلّم»). */
    @DrawableRes icon: Int? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)

    val statusColor = when (kind) {
        MbStatusKind.Present -> colors.present
        MbStatusKind.Absent -> colors.absent
        MbStatusKind.Late -> colors.late
        MbStatusKind.Excused -> colors.excused
        MbStatusKind.Unmarked -> colors.unmarked
        MbStatusKind.Neutral -> colors.fg2
    }
    val textColor = if (kind == MbStatusKind.Unmarked || kind == MbStatusKind.Neutral) colors.fg2 else statusColor

    Row(
        modifier = modifier
            .clip(shape)
            .background(statusColor.copy(alpha = CHIP_TINT_ALPHA).compositeOver(colors.raised))
            .defaultMinSize(minHeight = 28.dp)
            .padding(start = 8.dp, end = 11.dp, top = 3.dp, bottom = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        // A plain tag (028) says its meaning in words; the icon is for statuses that need telling apart.
        if (showIcon) {
            Icon(
                painter = painterResource(icon ?: statusIconRes(kind)),
                contentDescription = null,
                tint = statusColor,
                modifier = Modifier.size(15.dp),
            )
        }
        BasicText(
            text = label,
            style = type.small.copy(color = textColor, fontWeight = FontWeight(600)),
            maxLines = 1,
        )
    }
}

/** Status tint strength behind a chip's icon and word. */
private const val CHIP_TINT_ALPHA = 0.12f

/** #25 Count badge · عدّاد. Count pill in main/onMain ("99+" cap), or 8 dp secondUi dot. */
@Composable
fun MbBadge(
    count: Int? = null,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    if (count == null) {
        Box(
            modifier = modifier
                .size(8.dp)
                .clip(CircleShape)
                .background(colors.secondUi),
        )
    } else {
        val text = if (count > 99) "99+" else count.toString()
        Box(
            modifier = modifier
                .defaultMinSize(minWidth = 18.dp, minHeight = 18.dp)
                .clip(RoundedCornerShape(MbTokens.Radius.pill))
                .background(colors.main)
                .padding(horizontal = 5.dp, vertical = 1.dp),
            contentAlignment = Alignment.Center,
        ) {
            BasicText(
                text = text,
                style = type.caption.copy(
                    color = colors.onMain,
                    fontFeatureSettings = "tnum",
                ),
            )
        }
    }
}

/** #26 Person avatar · صورة الشخص. Initials only (no photos in pilot). */
@Composable
fun MbAvatar(
    name: String,
    modifier: Modifier = Modifier,
    size: Dp = 40.dp,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val initial = name.trim().firstOrNull()?.toString() ?: "؟"
    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(colors.surface)
            .border(MbTokens.Size.hair, colors.line, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        BasicText(
            text = initial,
            style = type.bodyStrong.copy(color = colors.fg2),
        )
    }
}

data class MbDetailRow(
    val label: String,
    val value: String,
    val ltrValue: Boolean = false,
)

/** #30 Details list · بيانات. */
@Composable
fun MbDetails(
    rows: List<MbDetailRow>,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(modifier = modifier.fillMaxWidth()) {
        rows.forEachIndexed { idx, row ->
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = space.s2),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                BasicText(
                    text = row.label,
                    style = type.small.copy(color = colors.fg2),
                )
                if (row.ltrValue) {
                    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                        BasicText(
                            text = row.value,
                            style = type.body.copy(
                                color = colors.fg,
                                fontFeatureSettings = "tnum",
                            ),
                        )
                    }
                } else {
                    BasicText(
                        text = row.value,
                        style = type.body.copy(color = colors.fg),
                    )
                }
            }
            if (idx < rows.lastIndex) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(space.hair)
                        .background(colors.line),
                )
            }
        }
    }
}

enum class MbSortDirection {
    None,
    Ascending,
    Descending,
}

data class MbTableColumn(
    val key: String,
    val label: String,
    val width: Dp = 140.dp,
    val numeric: Boolean = false,
    val sortable: Boolean = false,
)

/** #31 Data table · جدول (read-only for tablets; phones use MbListRow). */
@Composable
fun MbTable(
    columns: List<MbTableColumn>,
    rows: List<List<String>>,
    modifier: Modifier = Modifier,
    sortColumn: String? = null,
    sortDirection: MbSortDirection = MbSortDirection.None,
    onSort: ((String) -> Unit)? = null,
    loading: Boolean = false,
    emptyText: String = "لا توجد بيانات",
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    if (loading) {
        MbSkeleton(rows = 4, modifier = modifier)
        return
    }
    if (rows.isEmpty()) {
        MbEmptyState(text = emptyText, modifier = modifier)
        return
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(space.radiusCard))
            .background(colors.raised)
            .border(space.hair, colors.line, RoundedCornerShape(space.radiusCard))
            .horizontalScroll(rememberScrollState()),
    ) {
        Row(
            modifier = Modifier
                .defaultMinSize(minHeight = 44.dp)
                .padding(horizontal = space.s3, vertical = space.s2),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            columns.forEach { col ->
                val isSorted = sortColumn == col.key && sortDirection != MbSortDirection.None
                val sortIcon = when {
                    !isSorted -> R.drawable.ic_arrow_up_down
                    sortDirection == MbSortDirection.Ascending -> R.drawable.ic_arrow_up
                    else -> R.drawable.ic_arrow_down
                }
                Row(
                    modifier = Modifier
                        .width(col.width)
                        .then(
                            if (col.sortable && onSort != null) {
                                Modifier.clickable(role = Role.Button) { onSort(col.key) }
                            } else {
                                Modifier
                            },
                        )
                        .padding(horizontal = space.s2, vertical = space.s1),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = if (col.numeric) Arrangement.End else Arrangement.Start,
                ) {
                    BasicText(
                        text = col.label,
                        style = type.caption.copy(color = if (isSorted) colors.fg else colors.fg2),
                    )
                    if (col.sortable) {
                        Spacer(Modifier.width(4.dp))
                        Icon(
                            painter = painterResource(sortIcon),
                            contentDescription = null,
                            tint = if (isSorted) colors.fg else colors.stone,
                            modifier = Modifier.size(14.dp),
                        )
                    }
                }
            }
        }
        rows.forEach { row ->
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(space.hair)
                    .background(colors.line),
            )
            Row(
                modifier = Modifier
                    .defaultMinSize(minHeight = 48.dp)
                    .padding(horizontal = space.s3, vertical = space.s2),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                columns.forEachIndexed { i, col ->
                    val cell = row.getOrElse(i) { "" }
                    BasicText(
                        text = cell,
                        style = type.body.copy(
                            color = colors.fg,
                            textAlign = if (col.numeric) TextAlign.End else TextAlign.Start,
                            fontFeatureSettings = if (col.numeric) "tnum" else null,
                        ),
                        modifier = Modifier
                            .width(col.width)
                            .padding(horizontal = space.s2),
                    )
                }
            }
        }
    }
}
