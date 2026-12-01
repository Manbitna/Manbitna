package com.manbitna.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbPalette
import com.manbitna.app.ui.theme.MbTheme
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.theme.MbTypefaceId

/**
 * #15 Branding picker · اختيار هوية المدرسة.
 * Offers only catalog palettes with `offered == true` plus the school's current palette if retired.
 */
@Composable
fun MbBrandingPicker(
    selectedPaletteId: String,
    selectedTypeface: MbTypefaceId,
    onSelectPalette: (String) -> Unit,
    onSelectTypeface: (MbTypefaceId) -> Unit,
    modifier: Modifier = Modifier,
    schoolName: String = "مدرسة السدر",
    columns: Int = 2,
    palettes: List<MbPalette> = MbTokens.palettes,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    val visiblePalettes = palettes.filter { it.offered || it.id == selectedPaletteId }

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s4),
    ) {
        BasicText("لوحة الألوان", style = type.heading.copy(color = colors.fg))
        Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
            visiblePalettes.chunked(columns.coerceAtLeast(1)).forEach { rowItems ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    rowItems.forEach { palette ->
                        val isSelected = palette.id == selectedPaletteId
                        val shape = RoundedCornerShape(MbTokens.Radius.control)
                        Row(
                            modifier = Modifier
                                .weight(1f)
                                .defaultMinSize(minHeight = space.touchTarget)
                                .clip(shape)
                                .background(colors.bg)
                                .border(
                                    width = if (isSelected) 2.dp else space.hair,
                                    color = if (isSelected) colors.fg else colors.stone,
                                    shape = shape,
                                )
                                .clickable(role = Role.RadioButton) { onSelectPalette(palette.id) }
                                .semantics(mergeDescendants = true) { selected = isSelected }
                                .padding(horizontal = space.s3, vertical = space.s2),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(space.s2),
                        ) {
                            MbMark(kind = MbMarkKind.School, size = 28.dp, palette = palette)
                            BasicText(
                                text = palette.nameAr,
                                style = type.bodyStrong.copy(color = colors.fg),
                            )
                        }
                    }
                    repeat(columns - rowItems.size) {
                        androidx.compose.foundation.layout.Spacer(Modifier.weight(1f))
                    }
                }
            }
        }

        BasicText("الخط", style = type.heading.copy(color = colors.fg))
        MbSegmented(
            options = MbTypefaceId.entries.map { MbOption(it.id, it.family) },
            selectedId = selectedTypeface.id,
            onSelect = { id ->
                MbTypefaceId.entries.firstOrNull { it.id == id }?.let(onSelectTypeface)
            },
        )

        BasicText("معاينة", style = type.heading.copy(color = colors.fg))
        MbTheme(
            paletteId = selectedPaletteId,
            typefaceId = selectedTypeface,
            appearance = if (colors.isDark) MbAppearance.Dark else MbAppearance.Light,
        ) {
            val previewColors = LocalMbColors.current
            val previewShape = RoundedCornerShape(MbTokens.Radius.panel)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(previewShape)
                    .background(previewColors.bg)
                    .border(space.hair, previewColors.line, previewShape)
                    .padding(space.s3),
                verticalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                MbSchoolHeader(
                    schoolName = schoolName,
                    roleAndPerson = "مدير المدرسة · عبد الرحمن بن سالم",
                    onSwitch = {},
                )
                MbNoticeItem(
                    notice = MbNoticeData(
                        id = "preview",
                        sender = "إدارة المدرسة",
                        title = "تعديل موعد اجتماع أولياء الأمور",
                        time = "قبل ساعة",
                        unread = true,
                        chips = listOf("الصف الأول أ"),
                    ),
                    onClick = {},
                )
                MbButton(text = "حفظ الإعدادات", onClick = {})
            }
        }
    }
}
