package com.manbitna.app.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.MenuCounts
import com.manbitna.app.ui.components.MbBadge
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing

/**
 * المدرسة (050 FR-018), the office's alone: the school search, then the entries the bar has no room for and
 * «إدارة المدرسة», each with a line naming what is inside; the school switch is at the foot.
 */
@Composable
internal fun SchoolHubScreen(
    rows: List<Pair<Place, Int>>,
    onSelect: (SchoolRoute) -> Unit,
    onSwitchContext: (() -> Unit)?,
    modifier: Modifier = Modifier,
    counts: MenuCounts = MenuCounts(),
) {
    val space = LocalMbSpacing.current
    LazyColumn(
        modifier.fillMaxSize().background(LocalMbColors.current.bg),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        item(key = "title") { MbTopBar(title = stringResource(R.string.nav_school)) }
        item(key = "people") {
            MbListCard(Modifier.padding(horizontal = space.s4)) {
                MbListRow(
                    primary = stringResource(R.string.more_people_search),
                    secondary = stringResource(R.string.more_people_search_detail),
                    icon = R.drawable.ic_search,
                    chevron = true,
                    showDivider = false,
                    onClick = { onSelect(SchoolRoute(SchoolPage.Search)) },
                )
            }
        }
        item(key = "entries") {
            MbListCard(Modifier.padding(horizontal = space.s4)) {
                rows.forEachIndexed { i, (place, line) ->
                    val waiting = counts.entry(place.tabs.map { it.id })
                    MbListRow(
                        primary = stringResource(place.label),
                        secondary = stringResource(line),
                        icon = place.icon,
                        chevron = waiting == 0,
                        trailing = if (waiting > 0) ({ MbBadge(waiting) }) else null,
                        showDivider = i < rows.lastIndex,
                        onClick = { onSelect(SchoolRoute(place.tabs.first().page)) },
                    )
                }
            }
        }
        onSwitchContext?.let { go ->
            item(key = "foot") {
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    MbListRow(primary = stringResource(R.string.nav_switch_context), chevron = true, showDivider = false, onClick = go)
                }
            }
        }
        item(key = "end") { Spacer(Modifier.padding(bottom = space.s4)) }
    }
}
