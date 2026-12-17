package com.manbitna.app.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing

/** Arabic search folding (constitution I): no diacritics, and the common letter variants read alike. */
internal fun foldArabic(text: String): String = buildString(text.length) {
    for (c in text.trim().lowercase()) when (c) {
        in 'ً'..'ٟ', 'ٰ', 'ـ' -> Unit
        'أ', 'إ', 'آ', 'ٱ' -> append('ا')
        'ة' -> append('ه')
        'ى' -> append('ي')
        else -> append(c)
    }
}

/** المزيد (028 M01): the services the bottom bar does not name, searchable. */
@Composable
internal fun MoreScreen(
    sections: List<DrawerSection>,
    onSelect: (SchoolPage) -> Unit,
    onSwitchContext: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val space = LocalMbSpacing.current
    var query by rememberSaveable { mutableStateOf("") }
    val list = rememberLazyListState()
    val labels = sections.flatMap { it.entries }.associate { it.page to stringResource(it.label) }
    val needle = foldArabic(query)
    val matches = sections
        .map { s -> s.copy(entries = s.entries.filter { needle in foldArabic(labels.getValue(it.page)) }) }
        .filter { it.entries.isNotEmpty() }
    val switchLabel = stringResource(R.string.nav_switch_context)
    val switch = onSwitchContext?.takeIf { needle in foldArabic(switchLabel) }

    LazyColumn(
        modifier.fillMaxSize().background(LocalMbColors.current.bg),
        state = list,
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
        matches.forEach { section ->
            item(key = section.label ?: section.entries.first().page.name) {
                section.label?.let { MbSectionHeader(stringResource(it)) }
                MbListCard(Modifier.padding(horizontal = space.s4)) {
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
        switch?.let { go ->
            item(key = "switch") {
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    MbListRow(primary = switchLabel, icon = R.drawable.ic_refresh_cw, chevron = true, showDivider = false, onClick = go)
                }
            }
        }
        if (matches.isEmpty() && switch == null) {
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
