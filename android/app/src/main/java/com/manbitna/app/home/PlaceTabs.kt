package com.manbitna.app.home

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.manbitna.app.api.MenuCounts
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbTabs

/** The tab row of an entry (050 FR-014): one row, the tab of the page shown selected. */
@Composable
internal fun PlaceTabs(tabs: List<PlaceTab>, page: SchoolPage, counts: MenuCounts, onSelect: (SchoolRoute) -> Unit) {
    MbTabs(
        tabs = tabs.map { MbTabItem(it.id, stringResource(it.label), counts.tabs[it.id]?.takeIf { n -> n > 0 }) },
        selectedId = tabs.firstOrNull { it.page == viewOwner(page) }?.id.orEmpty(),
        onSelect = { id -> tabs.firstOrNull { it.id == id }?.let { onSelect(tabRoute(it)) } },
    )
}

/** «العطل والإغلاق» is one section of the calendar. */
internal fun tabRoute(tab: PlaceTab): SchoolRoute = SchoolRoute(tab.page, relatedId = "exceptions".takeIf { tab.id == "closures" })
