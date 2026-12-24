package com.manbitna.app.imports

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors

/** Past and resumable imports (002 T086; FR-015) as the one data view (046). */
@Composable
internal fun ImportHistoryScreen(source: QueueSource, onOpenBatch: (String) -> Unit, onBack: () -> Unit, modifier: Modifier = Modifier) {
    val title = stringResource(R.string.import_history_title)
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(title = title, onBack = onBack, backLabel = stringResource(R.string.action_back))
        RowsScreen(
            source, "imports", "/student-imports/print", title, stringResource(R.string.import_history_empty), Modifier.weight(1f),
            onOpen = onOpenBatch,
        )
    }
}
