package com.manbitna.app.guardians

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
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.GuardianSummary
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.launch

/** Guardian search & directory screen (002 T066; FR-009, FR-012). */
@Composable
fun GuardianListScreen(
    api: StudentsApi,
    membershipId: String,
    hasContactVisibility: Boolean,
    onOpenGuardian: (String) -> Unit,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var query by rememberKept("guardians-query") { mutableStateOf("") }
    var items by rememberKept("guardians") { mutableStateOf<List<GuardianSummary>>(emptyList()) }
    var nextCursor by rememberKept("guardians-next") { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }
    var error by rememberKept("guardians-error") { mutableStateOf<String?>(null) }

    suspend fun load(q: String = query, cursor: String? = null) {
        loading = true
        error = null
        val r = studentRequest { api.listGuardians(membershipId, q = q.trim().ifEmpty { null }, cursor = cursor, limit = 25) }
        if (q != query) return
        when (r) {
            is ApiResult.Ok -> {
                items = if (cursor == null) r.value.items else items + r.value.items
                nextCursor = r.value.nextCursor
                loading = false
            }
            is ApiResult.Err -> {
                error = r.problem.title
                loading = false
            }
        }
    }

    LoadEffect("guardians", query, failed = { error != null }) {
        if (query.isNotBlank()) kotlinx.coroutines.delay(300)
        load(query)
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.guardians_directory_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        MbSearchField(
            query = query,
            onQueryChange = { query = it },
            label = stringResource(
                if (hasContactVisibility) R.string.guardians_directory_search_label_contact
                else R.string.guardians_directory_search_label,
            ),
            loading = loading,
            clearLabel = stringResource(R.string.action_close),
            modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
        )
        if (error != null) MbBanner(kind = MbBannerKind.Error, text = error!!, modifier = Modifier.padding(space.s4))
        if (items.isEmpty() && !loading) {
            MbEmptyState(text = stringResource(R.string.guardians_directory_empty))
        } else {
            LazyColumn(modifier = Modifier.weight(1f).fillMaxWidth()) {
                items(items, key = { it.guardianId }) { g ->
                    val secondaryParts = buildList {
                        add(pluralStringResource(R.plurals.guardians_children_count, g.childrenCount, g.childrenCount))
                        if (hasContactVisibility && !g.phoneDisplay.isNullOrEmpty()) {
                            add("\u2066${g.phoneDisplay}\u2069")
                        }
                    }
                    MbListRow(
                        primary = g.displayName,
                        secondary = secondaryParts.joinToString(" · "),
                        trailing = {
                            MbStatusChip(
                                kind = MbStatusKind.Neutral,
                                label = stringResource(
                                    if (g.identityVerified) R.string.guardians_identity_verified
                                    else R.string.guardians_identity_unverified,
                                ),
                            )
                        },
                        onClick = { onOpenGuardian(g.guardianId) },
                    )
                }
                if (nextCursor != null) {
                    item {
                        MbButton(
                            text = stringResource(R.string.students_more),
                            variant = MbButtonVariant.Secondary,
                            size = MbButtonSize.Wide,
                            onClick = { if (!loading) scope.launch { load(query, nextCursor) } },
                            modifier = Modifier.padding(space.s4),
                        )
                    }
                }
            }
        }
    }
}
