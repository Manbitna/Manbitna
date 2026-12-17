package com.manbitna.app.home

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.foldArabic
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/** Section keys that stay open; kept in the saved state so they survive a pushed page and Back (032 FR-010). */
private fun toggled(open: List<Int>, key: Int): List<Int> = if (key in open) open - key else open + key

/**
 * المدرسة (032): people search, the favourites row, then the sections, each opening in place. A typed
 * query filters the services of every section and opens them all; the account and school switch are at the foot.
 */
@Composable
internal fun SchoolHubScreen(
    sections: List<DrawerSection>,
    favourites: List<DrawerEntry>,
    onSelect: (SchoolPage) -> Unit,
    onSwitchContext: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val space = LocalMbSpacing.current
    var query by rememberSaveable { mutableStateOf("") }
    var open by rememberSaveable { mutableStateOf(listOf<Int>()) }
    val labels = (sections.flatMap { it.entries } + favourites).associate { it.page to stringResource(it.label) }
    val needle = foldArabic(query)
    val searching = needle.isNotEmpty()
    val shown = if (!searching) sections else sections
        .map { s -> s.copy(entries = s.entries.filter { needle in foldArabic(labels.getValue(it.page)) }) }
        .filter { it.entries.isNotEmpty() }
    val switchLabel = stringResource(R.string.nav_switch_context)
    val switch = onSwitchContext?.takeIf { !searching || needle in foldArabic(switchLabel) }
    val accountLabel = stringResource(R.string.nav_account)
    val account = !searching || needle in foldArabic(accountLabel)

    LazyColumn(
        modifier.fillMaxSize().background(LocalMbColors.current.bg),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        item(key = "people") {
            MbListCard(Modifier.padding(start = space.s4, end = space.s4, top = space.s3)) {
                MbListRow(
                    primary = stringResource(R.string.more_people_search),
                    secondary = stringResource(R.string.more_people_search_detail),
                    icon = R.drawable.ic_search,
                    chevron = true,
                    showDivider = false,
                    onClick = { onSelect(SchoolPage.Search) },
                )
            }
        }
        item(key = "search") {
            MbSearchField(
                query, { query = it },
                label = stringResource(R.string.more_search_hint),
                showsLabel = false,
                modifier = Modifier.fillMaxWidth().padding(horizontal = space.s4),
            )
        }
        if (!searching && favourites.isNotEmpty()) {
            item(key = "favourites") {
                MbSectionHeader(stringResource(R.string.school_favourites))
                FavouritesRow(favourites, onSelect, Modifier.padding(horizontal = space.s4))
            }
        }
        shown.forEachIndexed { index, section ->
            val key = sections.indexOfFirst { it.label == section.label }.takeIf { it >= 0 } ?: index
            val expanded = searching || key in open
            item(key = "section-${section.label}") {
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    MbListRow(
                        primary = stringResource(requireNotNull(section.label)),
                        secondary = null,
                        selected = expanded,
                        showDivider = expanded,
                        trailing = {
                            Icon(
                                painterResource(if (expanded) R.drawable.ic_chevron_up else R.drawable.ic_chevron_down),
                                contentDescription = null,
                                tint = LocalMbColors.current.fg2,
                                modifier = Modifier.size(20.dp),
                            )
                        },
                        onClick = if (searching) null else ({ open = toggled(open, key) }),
                    )
                    if (expanded) {
                        section.entries.forEachIndexed { i, entry ->
                            MbListRow(
                                primary = labels.getValue(entry.page),
                                icon = entry.icon,
                                chevron = true,
                                showDivider = i < section.entries.lastIndex,
                                onClick = { onSelect(entry.page) },
                            )
                        }
                    }
                }
            }
        }
        if (account || switch != null) {
            item(key = "foot") {
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    if (account) {
                        MbListRow(primary = accountLabel, chevron = true, showDivider = switch != null, onClick = { onSelect(SchoolPage.Account) })
                    }
                    switch?.let { go ->
                        MbListRow(primary = switchLabel, chevron = true, showDivider = false, onClick = go)
                    }
                }
            }
        }
        if (searching && shown.isEmpty() && switch == null && !account) {
            item(key = "none") {
                MbEmptyState(text = stringResource(R.string.more_no_results))
                MbButton(
                    stringResource(R.string.more_clear_search), { query = "" },
                    Modifier.padding(horizontal = space.s4), variant = MbButtonVariant.Secondary,
                )
            }
        }
        item(key = "end") { androidx.compose.foundation.layout.Spacer(Modifier.padding(bottom = space.s4)) }
    }
}

/** Up to four shortcuts, each at least 48 dp tall (FR-008). */
@Composable
private fun FavouritesRow(entries: List<DrawerEntry>, onSelect: (SchoolPage) -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    Row(modifier.fillMaxWidth().height(IntrinsicSize.Max), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
        entries.forEach { entry ->
            Column(
                Modifier
                    .weight(1f)
                    .fillMaxHeight()
                    .clip(RoundedCornerShape(space.radiusControl))
                    .background(colors.mainTint)
                    .defaultMinSize(minHeight = 88.dp)
                    .clickable(role = Role.Button) { onSelect(entry.page) }
                    .semantics { selected = false }
                    .padding(horizontal = space.s2, vertical = space.s3),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(space.s1, Alignment.Top),
            ) {
                Icon(painterResource(entry.icon), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(22.dp))
                BasicText(
                    stringResource(entry.label),
                    Modifier.fillMaxWidth(),
                    style = type.small.copy(color = colors.mainText, textAlign = androidx.compose.ui.text.style.TextAlign.Center),
                )
            }
        }
    }
}
