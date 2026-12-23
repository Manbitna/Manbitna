package com.manbitna.app.students

import com.manbitna.app.home.LoadEffect
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.DuplicatePair
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDataFooter
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch
import com.manbitna.app.ui.theme.LocalMbType

/** Advisory duplicate review screen (002 T116; US5, FR-014, research R7). */
@Composable
fun DuplicatesScreen(
    viewModel: DuplicatesViewModel,
    onOpenStudent: (String) -> Unit,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val state = viewModel.uiState
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    var pending by remember { mutableStateOf<Pair<DuplicatePair, String>?>(null) }
    var reason by remember { mutableStateOf("") }

    val scope = rememberCoroutineScope()
    LoadEffect("duplicates", viewModel, failed = { viewModel.uiState.errorMessage != null }) { studentRequest { viewModel.load() } }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.duplicates_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        BasicText(
            text = stringResource(R.string.duplicates_intro),
            style = type.small.copy(color = colors.fg2),
            modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
        )
        if (state.errorMessage != null) {
            MbBanner(kind = MbBannerKind.Error, text = state.errorMessage, modifier = Modifier.padding(space.s4))
        }
        if (state.pairs.isEmpty() && !state.loading) {
            MbEmptyState(text = stringResource(R.string.duplicates_empty))
        } else {
            LazyColumn(modifier = Modifier.weight(1f).fillMaxWidth()) {
                items(state.pairs, key = { "${it.studentA.studentId}_${it.studentB.studentId}" }) { pair ->
                    Column(
                        modifier = Modifier.fillMaxWidth().padding(vertical = space.s2),
                        verticalArrangement = Arrangement.spacedBy(space.s1),
                    ) {
                        val basis = stringResource(
                            if (pair.basis == "name_dob") R.string.duplicates_basis_same else R.string.duplicates_basis_similar,
                        )
                        BasicText(
                            text = basis,
                            style = type.caption.copy(color = colors.fg2),
                            modifier = Modifier.padding(horizontal = space.s4),
                        )
                        MbListRow(
                            primary = pair.studentA.displayName,
                            secondary = "\u2066${pair.studentA.schoolNumber}\u2069",
                            onClick = { onOpenStudent(pair.studentA.studentId) },
                        )
                        MbListRow(
                            primary = pair.studentB.displayName,
                            secondary = "\u2066${pair.studentB.schoolNumber}\u2069",
                            onClick = { onOpenStudent(pair.studentB.studentId) },
                        )
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = space.s4),
                            horizontalArrangement = Arrangement.spacedBy(space.s2),
                        ) {
                            MbButton(
                                text = stringResource(R.string.duplicates_distinct),
                                variant = MbButtonVariant.Secondary,
                                onClick = {
                                    reason = ""
                                    pending = pair to "distinct"
                                },
                            )
                            MbButton(
                                text = stringResource(R.string.duplicates_archive_second),
                                variant = MbButtonVariant.Danger,
                                onClick = {
                                    reason = ""
                                    pending = pair to "duplicate_archived"
                                },
                            )
                        }
                    }
                }
                if (state.pairs.isNotEmpty()) item(key = "footer") {
                    MbDataFooter(
                        shown = state.pairs.size,
                        total = maxOf(state.total, state.pairs.size),
                        cut = state.truncated,
                        more = state.nextCursor != null,
                        loadingMore = state.loading,
                        onLoadMore = { scope.launch { studentRequest { viewModel.load(state.nextCursor) } } },
                        modifier = Modifier,
                    )
                }
            }
        }
    }

    pending?.let { (pair, resolution) ->
        MbDialog(
            title = stringResource(R.string.duplicates_title),
            body = "${pair.studentA.displayName} · ${pair.studentB.displayName}",
            confirmLabel = stringResource(R.string.action_confirm),
            cancelLabel = stringResource(R.string.action_cancel),
            destructive = resolution == "duplicate_archived",
            reasonRequired = true,
            reason = reason,
            onReasonChange = { reason = it },
            reasonLabel = stringResource(R.string.field_reason_required),
            onConfirm = {
                scope.launch {
                    studentRequest { viewModel.resolve(pair, resolution, reason) }
                    pending = null
                }
            },
            onDismiss = { pending = null },
        )
    }
}
