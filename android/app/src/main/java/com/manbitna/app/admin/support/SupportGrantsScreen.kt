package com.manbitna.app.admin.support

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.ProblemException
import com.manbitna.api.SupportGrant
import com.manbitna.api.SupportGrantCreate
import com.manbitna.app.R
import com.manbitna.app.admin.people.ReasonDialog
import com.manbitna.app.ui.theme.MbTokens
import kotlinx.coroutines.launch
import java.time.Instant
import java.time.temporal.ChronoUnit

/**
 * Time-limited platform support grants screen (feature 001 T082; US7, FR-021, FR-022, FR-025).
 * The server enforces the 7-day cap, active operator check, and audit logging.
 */
@Composable
fun SupportGrantsScreen(
    api: ManbitnaApi,
    membershipId: String,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var grants by remember { mutableStateOf<List<SupportGrant>>(emptyList()) }
    var loading by remember { mutableStateOf(false) }
    var notice by remember { mutableStateOf<Int?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var showCreate by remember { mutableStateOf(false) }
    var revokeTarget by remember { mutableStateOf<SupportGrant?>(null) }

    fun load() {
        scope.launch {
            loading = true
            error = null
            runCatching { api.supportGrants(membershipId) }
                .onSuccess { grants = it }
                .onFailure { err -> error = (err as? ProblemException)?.problem?.title ?: err.message }
            loading = false
        }
    }

    LaunchedEffect(membershipId) { load() }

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
                    Button(onClick = { showCreate = true }) {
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
        error?.let { msg -> item(key = "error") { Text(msg, color = MaterialTheme.colorScheme.error) } }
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
                        text = "${g.startsAt} → ${g.endsAt}",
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

    if (showCreate) {
        CreateSupportGrantDialog(
            onDismiss = { showCreate = false },
            onSubmit = { operatorEmail, purpose, startsAt, endsAt ->
                showCreate = false
                scope.launch {
                    loading = true
                    error = null
                    notice = null
                    runCatching {
                        api.createSupportGrant(
                            membershipId,
                            SupportGrantCreate(operatorEmail.trim(), purpose.trim(), startsAt.trim(), endsAt.trim()),
                        )
                    }
                        .onSuccess {
                            notice = R.string.support_created
                            load()
                        }
                        .onFailure { err ->
                            error = (err as? ProblemException)?.problem?.title ?: err.message
                            loading = false
                        }
                }
            },
        )
    }

    revokeTarget?.let { g ->
        ReasonDialog(
            title = stringResource(R.string.support_revoke),
            onDismiss = { revokeTarget = null },
            onSubmit = { reason ->
                revokeTarget = null
                scope.launch {
                    loading = true
                    error = null
                    notice = null
                    runCatching { api.revokeSupportGrant(membershipId, g.supportGrantId, reason.trim()) }
                        .onSuccess {
                            notice = R.string.support_revoked
                            load()
                        }
                        .onFailure { err ->
                            error = (err as? ProblemException)?.problem?.title ?: err.message
                            loading = false
                        }
                }
            },
        )
    }
}

@Composable
private fun CreateSupportGrantDialog(
    onDismiss: () -> Unit,
    onSubmit: (operatorEmail: String, purpose: String, startsAt: String, endsAt: String) -> Unit,
) {
    val now = remember { Instant.now().truncatedTo(ChronoUnit.MINUTES) }
    var operatorEmail by remember { mutableStateOf("") }
    var purpose by remember { mutableStateOf("") }
    var startsAt by remember { mutableStateOf(now.toString()) }
    var endsAt by remember { mutableStateOf(now.plus(2, ChronoUnit.HOURS).toString()) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.support_submit)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                Text(stringResource(R.string.support_max_hint), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                    OutlinedTextField(
                        value = operatorEmail,
                        onValueChange = { operatorEmail = it },
                        label = { Text(stringResource(R.string.support_operator_label)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                OutlinedTextField(
                    value = purpose,
                    onValueChange = { purpose = it },
                    label = { Text(stringResource(R.string.support_purpose_label)) },
                    modifier = Modifier.fillMaxWidth(),
                )
                CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                    OutlinedTextField(
                        value = startsAt,
                        onValueChange = { startsAt = it },
                        label = { Text(stringResource(R.string.support_starts_label)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = endsAt,
                        onValueChange = { endsAt = it },
                        label = { Text(stringResource(R.string.support_ends_label)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        },
        confirmButton = {
            Button(
                onClick = { onSubmit(operatorEmail, purpose, startsAt, endsAt) },
                enabled = operatorEmail.isNotBlank() && purpose.trim().length >= 3,
            ) {
                Text(stringResource(R.string.support_submit))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}
