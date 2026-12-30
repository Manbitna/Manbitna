package com.manbitna.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

data class MbOption(
    val id: String,
    val label: String,
    val detail: String? = null,
    val enabled: Boolean = true,
)

/** The choices, then [more] under their own heading, which cannot be chosen; nothing more, no heading. */
fun List<MbOption>.grouped(heading: String, more: List<MbOption>): List<MbOption> =
    if (more.isEmpty()) this else this + MbOption("heading:$heading", heading, enabled = false) + more

/** #10 Checkbox · مربع اختيار. Whole row is ≥ 48 dp target. */
@Composable
fun MbCheckbox(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    indeterminate: Boolean = false,
    enabled: Boolean = true,
    error: String? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val filled = checked || indeterminate
    val shape = RoundedCornerShape(4.dp)

    val boxBg = when {
        !enabled && filled -> colors.stone
        !enabled -> colors.surface
        filled -> colors.main
        else -> colors.bg
    }
    val boxBorder = when {
        !error.isNullOrEmpty() -> colors.absent
        filled -> boxBg
        else -> colors.stone
    }

    Column(modifier = modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = space.touchTarget)
                .clickable(
                    enabled = enabled,
                    role = Role.Checkbox,
                ) { onCheckedChange(!checked) }
                .semantics(mergeDescendants = true) {
                    val toggle = when {
                        indeterminate -> ToggleableState.Indeterminate
                        checked -> ToggleableState.On
                        else -> ToggleableState.Off
                    }
                    stateDescription = when (toggle) {
                        ToggleableState.On -> "محدد"
                        ToggleableState.Indeterminate -> "محدد جزئيًا"
                        ToggleableState.Off -> "غير محدد"
                    }
                }
                .padding(vertical = space.s2),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            Box(
                modifier = Modifier
                    .size(20.dp)
                    .clip(shape)
                    .background(boxBg)
                    .border(space.hair, boxBorder, shape),
                contentAlignment = Alignment.Center,
            ) {
                if (indeterminate) {
                    Icon(
                        painter = painterResource(R.drawable.ic_minus),
                        contentDescription = null,
                        tint = colors.onMain,
                        modifier = Modifier.size(14.dp),
                    )
                } else if (checked) {
                    Icon(
                        painter = painterResource(R.drawable.ic_check),
                        contentDescription = null,
                        tint = colors.onMain,
                        modifier = Modifier.size(14.dp),
                    )
                }
            }
            BasicText(
                text = label,
                style = type.body.copy(color = if (enabled) colors.fg else colors.stone),
                modifier = Modifier.weight(1f),
            )
        }
        if (!error.isNullOrEmpty()) {
            MbFieldMessage(text = error, isError = true)
        }
    }
}

/** #11 Radio group · اختيار واحد. */
@Composable
fun MbRadioGroup(
    options: List<MbOption>,
    selectedId: String?,
    onSelect: (String) -> Unit,
    legend: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    error: String? = null,
    required: Boolean = false,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s1),
    ) {
        BasicText(
            text = if (required) "$legend *" else legend,
            style = type.caption.copy(color = colors.fg),
            modifier = Modifier.padding(bottom = space.s1),
        )
        options.forEach { option ->
            val isSelected = option.id == selectedId
            val rowEnabled = enabled && option.enabled
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .defaultMinSize(minHeight = space.touchTarget)
                    .clickable(
                        enabled = rowEnabled,
                        role = Role.RadioButton,
                    ) { onSelect(option.id) }
                    .semantics(mergeDescendants = true) {
                        selected = isSelected
                    }
                    .padding(vertical = space.s2),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                Box(
                    modifier = Modifier
                        .size(20.dp)
                        .clip(CircleShape)
                        .background(if (!rowEnabled) colors.surface else colors.bg)
                        .border(
                            width = if (isSelected) 2.dp else space.hair,
                            color = when {
                                !rowEnabled -> colors.stone
                                isSelected -> colors.main
                                else -> colors.stone
                            },
                            shape = CircleShape,
                        ),
                    contentAlignment = Alignment.Center,
                ) {
                    if (isSelected) {
                        Box(
                            modifier = Modifier
                                .size(6.dp)
                                .clip(CircleShape)
                                .background(if (rowEnabled) colors.main else colors.stone),
                        )
                    }
                }
                Column(modifier = Modifier.weight(1f)) {
                    BasicText(
                        text = option.label,
                        style = type.body.copy(color = if (rowEnabled) colors.fg else colors.stone),
                    )
                    if (!option.detail.isNullOrEmpty()) {
                        BasicText(
                            text = option.detail,
                            style = type.small.copy(color = if (rowEnabled) colors.fg2 else colors.stone),
                        )
                    }
                }
            }
        }
        if (!error.isNullOrEmpty()) MbFieldMessage(text = error, isError = true)
    }
}

