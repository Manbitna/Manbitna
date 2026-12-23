package com.manbitna.app.showcase

import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.theme.MbStyle

enum class ShowcaseSection(val labelAr: String) {
    Colours("الألوان"),
    Type("الخطوط"),
    Space("المسافات"),
    Icons("الأيقونات"),
    SchoolLook("هوية المدرسة"),
    Brand("الشعار"),
    Actions("الأزرار"),
    Inputs("الحقول"),
    Choices("الاختيارات"),
    Date("التاريخ"),
    Attendance("الحضور"),
    Branding("اختيار الهوية"),
    Navigation("التنقل"),
    Content("المحتوى"),
    DataView("عرض البيانات"),
    Messages("الإشعارات"),
    Feedback("التنبيهات"),
}

class ShowcaseActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            ShowcaseApp()
        }
    }
}

@Composable
fun ShowcaseApp() {
    var paletteId by remember { mutableStateOf<String?>("sidr") }
    var style by remember { mutableStateOf(MbStyle.default) }
    var appearance by remember { mutableStateOf(MbAppearance.Light) }
    var section by remember { mutableStateOf(ShowcaseSection.Colours) }

    MbTheme(
        paletteId = paletteId,
        style = style,
        appearance = appearance,
    ) {
        val colors = LocalMbColors.current
        val type = LocalMbType.current
        val space = LocalMbSpacing.current
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(colors.bg)
                .safeDrawingPadding(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(colors.surface)
                    .padding(space.s3),
                verticalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                BasicText("معرض التصميم · منبتنا", style = type.heading.copy(color = colors.fg))
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    SwitchPill("حبر", paletteId == null) { paletteId = null }
                    MbTokens.palettes.forEach { p ->
                        SwitchPill(p.nameAr, paletteId == p.id) { paletteId = p.id }
                    }
                }
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    MbStyle.entries.forEach { st ->
                        SwitchPill(st.nameAr, style == st) { style = st }
                    }
                    SwitchPill("فاتح", appearance == MbAppearance.Light) { appearance = MbAppearance.Light }
                    SwitchPill("داكن", appearance == MbAppearance.Dark) { appearance = MbAppearance.Dark }
                }
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    ShowcaseSection.entries.forEach { s ->
                        SwitchPill(s.labelAr, section == s) { section = s }
                    }
                }
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(space.hair)
                    .background(colors.line),
            )
            // The data view scrolls by itself, so it cannot sit inside the scrolling column.
            if (section == ShowcaseSection.DataView) DataViewShowcase() else Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(space.s4),
                verticalArrangement = Arrangement.spacedBy(space.s4),
            ) {
                when (section) {
                    ShowcaseSection.Colours -> FoundationsColoursScreen()
                    ShowcaseSection.Type -> FoundationsTypeScreen()
                    ShowcaseSection.Space -> FoundationsSpaceScreen()
                    ShowcaseSection.Icons -> FoundationsIconsScreen()
                    ShowcaseSection.SchoolLook -> SchoolLookShowcase()
                    ShowcaseSection.Brand -> BrandShowcase()
                    ShowcaseSection.Actions -> ActionsShowcase()
                    ShowcaseSection.Inputs -> InputsShowcase()
                    ShowcaseSection.Choices -> ChoicesShowcase()
                    ShowcaseSection.Date -> DateShowcase()
                    ShowcaseSection.Attendance -> AttendanceShowcase()
                    ShowcaseSection.Branding -> BrandingShowcase()
                    ShowcaseSection.Navigation -> NavigationShowcase()
                    ShowcaseSection.Content -> ContentShowcase()
                    ShowcaseSection.DataView -> Unit
                    ShowcaseSection.Messages -> MessagesShowcase()
                    ShowcaseSection.Feedback -> FeedbackShowcase()
                }
            }
        }
    }
}

