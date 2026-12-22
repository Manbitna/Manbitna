package com.manbitna.app.home.family

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ChildSummary
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.home.studentRequest
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing

/**
 * Guardian home child chooser fed by 002's `guardian_children` (`GET /m/{membershipId}/children`,
 * 002 T067; US2-4, FR-020). Shows only children currently linked to the guardian.
 */
@Composable
fun FamilyHomeScreen(
    api: StudentsApi,
    membershipId: String,
    onOpenChild: (String) -> Unit,
    modifier: Modifier = Modifier,
    onBack: (() -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var children by rememberKept("family-children", membershipId) { mutableStateOf<List<ChildSummary>>(emptyList()) }
    var error by rememberKept("family-children-error", membershipId) { mutableStateOf<String?>(null) }
    var loading by rememberKept("family-children-loading", membershipId) { mutableStateOf(true) }

    LoadEffect("family-children", membershipId, failed = { error != null }) {
        when (val r = studentRequest { api.listChildren(membershipId) }) {
            is ApiResult.Ok -> { children = r.value; error = null }
            is ApiResult.Err -> error = r.problem.title
        }
        loading = false
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.android_family_records),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        MbSectionHeader(text = stringResource(R.string.section_child_chooser))
        if (error != null) MbBanner(kind = MbBannerKind.Error, text = error!!, modifier = Modifier.padding(space.s4))
        if (loading) {
            CircularProgressIndicator(Modifier.padding(space.s4))
        } else if (children.isEmpty() && error == null) {
            MbEmptyState(text = stringResource(R.string.empty_child_chooser))
        } else {
            LazyColumn(modifier = Modifier.weight(1f).fillMaxWidth()) {
                items(children, key = { it.studentId }) { child ->
                    MbListRow(
                        primary = child.name,
                        secondary = if (child.isPayer) stringResource(R.string.guardians_flag_payer) else null,
                        trailing = {
                            MbStatusChip(
                                kind = MbStatusKind.Neutral,
                                label = stringResource(
                                    if (child.status.isArchived) R.string.family_not_enrolled
                                    else StudentLabels.status(child.status),
                                ),
                            )
                        },
                        onClick = { onOpenChild(child.studentId) },
                    )
                }
            }
        }
    }
}