/** #12 Switch · مفتاح تشغيل. 44×24 track, 20 dp thumb; end = on (left in RTL). */
@Composable
fun MbSwitch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    val trackColor = when {
        // Four distinct token states (009 amendment 2026-12-30; 037 FR-002).
        checked -> if (enabled) colors.main else colors.main.copy(alpha = 0.5f)
        !enabled -> colors.neutrals.sunken
        else -> colors.neutrals.lineStrong
    }
    val thumbColor = when {
        checked -> colors.onMain
        !enabled -> colors.surface
        else -> colors.raised
    }
    val borderColor = if (checked) Color.Transparent else colors.neutrals.lineStrong

    Row(
        modifier = modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = space.touchTarget)
            .clickable(
                enabled = enabled,
                role = Role.Switch,
            ) { onCheckedChange(!checked) }
            .semantics(mergeDescendants = true) {
                stateDescription = if (checked) "مفعّل" else "غير مفعّل"
            }
            .padding(vertical = space.s2),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        BasicText(
            text = label,
            style = type.body.copy(color = if (enabled) colors.fg else colors.stone),
            modifier = Modifier
                .weight(1f)
                .padding(end = space.s3),
        )
        Box(
            modifier = Modifier
                .size(width = 44.dp, height = 24.dp)
                .clip(RoundedCornerShape(MbTokens.Radius.pill))
                .background(trackColor)
                .border(space.hair, borderColor, RoundedCornerShape(MbTokens.Radius.pill))
                .padding(3.dp),
            contentAlignment = if (checked) Alignment.CenterEnd else Alignment.CenterStart,
        ) {
            Box(
                modifier = Modifier
                    .size(18.dp)
                    .clip(CircleShape)
                    .background(thumbColor),
            )
        }
    }
}

/** #13 Segmented control · مفاتيح مجزّأة. 2–4 equal segments, tinted when selected; stacks at large text sizes. */
@Composable
fun MbSegmented(
    options: List<MbOption>,
    selectedId: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
    val stacked = androidx.compose.ui.platform.LocalDensity.current.fontScale >= 1.3f

    val segContent: @Composable (MbOption, Modifier) -> Unit = { option, segMod ->
        val isSelected = option.id == selectedId
        val segEnabled = enabled && option.enabled
        Box(
            modifier = segMod
                .defaultMinSize(minHeight = space.control)
                .background(if (isSelected) colors.mainTint else colors.surface)
                .clickable(
                    enabled = segEnabled,
                    role = Role.RadioButton,
                ) { onSelect(option.id) }
                .semantics { selected = isSelected }
                .padding(horizontal = space.s2, vertical = space.s2),
            contentAlignment = Alignment.Center,
        ) {
            BasicText(
                text = option.label,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                style = type.bodyStrong.copy(
                    color = when {
                        !segEnabled -> colors.stone
                        isSelected -> colors.mainText
                        else -> colors.fg
                    },
                ),
            )
        }
    }

    if (stacked) {
        Column(modifier = modifier.fillMaxWidth().clip(shape).border(space.hair, colors.stone, shape)) {
            options.forEachIndexed { index, option ->
                segContent(option, Modifier.fillMaxWidth())
                if (index < options.lastIndex) {
                    Box(modifier = Modifier.fillMaxWidth().height(space.hair).background(colors.stone))
                }
            }
        }
    } else {
        Row(
            modifier = modifier
                .fillMaxWidth()
                .height(IntrinsicSize.Min)
                .clip(shape)
                .border(space.hair, colors.stone, shape),
        ) {
            options.forEachIndexed { index, option ->
                segContent(option, Modifier.weight(1f).fillMaxHeight())
                if (index < options.lastIndex) {
                    Box(modifier = Modifier.width(space.hair).fillMaxHeight().background(colors.stone))
                }
            }
        }
    }
}
