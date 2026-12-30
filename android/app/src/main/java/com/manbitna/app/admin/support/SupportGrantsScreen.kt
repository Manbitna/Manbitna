package com.manbitna.app.admin.support

import com.manbitna.app.ui.schoolDates
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.SchoolAccessRecord
import com.manbitna.app.R
import com.manbitna.app.followup.LocalRows
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataPhase
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.MbTokens
import kotlinx.coroutines.launch

/**
 * The school's side of operator access (053 US3): who opened the school, why, when and as whom,
 * and ending an open one at once. The school grants nothing.
 */
@Composable
internal fun SupportGrantsScreen(
    api: ManbitnaApi,
    source: QueueSource,
    membershipId: String,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var accesses by rememberKept("support-accesses") { mutableStateOf<List<SchoolAccessRecord>>(emptyList()) }
    var loading by remember { mutableStateOf(false) }
    var ended by remember { mutableStateOf(false) }
    var failure by rememberKept("support-failure") { mutableStateOf<Throwable?>(null) }
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }
    var endTarget by remember { mutableStateOf<SchoolAccessRecord?>(null) }

    fun load() =
        scope.launch {
            loading = true
            failure = null
            runCatching { api.schoolAccesses(membershipId) }
                .onSuccess { accesses = it }
                .onFailure { err -> failure = err }
            loading = false
        }

    LoadEffect("support-accesses", membershipId, failed = { failure != null }) { load().join() }

    val end = stringResource(R.string.support_end)
    val read = stringResource(R.string.support_level_read)
    val act = stringResource(R.string.support_level_act)
    val impersonated = stringResource(R.string.support_col_impersonated)
    val written = schoolDates()
    LocalRows(
        source, "/admin/support-grants/print", stringResource(R.string.support_title), stringResource(R.string.support_empty),
        rows = accesses.map { a ->
            // Already on the school's clock.
            val times = listOfNotNull(a.openedAt, a.endedAt).joinToString(" – ") { "${written.day(it.take(10))} ${isolate(written.digits.format(it.drop(11).take(5)))}" }
            val detail = listOfNotNull(
                if (a.level == "read") read else act,
                times,
                a.operatorEmail,
                a.impersonated?.let { "$impersonated: $it" },
            )
            MbDataRow(
                a.accessId, a.reason, detail.joinToString(" · "),
                chip = if (a.endedAt == null) {
                    MbDataChip(MbStatusKind.Late, stringResource(R.string.support_status_active))
                } else {
                    MbDataChip(MbStatusKind.Neutral, stringResource(R.string.support_status_ended))
                },
                menu = if (a.endedAt == null) listOf(MbDataAction(end, R.drawable.ic_x, danger = true) { endTarget = a }) else emptyList(),
            )
        },
        modifier = modifier,
        phase = when {
            accesses.isNotEmpty() -> MbDataPhase.Ready
            failure != null -> MbDataPhase.Failed
            loading -> MbDataPhase.Loading
            else -> MbDataPhase.Ready
        },
        onRetry = { load() },
        state = state,
        onState = { state = it },
        header = {
            Column(Modifier.padding(vertical = MbTokens.Space.s3), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                Text(stringResource(R.string.support_intro), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                if (ended) MbBanner(MbBannerKind.Success, stringResource(R.string.support_access_ended))
                failure?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
            }
        },
    )

    endTarget?.let { a ->
        MbDialog(
            title = end,
            body = stringResource(R.string.support_end_body),
            confirmLabel = end,
            destructive = true,
            onDismiss = { endTarget = null },
            onConfirm = {
                endTarget = null
                scope.launch {
                    failure = null
                    runCatching { api.endSchoolAccess(membershipId, a.accessId) }
                        .onSuccess {
                            ended = true
                            load()
                        }
                        .onFailure { err -> failure = err }
                }
            },
        )
    }
}
