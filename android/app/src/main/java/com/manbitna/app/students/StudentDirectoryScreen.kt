package com.manbitna.app.students

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.ui.components.MbListCard
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.Attention
import com.manbitna.api.students.StudentSummary
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import androidx.compose.runtime.remember

/** Student directory screen (002 T065; US2, FR-009, FR-010): search, filters, list rows. */
@Composable
fun StudentDirectoryScreen(
    viewModel: StudentDirectoryViewModel,
    onOpenStudent: (String) -> Unit,
    onEnrolStudent: () -> Unit,
    onOpenImport: () -> Unit,
    onOpenDuplicates: () -> Unit,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val state = viewModel.uiState
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val requests = remember { Mutex() }
    fun runQuery(block: () -> Unit) { scope.launch { requests.withLock { studentRequest(block) } } }

    LoadEffect("students", viewModel, state.query, failed = { viewModel.uiState.error != null }) {
        if (state.query.isNotEmpty()) kotlinx.coroutines.delay(300)
        requests.withLock { studentRequest { viewModel.refresh() } }
    }

    val printFilters = com.manbitna.app.home.LocalPrintFilters.current
    SideEffect {
        printFilters.q = state.query
        printFilters.status = state.statusFilter.takeIf { it != "current" }
        printFilters.attention = state.attention?.wire
    }
    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.students_directory_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
            actions = if (state.isOffice) {
                {
                    MbIconButton(
                        icon = R.drawable.ic_plus,
                        contentDescription = stringResource(R.string.students_new_title),
                        onClick = onEnrolStudent,
                    )
                    MbIconButton(
                        icon = R.drawable.ic_upload,
                        contentDescription = stringResource(R.string.import_action),
                        onClick = onOpenImport,
                    )
                    MbIconButton(
                        icon = R.drawable.ic_list,
                        contentDescription = stringResource(R.string.duplicates_title),
                        onClick = onOpenDuplicates,
                    )
                }
            } else {
                null
            },
        )

        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s2),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbSearchField(
                query = state.query,
                onQueryChange = viewModel::setQueryInput,
                label = stringResource(
                    if (state.hasContactVisibility) R.string.students_directory_search_label_contact
                    else R.string.students_directory_search_label,
                ),
                loading = state.loading,
                clearLabel = stringResource(R.string.action_close),
            )
            MbSegmented(
                options = listOf(
                    MbOption("current", stringResource(R.string.students_filter_current)),
                    MbOption("archived", stringResource(R.string.students_filter_archived)),
                    MbOption("all", stringResource(R.string.students_filter_all)),
                ),
                selectedId = state.statusFilter,
                onSelect = { filter -> runQuery { viewModel.setStatusFilter(filter) } },
            )
            if (state.isOffice) {
                val attentionOptions = buildList {
                    add(MbOption("", stringResource(R.string.students_filter_attention_any)))
                    Attention.entries.forEach { a ->
                        add(MbOption(a.wire, stringResource(StudentLabels.attention(a))))
                    }
                }
                MbSelect(
                    options = attentionOptions,
                    selectedId = state.attention?.wire.orEmpty(),
                    onSelect = { id -> runQuery { viewModel.setAttention(Attention.fromWire(id.ifEmpty { null })) } },
                    label = stringResource(R.string.students_filter_attention_label),
                )
            }
            if (state.error != null) {
                MbBanner(kind = MbBannerKind.Error, text = state.error)
            }
        }

        if (state.items.isEmpty() && !state.loading && state.error == null) {
            val emptyText = when {
                state.query.isNotBlank() -> stringResource(R.string.students_empty_query, state.query)
                state.statusFilter != "current" || state.attention != null -> stringResource(R.string.students_empty_filter)
                state.isOffice -> stringResource(R.string.students_empty_office)
                else -> stringResource(R.string.students_empty_teacher)
            }
            MbEmptyState(
                text = emptyText,
                detail = if (state.query.isNotBlank()) stringResource(R.string.students_empty_hint) else null,
                actionLabel = if (state.isOffice && state.query.isBlank() && state.statusFilter == "current") {
                    stringResource(R.string.students_new_title)
                } else {
                    null
                },
                onAction = if (state.isOffice) onEnrolStudent else null,
            )
        } else {
            LazyColumn(modifier = Modifier.weight(1f).fillMaxWidth()) {
                items(state.items, key = { it.studentId }) { item ->
                    MbListCard(Modifier.padding(horizontal = space.s4, vertical = space.s1)) {
                        StudentHitRow(item = item, onClick = { onOpenStudent(item.studentId) })
                    }
                }
                if (state.nextCursor != null) {
                    item {
                        MbButton(
                            text = stringResource(R.string.students_more),
                            variant = MbButtonVariant.Secondary,
                            size = MbButtonSize.Wide,
                            onClick = { runQuery { viewModel.loadMore() } },
                            modifier = Modifier.padding(space.s4),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun StudentHitRow(
    item: StudentSummary,
    onClick: () -> Unit,
) {
    val secondaryParts = buildList {
        add("\u2066${item.schoolNumber}\u2069")
        val via = item.viaGuardian
        if (item.matchedVia == "guardian_name" && via != null) {
            val rel = via.relationship?.let { stringResource(StudentLabels.relationship(it)) }.orEmpty()
            add(stringResource(R.string.students_via_name, rel, via.name))
        } else if (item.matchedVia == "guardian_phone" && via != null) {
            val rel = via.relationship?.let { stringResource(StudentLabels.relationship(it)) }.orEmpty()
            add(stringResource(R.string.students_via_phone, rel, via.name))
        } else if (item.primaryGuardian != null) {
            val g = item.primaryGuardian!!
            val rel = g.relationship?.let { stringResource(StudentLabels.relationship(it)) }.orEmpty()
            add(stringResource(R.string.students_row_guardian, rel, g.name))
        }
        item.attention.forEach { a -> add(stringResource(StudentLabels.attention(a))) }
    }
    MbListRow(
        primary = item.displayName,
        secondary = secondaryParts.joinToString(" · "),
        trailing = {
            MbStatusChip(
                kind = MbStatusKind.Neutral,
                label = stringResource(StudentLabels.status(item.status)),
            )
        },
        chevron = true,
        showDivider = false,
        onClick = onClick,
    )
}
