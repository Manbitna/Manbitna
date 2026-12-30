package com.manbitna.app.ui.components

import androidx.compose.runtime.LaunchedEffect
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.annotation.DrawableRes
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbPalette
import com.manbitna.app.ui.theme.MbTokens

enum class MbSchoolHeaderVariant {
    Full,
    Compact,
}

/** #16 School header · ترويسة المدرسة. */
@Composable
fun MbSchoolHeader(
    schoolName: String,
    roleAndPerson: String,
    onSwitch: () -> Unit,
    modifier: Modifier = Modifier,
    variant: MbSchoolHeaderVariant = MbSchoolHeaderVariant.Full,
    switchLabel: String = "تبديل الحساب",
    hasLogo: Boolean = false,
    logoContent: (@Composable () -> Unit)? = null,
    actions: (@Composable () -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val interactionSource = remember { MutableInteractionSource() }
    val pressed by interactionSource.collectIsPressedAsState()

    Row(
        modifier = modifier
            .fillMaxWidth()
            .background(if (pressed) colors.surface else colors.bg)
            .padding(horizontal = space.s4, vertical = space.s2),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        if (hasLogo && logoContent != null) {
            MbMark(kind = MbMarkKind.Logo, size = if (variant == MbSchoolHeaderVariant.Compact) 28.dp else 36.dp, logoContent = logoContent)
        } else {
            MbMark(kind = MbMarkKind.School, size = if (variant == MbSchoolHeaderVariant.Compact) 28.dp else 36.dp)
        }
        Row(
            modifier = Modifier
                .weight(1f)
                .defaultMinSize(minHeight = space.touchTarget)
                .clickable(
                    interactionSource = interactionSource,
                    indication = null,
                    role = Role.Button,
                    onClick = onSwitch,
                )
                .semantics {
                    contentDescription = "$schoolName · $switchLabel"
                },
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            Column(modifier = Modifier.weight(1f)) {
                BasicText(
                    text = schoolName,
                    style = type.bodyStrong.copy(color = colors.fg),
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                if (variant == MbSchoolHeaderVariant.Full && roleAndPerson.isNotEmpty()) {
                    BasicText(
                        text = roleAndPerson,
                        style = type.small.copy(color = colors.fg2),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            Icon(
                painter = painterResource(R.drawable.ic_chevron_down),
                contentDescription = null,
                tint = colors.fg2,
                modifier = Modifier.size(MbTokens.Size.iconMd),
            )
        }
        if (actions != null) {
            actions()
        }
    }
}

data class MbMembershipItem(
    val id: String,
    val schoolName: String,
    val roleLabel: String,
    val personName: String,
    val palette: MbPalette? = null,
    val current: Boolean = false,
)

/** #17 Context switcher · تبديل السياق. */
@Composable
fun MbContextSwitcher(
    memberships: List<MbMembershipItem>,
    onSelect: (MbMembershipItem) -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
    title: String = "تبديل المدرسة أو الدور",
    onAccount: (() -> Unit)? = null,
    onSignOut: (() -> Unit)? = null,
    accountLabel: String = "حسابي",
    signOutLabel: String = "تسجيل الخروج",
    endorsement: String = "بدعم من منبتنا",
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    MbBottomSheet(
        onDismiss = onDismiss,
        title = title,
        modifier = modifier,
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            memberships.forEach { m ->
                MbListRow(
                    primary = m.schoolName,
                    secondary = "${m.roleLabel} · ${m.personName}",
                    selected = m.current,
                    leading = {
                        MbMark(kind = MbMarkKind.School, size = 28.dp, palette = m.palette)
                    },
                    trailing = if (m.current) {
                        {
                            Icon(
                                painter = painterResource(R.drawable.ic_check),
                                contentDescription = "الحالي",
                                tint = colors.mainText,
                                modifier = Modifier.size(MbTokens.Size.iconMd),
                            )
                        }
                    } else {
                        null
                    },
                    onClick = { onSelect(m) },
                )
            }
            if (onAccount != null) {
                MbListRow(
                    primary = accountLabel,
                    leading = {
                        Icon(
                            painter = painterResource(R.drawable.ic_user),
                            contentDescription = null,
                            tint = colors.fg2,
                            modifier = Modifier.size(MbTokens.Size.iconMd),
                        )
                    },
                    onClick = onAccount,
                )
            }
            if (onSignOut != null) {
                MbListRow(
                    primary = signOutLabel,
                    leading = {
                        Icon(
                            painter = painterResource(R.drawable.ic_log_out),
                            contentDescription = null,
                            tint = colors.fg2,
                            modifier = Modifier.size(MbTokens.Size.iconMd),
                        )
                    },
                    showDivider = false,
                    onClick = onSignOut,
                )
            }
            BasicText(
                text = endorsement,
                style = type.caption.copy(color = colors.fg2),
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s3),
            )
        }
    }
}

data class MbTabItem(
    val id: String,
    val label: String,
    val badgeCount: Int? = null,
)

/** #18 Tabs · تبويبات. Horizontal scrolling, never wraps, 2 dp main underline on selected. */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
fun MbTabs(
    tabs: List<MbTabItem>,
    selectedId: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    Column(modifier = modifier.fillMaxWidth().background(colors.bg)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
        ) {
            tabs.forEach { tab ->
                val isSelected = tab.id == selectedId
                // 051 FR-014: the selected tab is on screen.
                val shown = remember { BringIntoViewRequester() }
                if (isSelected) LaunchedEffect(Unit) { shown.bringIntoView() }
                Column(
                    modifier = Modifier
                        .bringIntoViewRequester(shown)
                        .width(IntrinsicSize.Max)
                        .defaultMinSize(minWidth = space.touchTarget, minHeight = space.touchTarget)
                        .clickable(role = Role.Tab) { onSelect(tab.id) }
                        .semantics { selected = isSelected },
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = space.s4, vertical = space.s3),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        BasicText(
                            text = tab.label,
                            maxLines = 1,
                            style = type.body.copy(
                                color = if (isSelected) colors.fg else colors.fg2,
                                fontWeight = if (isSelected) FontWeight(600) else FontWeight(400),
                            ),
                        )
                        if (tab.badgeCount != null && tab.badgeCount > 0) {
                            MbBadge(count = tab.badgeCount)
                        }
                    }
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(MbTokens.Size.tabIndicator)
                            .background(if (isSelected) colors.main else Color.Transparent),
                    )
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

data class MbNavItem(
    val id: String,
    val label: String,
    @DrawableRes val icon: Int,
    val badgeCount: Int? = null,
    val badgeDescription: String? = null,
    /** Filled in the school colour whether selected or not (the scanner, 028 M01). */
    val emphasized: Boolean = false,
)

/** The bar's icon slot: the scanner's disc, and the height every icon is centred in. */
private val BAR_SLOT = 44.dp

/**
 * #19 Bottom tab bar · شريط التنقل السفلي. 3–5 destinations: the current one on a `main_tint` pill with a
 * `main_text` semibold caption; the scanner is a `main` disc in line with the others, so it never covers
 * the page above.
 */
@Composable
fun MbBottomBar(
    items: List<MbNavItem>,
    selectedId: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(colors.raised)
            .navigationBarsPadding(),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(space.hair)
                .background(colors.line),
        )
        Row(
            modifier = Modifier.fillMaxWidth().padding(start = space.s1, end = space.s1, top = space.s2, bottom = space.s1),
            verticalAlignment = Alignment.Top,
        ) {
            items.forEach { item ->
                val isSelected = item.id == selectedId
                val itemColor = if (isSelected) colors.mainText else colors.fg2
                val pill by animateColorAsState(if (isSelected) colors.mainTint else Color.Transparent, label = "tab-indicator")
                val unreadWord = stringResource(R.string.android_unread_count, item.badgeCount ?: 0)
                val a11yName = item.badgeDescription ?: if (item.badgeCount != null && item.badgeCount > 0) {
                    "${item.label}، $unreadWord"
                } else {
                    item.label
                }
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .defaultMinSize(minHeight = MbTokens.Size.touchTarget)
                        .clip(RoundedCornerShape(space.radiusControl))
                        .clickable(role = Role.Tab) { onSelect(item.id) }
                        .semantics(mergeDescendants = true) {
                            selected = isSelected
                            contentDescription = a11yName
                        }
                        .padding(horizontal = 2.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(space.s1),
                ) {
                    // Every icon sits in a slot the scanner's disc fills, so the captions share one line.
                    Box(Modifier.height(BAR_SLOT), contentAlignment = Alignment.Center) {
                        if (item.emphasized) {
                            // The scanner: a school-coloured disc, whether selected or not (028 M01).
                            Box(Modifier.size(BAR_SLOT).background(colors.main, CircleShape), contentAlignment = Alignment.Center) {
                                Icon(painterResource(item.icon), null, tint = colors.onMain, modifier = Modifier.size(MbTokens.Size.iconLg))
                            }
                        } else {
                            // The selected destination: a tinted pill behind its icon.
                            Box(Modifier.size(64.dp, 36.dp).background(pill, CircleShape), contentAlignment = Alignment.Center) {
                                Box {
                                    Icon(painterResource(item.icon), null, tint = itemColor, modifier = Modifier.size(MbTokens.Size.iconLg))
                                    if (item.badgeCount != null && item.badgeCount > 0) {
                                        // The icon does not grow with the text, so neither does what sits on its corner; the name says the count.
                                        CompositionLocalProvider(LocalDensity provides Density(LocalDensity.current.density, fontScale = 1f)) {
                                            Box(Modifier.align(Alignment.TopEnd).offset(x = 10.dp, y = (-6).dp)) { MbBadge(count = item.badgeCount) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    BasicText(
                        text = item.label,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        style = type.caption.copy(
                            color = itemColor,
                            textAlign = TextAlign.Center,
                            fontWeight = if (isSelected) FontWeight.SemiBold else type.caption.fontWeight,
                        ),
                    )
                }
            }
        }
    }
}

/** #20 Side navigation · القائمة الجانبية (tablets, 248 dp wide on surface). */
@Composable
fun MbNavigationRail(
    schoolName: String,
    items: List<MbNavItem>,
    selectedId: String,
    onSelect: (String) -> Unit,
    onSwitchSchool: () -> Unit,
    modifier: Modifier = Modifier,
    footerItems: List<MbNavItem> = emptyList(),
    endorsement: String = "بدعم من منبتنا",
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    Column(
        modifier = modifier
            .width(248.dp)
            .fillMaxHeight()
            .background(colors.surface)
            .padding(vertical = space.s3),
    ) {
        MbSchoolHeader(
            schoolName = schoolName,
            roleAndPerson = "",
            onSwitch = onSwitchSchool,
            variant = MbSchoolHeaderVariant.Compact,
        )
        Spacer(Modifier.height(space.s2))
        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState()),
        ) {
            items.forEach { item ->
                RailItem(item = item, isSelected = item.id == selectedId, onClick = { onSelect(item.id) })
            }
        }
        footerItems.forEach { item ->
            RailItem(item = item, isSelected = item.id == selectedId, onClick = { onSelect(item.id) })
        }
        BasicText(
            text = endorsement,
            style = type.caption.copy(color = colors.fg2),
            modifier = Modifier.padding(horizontal = space.s4, vertical = space.s3),
        )
    }
}

@Composable
private fun RailItem(item: MbNavItem, isSelected: Boolean, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = space.touchTarget)
            .background(if (isSelected) colors.bg else Color.Transparent)
            .clickable(role = Role.Tab, onClick = onClick)
            .semantics(mergeDescendants = true) { selected = isSelected },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            modifier = Modifier
                .width(MbTokens.Size.tabIndicator)
                .height(space.touchTarget)
                .background(if (isSelected) colors.main else Color.Transparent),
        )
        Row(
            modifier = Modifier
                .weight(1f)
                .padding(horizontal = space.s3, vertical = space.s2),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            Icon(
                painter = painterResource(item.icon),
                contentDescription = null,
                tint = if (isSelected) colors.fg else colors.fg2,
                modifier = Modifier.size(MbTokens.Size.iconMd),
            )
            BasicText(
                text = item.label,
                modifier = Modifier.weight(1f),
                style = type.body.copy(
                    color = if (isSelected) colors.fg else colors.fg2,
                    fontWeight = if (isSelected) FontWeight(600) else FontWeight(400),
                ),
            )
            if (item.badgeCount != null && item.badgeCount > 0) {
                MbBadge(count = item.badgeCount)
            }
        }
    }
}

/**
 * What the signed-in shell tells every header (022 FR-001, FR-003): where the person is (school and
 * role stay visible on every page, 001 FR-014) and how to open the office menu.
 */
@Immutable
data class MbShell(
    val identity: String? = null,
    val onMenu: (() -> Unit)? = null,
    val menuLabel: String = "",
    /** Opens the page's printable web version in the system browser's share and print flow (018, 022 FR-009). */
    val onPrint: (() -> Unit)? = null,
    val printLabel: String = "",
    /** The back action of a page reached from the bottom bar: its header shows none (028 M01). */
    val rootBack: (() -> Unit)? = null,
    /** 051 FR-014: the tab row of the entry, under the header of its pages. */
    val tabs: (@Composable () -> Unit)? = null,
)

val LocalMbShell = compositionLocalOf { MbShell() }

/**
 * #21 Page header · رأس الصفحة (022 FR-001): the one header of every page below a home. Back arrow
 * (48 dp, labelled), the school and role as a small line above the title, the title, an optional
 * subtitle, the screen's actions and, for office roles, the menu button of [LocalMbShell].
 */
@Composable
fun MbTopBar(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    /** Set when the subtitle is a choice: the title and subtitle then open its menu, with a chevron saying so. */
    onSubtitle: (() -> Unit)? = null,
    home: Boolean = false,
    onBack: (() -> Unit)? = null,
    backLabel: String = stringResource(R.string.action_back),
    scrolled: Boolean = false,
    leading: (@Composable () -> Unit)? = null,
    actions: (@Composable () -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val shell = LocalMbShell.current

    Column(modifier = modifier.fillMaxWidth().background(colors.raised)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = 56.dp)
                .padding(horizontal = space.s2, vertical = space.s2),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            if (onBack != null && onBack !== shell.rootBack) {
                Row(
                    Modifier
                        .defaultMinSize(minWidth = space.touchTarget, minHeight = space.touchTarget)
                        .clickable(role = Role.Button, onClick = onBack)
                        .clearAndSetSemantics {
                            contentDescription = backLabel
                            role = Role.Button
                            onClick { onBack(); true }
                        }
                        .padding(horizontal = space.s2),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s1),
                ) {
                    Icon(painterResource(R.drawable.ic_arrow_left), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(MbTokens.Size.iconMd))
                }
            } else {
                Spacer(Modifier.width(space.s2))
                leading?.invoke()
            }
            Column(
                modifier = Modifier.weight(1f).then(
                    if (onSubtitle != null) Modifier.clickable(role = Role.Button, onClick = onSubtitle) else Modifier,
                ),
            ) {
                shell.identity?.let {
                    BasicText(
                        text = it,
                        style = type.small.copy(color = colors.fg2),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                BasicText(
                    text = title,
                    // Four or more icons leave a title no room: it steps down a size instead of breaking inside the word.
                    style = (if (home) type.title else type.heading).copy(color = colors.fg),
                    modifier = Modifier.semantics { heading() },
                )
                if (!subtitle.isNullOrEmpty()) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s1)) {
                        BasicText(
                            text = subtitle,
                            style = type.small.copy(color = if (onSubtitle != null) colors.mainText else colors.fg2),
                        )
                        if (onSubtitle != null) {
                            Icon(painterResource(R.drawable.ic_chevron_down), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(14.dp))
                        }
                    }
                }
            }
            if (actions != null || shell.onMenu != null || shell.onPrint != null) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s1),
                ) {
                    actions?.invoke()
                    shell.onPrint?.let {
                        MbIconButton(icon = R.drawable.ic_printer, contentDescription = shell.printLabel, onClick = it)
                    }
                    shell.onMenu?.let {
                        MbIconButton(icon = R.drawable.ic_menu, contentDescription = shell.menuLabel, onClick = it)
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
        shell.tabs?.invoke()
    }
}
