package com.manbitna.app.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing

/** «إدارة المدرسة» (050 FR-008): the yearly and rare pages, in groups. */
@Composable
internal fun AdminScreen(groups: List<AdminGroup>, onSelect: (SchoolRoute) -> Unit, onBack: (() -> Unit)?, modifier: Modifier = Modifier) {
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(title = stringResource(R.string.nav_administration), onBack = onBack)
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
            groups.forEach { group ->
                MbSectionHeader(stringResource(group.label))
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    group.rows.forEachIndexed { i, row ->
                        MbListRow(
                            primary = stringResource(row.tab.label),
                            secondary = row.hint?.let { stringResource(it) },
                            icon = row.icon,
                            chevron = true,
                            showDivider = i < group.rows.lastIndex,
                            onClick = { onSelect(row.route) },
                        )
                    }
                }
            }
        }
    }
}
