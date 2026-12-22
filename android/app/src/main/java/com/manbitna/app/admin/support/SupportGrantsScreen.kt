package com.manbitna.app.admin.support

import com.manbitna.app.home.NoPull
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
fun SupportGrantsScreen(
    api: ManbitnaApi,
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

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        item(key = "intro") {
            Column(verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(stringResource(R.string.support_title), style = MaterialTheme.typography.titleMedium)
                    Button(onClick = {
                        notice = null
                        createFailure = null
                        showCreate = true
                    }) {
                        Text(stringResource(R.string.support_submit))
                    }
                }
                Text(
                    stringResource(R.string.support_intro),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        notice?.let { res -> item(key = "notice") { Text(stringResource(res), color = MaterialTheme.colorScheme.primary) } }
        failure?.let { err -> item(key = "error") { Text(failureText(err), color = MaterialTheme.colorScheme.error) } }
        if (loading && grants.isEmpty()) {
            item(key = "loading") { CircularProgressIndicator() }
        }
        if (!loading && grants.isEmpty()) {
            item(key = "empty") { Text(stringResource(R.string.support_empty)) }
        }
        items(grants, key = { it.supportGrantId }) { g ->
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s1)) {
                    Text(g.operatorName, style = MaterialTheme.typography.titleMedium)
                    Text(g.purpose, style = MaterialTheme.typography.bodyMedium)
                    Text(
                        // The window as moments in the school's language, zone and digits, not as ISO text.
                        text = "${formatMoment(g.startsAt, zone, language, monthNames, digits)} → ${formatMoment(g.endsAt, zone, language, monthNames, digits)}",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    val statusRes = when (g.status) {
                        "active" -> R.string.support_status_active
                        "revoked" -> R.string.support_status_revoked
                        else -> R.string.support_status_expired
                    }
                    Text(stringResource(statusRes), style = MaterialTheme.typography.labelSmall)
                    if (g.status == "active") {
                        TextButton(onClick = { revokeTarget = g }) {
                            Text(stringResource(R.string.support_revoke))
                        }
                    }
                }
            }
        }
    }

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