@Composable
private fun SwitchPill(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
    Box(
        modifier = Modifier
            .clip(shape)
            .background(if (selected) colors.fg else colors.bg)
            .border(MbTokens.Size.hair, if (selected) colors.fg else colors.stone, shape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        BasicText(
            text = label,
            style = type.caption.copy(color = if (selected) colors.bg else colors.fg),
        )
    }
}

@Composable
fun FoundationsColoursScreen() {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(verticalArrangement = Arrangement.spacedBy(space.s3)) {
        BasicText("الألوان المحايدة", style = type.title.copy(color = colors.fg))
        SwatchRow("bg", colors.bg)
        SwatchRow("surface", colors.surface)
        SwatchRow("raised", colors.raised)
        SwatchRow("fg", colors.fg)
        SwatchRow("fg2", colors.fg2)
        SwatchRow("stone", colors.stone)
        SwatchRow("line", colors.line)
        BasicText("ألوان الحالات", style = type.title.copy(color = colors.fg))
        SwatchRow("حاضر · present", colors.present)
        SwatchRow("غائب · absent", colors.absent)
        SwatchRow("متأخر · late", colors.late)
        SwatchRow("بعذر · excused", colors.excused)
        SwatchRow("لم يُسجَّل · unmarked", colors.unmarked)
        BasicText("لوحات المدارس", style = type.title.copy(color = colors.fg))
        MbTokens.palettes.forEach { p ->
            val set = if (colors.isDark) p.dark else p.light
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                Box(
                    Modifier
                        .size(28.dp)
                        .clip(RoundedCornerShape(LocalMbSpacing.current.radiusControl))
                        .background(set.main),
                )
                Box(
                    Modifier
                        .size(28.dp)
                        .clip(RoundedCornerShape(LocalMbSpacing.current.radiusControl))
                        .background(set.second),
                )
                BasicText("${p.nameAr} (${p.id})", style = type.body.copy(color = colors.fg))
            }
        }
    }
}

@Composable
private fun SwatchRow(name: String, color: Color) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(
            Modifier
                .size(32.dp)
                .clip(RoundedCornerShape(LocalMbSpacing.current.radiusControl))
                .background(color)
                .border(MbTokens.Size.hair, colors.line, RoundedCornerShape(LocalMbSpacing.current.radiusControl)),
        )
        BasicText(name, style = type.body.copy(color = colors.fg))
    }
}

@Composable
fun FoundationsTypeScreen() {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        BasicText("سلّم الخطوط", style = type.title.copy(color = colors.fg))
        BasicText("display · اليوم في مدرسة السدر", style = type.display.copy(color = colors.fg))
        BasicText("title · الأفواج والحصص", style = type.title.copy(color = colors.fg))
        BasicText("heading · إشعار لأولياء الأمور", style = type.heading.copy(color = colors.fg))
        BasicText(
            "body · يبدأ الفصل الدراسي الأول يوم الأحد 06 سبتمبر 2026 · ٠٦ سبتمبر ٢٠٢٦.",
            style = type.body.copy(color = colors.fg),
        )
        BasicText("body_strong · أمين بن علي", style = type.bodyStrong.copy(color = colors.fg))
        BasicText("small · القسم الثالث أ · القاعة 4", style = type.small.copy(color = colors.fg2))
        BasicText("caption · قبل 15 دقيقة · ١٥ دقيقة", style = type.caption.copy(color = colors.fg2))
        BasicText("mono · REC-2026-00412", style = type.mono.copy(color = colors.fg))
    }
}

@Composable
fun FoundationsSpaceScreen() {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val steps = listOf(
        "s1 (4dp)" to MbTokens.Space.s1,
        "s2 (8dp)" to MbTokens.Space.s2,
        "s3 (12dp)" to MbTokens.Space.s3,
        "s4 (16dp)" to MbTokens.Space.s4,
        "s6 (24dp)" to MbTokens.Space.s6,
        "s8 (32dp)" to MbTokens.Space.s8,
        "s12 (48dp)" to MbTokens.Space.s12,
    )
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        BasicText("المسافات والأبعاد", style = type.title.copy(color = colors.fg))
        steps.forEach { (label, dp) ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    Modifier
                        .width(dp)
                        .height(16.dp)
                        .background(colors.main),
                )
                Spacer(Modifier.width(12.dp))
                BasicText(label, style = type.small.copy(color = colors.fg))
            }
        }
    }
}

@Composable
fun FoundationsIconsScreen() {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sample = listOf(
        "arrow_left (معكوس)" to R.drawable.ic_arrow_left,
        "send (معكوس)" to R.drawable.ic_send,
        "reply (معكوس)" to R.drawable.ic_reply,
        "check" to R.drawable.ic_check,
        "clock" to R.drawable.ic_clock,
        "calendar" to R.drawable.ic_calendar,
        "bell" to R.drawable.ic_bell,
        "search" to R.drawable.ic_search,
    )
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        BasicText("الأيقونات", style = type.title.copy(color = colors.fg))
        sample.forEach { (label, res) ->
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Icon(
                    painter = painterResource(res),
                    contentDescription = null,
                    tint = colors.fg,
                    modifier = Modifier.size(MbTokens.Size.iconLg),
                )
                BasicText(label, style = type.body.copy(color = colors.fg))
            }
        }
    }
}
