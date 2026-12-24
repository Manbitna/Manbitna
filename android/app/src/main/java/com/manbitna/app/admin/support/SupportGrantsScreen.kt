package com.manbitna.app.admin.support

import com.manbitna.app.followup.LocalRows
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataPhase
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.home.NoPull
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.activity.compose.BackHandler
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
import com.manbitna.api.SupportGrant
import com.manbitna.api.SupportGrantCreate
import com.manbitna.app.R
import com.manbitna.app.admin.people.ReasonDialog
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatMoment
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.uiLanguage
import kotlinx.coroutines.launch
import java.time.ZoneId

/**
 * Time-limited platform support grants screen (feature 001 T082; US7, FR-021, FR-022, FR-025).
 * The server enforces the 7-day cap, active operator check, and audit logging. Granting access is
 * a form on this page (015 FR-041): the window is chosen in the school's time zone, and a refusal
 * leaves the form as it was.
 */
@Composable
internal fun SupportGrantsScreen(
    api: ManbitnaApi,
    source: QueueSource,
    membershipId: String,
    modifier: Modifier = Modifier,
    timeZone: String? = null,
    monthNames: String? = null,
    weekendDays: List<Int> = emptyList(),
) {
    val scope = rememberCoroutineScope()
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    val schoolZone = remember(timeZone) {
        timeZone?.let { runCatching { ZoneId.of(it) }.getOrNull() } ?: ZoneId.systemDefault()
    }
    val zone = schoolZone.id
    var grants by rememberKept("support-grants") { mutableStateOf<List<SupportGrant>>(emptyList()) }
    var loading by remember { mutableStateOf(false) }
    var notice by remember { mutableStateOf<Int?>(null) }
    var failure by rememberKept("support-failure") { mutableStateOf<Throwable?>(null) }
    var showCreate by rememberSaveable { mutableStateOf(false) }
    var creating by remember { mutableStateOf(false) }
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }
    var createFailure by remember { mutableStateOf<Throwable?>(null) }
    var revokeTarget by remember { mutableStateOf<SupportGrant?>(null) }

    fun load() =
        scope.launch {
            loading = true
            failure = null
            runCatching { api.supportGrants(membershipId) }
                .onSuccess { grants = it }
                .onFailure { err -> failure = err }
            loading = false
        }

    LoadEffect("support-grants", membershipId, failed = { failure != null }) { load().join() }

    // The form takes the page; Back (or Cancel) returns to the list.
    BackHandler(enabled = showCreate && !creating) {
        showCreate = false
        createFailure = null
    }
    if (showCreate) {
        NoPull()
        CreateSupportGrantForm(
            zone = schoolZone,
            submitting = creating,
            failure = createFailure,
            onCancel = {
                showCreate = false
                createFailure = null
            },
            onSubmit = { operatorEmail, purpose, window ->
                scope.launch {
                    creating = true
                    createFailure = null
                    runCatching {
                        api.createSupportGrant(
                            membershipId,
                            SupportGrantCreate(operatorEmail, purpose, window.startsAt.toString(), window.endsAt.toString()),
                        )
                    }
                        .onSuccess {
                            showCreate = false
                            notice = R.string.support_created
                            load()
                        }
                        // The form stays, with everything entered, and the refusal is shown on it.
                        .onFailure { err -> createFailure = err }
                    creating = false
                }
            },
            modifier = modifier,
            monthNames = monthNames,
            weekendDays = weekendDays,
        )
        return
    }

    val revoke = stringResource(R.string.support_revoke)
    LocalRows(
        source, "/admin/support-grants/print", stringResource(R.string.support_title), stringResource(R.string.support_empty),
        rows = grants.map { g ->
            // The window as moments in the school's language, zone and digits, not as ISO text.
            val window = listOf(g.startsAt, g.endsAt).joinToString(" – ") { formatMoment(it, zone, language, monthNames, digits) }
            MbDataRow(
                g.supportGrantId, g.operatorName, "${g.purpose} · $window",
                chip = when (g.status) {
                    "active" -> MbDataChip(MbStatusKind.Present, stringResource(R.string.support_status_active))
                    "revoked" -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.support_status_revoked))
                    else -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.support_status_expired))
                },
                menu = if (g.status == "active") listOf(MbDataAction(revoke, R.drawable.ic_x, danger = true) { revokeTarget = g }) else emptyList(),
            )
        },
        modifier = modifier,
        phase = when {
            grants.isNotEmpty() -> MbDataPhase.Ready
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
                MbButton(
                    stringResource(R.string.support_submit), { notice = null; createFailure = null; showCreate = true },
                    variant = MbButtonVariant.Secondary, icon = R.drawable.ic_plus,
                )
                notice?.let { MbBanner(MbBannerKind.Success, stringResource(it)) }
                failure?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
            }
        },
    )

    revokeTarget?.let { g ->
        ReasonDialog(
            title = stringResource(R.string.support_revoke),
            onDismiss = { revokeTarget = null },
            onSubmit = { reason ->
                revokeTarget = null
                scope.launch {
                    loading = true
                    failure = null
                    notice = null
                    runCatching { api.revokeSupportGrant(membershipId, g.supportGrantId, reason.trim()) }
                        .onSuccess {
                            notice = R.string.support_revoked
                            load()
                        }
                        .onFailure { err ->
                            failure = err
                            loading = false
                        }
                }
            },
        )
    }
}
