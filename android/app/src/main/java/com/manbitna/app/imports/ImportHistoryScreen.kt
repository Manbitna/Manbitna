package com.manbitna.app.imports

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ImportBatch
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing

/** Import batch history screen (002 T086; FR-015): lists past & resumable batches with counts. */
@Composable
fun ImportHistoryScreen(
    api: StudentsApi,
    membershipId: String,
    onOpenBatch: (String) -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var batches by rememberKept("imports") { mutableStateOf<List<ImportBatch>>(emptyList()) }
    var error by rememberKept("imports-error") { mutableStateOf<String?>(null) }

    LoadEffect("imports", failed = { error != null }) {
        when (val r = studentRequest { api.listImports(membershipId) }) {
            is ApiResult.Ok -> { batches = r.value; error = null }
            is ApiResult.Err -> error = r.problem.title
        }
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.import_history_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        if (error != null) MbBanner(kind = MbBannerKind.Error, text = error!!, modifier = Modifier.padding(space.s4))
        if (batches.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.import_history_empty))
        } else {
            LazyColumn(modifier = Modifier.weight(1f).fillMaxWidth()) {
                items(batches, key = { it.batchId }) { b ->
                    val statusLabel = when (b.status) {
                        "uploading" -> R.string.import_status_uploading
                        "analysed" -> R.string.import_status_analysed
                        "applying" -> R.string.import_status_applying
                        "completed" -> R.string.import_status_completed
                        else -> R.string.import_status_cancelled
                    }
                    val counts = stringResource(
                        R.string.import_history_counts,
                        b.studentsCreated.toString(),
                        b.guardiansCreated.toString(),
                    )
                    MbListRow(
                        primary = b.fileName,
                        secondary = listOfNotNull(b.createdByName, counts).joinToString(" · "),
                        trailing = { MbStatusChip(kind = MbStatusKind.Neutral, label = stringResource(statusLabel)) },
                        onClick = { onOpenBatch(b.batchId) },
                    )
                }
            }
        }
    }
}
