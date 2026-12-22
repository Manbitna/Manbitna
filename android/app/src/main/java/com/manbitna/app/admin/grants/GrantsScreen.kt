package com.manbitna.app.admin.grants

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.Grant
import com.manbitna.api.GrantCreate
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.Person
import com.manbitna.app.R
import com.manbitna.app.admin.people.ReasonDialog
import com.manbitna.app.admin.people.permissionLabel
import com.manbitna.app.context.roleLabel
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.theme.MbTokens
import kotlinx.coroutines.launch

private val SENSITIVE_PERMISSIONS = listOf(
    "tuition",
    "salary_visibility",
    "contact_visibility",
    "cover_announcements",
    "manage_roles",
)

/** Sensitive permission grants administration screen (feature 001 T078; US6, FR-017, FR-020, FR-025). */
@Composable
fun GrantsScreen(
    api: ManbitnaApi,
    membershipId: String,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var grants by rememberKept("grants") { mutableStateOf<List<Grant>>(emptyList()) }
    var people by rememberKept("grants-people") { mutableStateOf<List<Person>>(emptyList()) }
    var loading by remember { mutableStateOf(false) }
    var notice by remember { mutableStateOf<Int?>(null) }
    var failure by rememberKept("grants-failure") { mutableStateOf<Throwable?>(null) }
    var showCreate by remember { mutableStateOf(false) }
    var revokeTarget by remember { mutableStateOf<Grant?>(null) }

    fun load() =
        scope.launch {
            loading = true
            failure = null
            runCatching {
                val g = api.grants(membershipId)
                val p = api.people(membershipId).items
                g to p
            }
                .onSuccess { (g, p) -> grants = g; people = p }
                .onFailure { err -> failure = err }
            loading = false
        }

    LoadEffect("grants", membershipId, failed = { failure != null }) { load().join() }

    // Who holds a grant: their name and role, the role in words (never the raw code or an id).
    val holders = remember(people) {
        people.flatMap { p -> p.memberships.map { m -> m.membershipId to (p.displayName to m.role) } }.toMap()
    }

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        item(key = "header") {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(stringResource(R.string.grants_title), style = MaterialTheme.typography.titleMedium)
                Button(onClick = { showCreate = true }) {
                    Text(stringResource(R.string.grant_add))
                }
            }
        }
        notice?.let { res -> item(key = "notice") { Text(stringResource(res), color = MaterialTheme.colorScheme.primary) } }
        failure?.let { err -> item(key = "error") { Text(failureText(err), color = MaterialTheme.colorScheme.error) } }
        if (loading && grants.isEmpty()) {
            item(key = "loading") { CircularProgressIndicator() }
        }
        if (!loading && grants.isEmpty()) {
            item(key = "empty") { Text(stringResource(R.string.grants_empty)) }
        }
        items(grants, key = { it.grantId }) { grant ->
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s1)) {
                    Text(permissionLabel(grant.permission), style = MaterialTheme.typography.titleMedium)
                    Text(
                        text = holders[grant.membershipId]?.let { (name, role) -> "$name (${roleLabel(role)})" }
                            ?: stringResource(R.string.audit_actor_unknown),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    grant.reason?.let { r -> Text(r, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                    val stateRes = when (grant.state ?: if (grant.revokedAt == null) "active" else "revoked") {
                        "expired" -> R.string.grant_state_expired
                        "revoked" -> R.string.grant_state_revoked
                        else -> R.string.grant_state_active
                    }
                    Text(
                        text = stringResource(stateRes),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    if (grant.revokedAt == null && grant.state != "revoked" && grant.state != "expired") {
                        TextButton(onClick = { revokeTarget = grant }) {
                            Text(stringResource(R.string.grant_revoke))
                        }
                    }
                }
            }
        }
    }

    if (showCreate) {
        CreateGrantDialog(
            people = people,
            onDismiss = { showCreate = false },
            onSubmit = { targetMembershipId, permission, reason ->
                showCreate = false
                scope.launch {
                    loading = true
                    failure = null
                    notice = null
                    runCatching { api.createGrant(membershipId, GrantCreate(targetMembershipId, permission, reason.trim())) }
                        .onSuccess {
                            notice = R.string.grant_created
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

    revokeTarget?.let { grant ->
        ReasonDialog(
            title = stringResource(R.string.grant_revoke),
            onDismiss = { revokeTarget = null },
            onSubmit = { reason ->
                revokeTarget = null
                scope.launch {
                    loading = true
                    failure = null
                    notice = null
                    runCatching { api.revokeGrant(membershipId, grant.grantId, reason.trim()) }
                        .onSuccess {
                            notice = R.string.grant_revoked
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

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CreateGrantDialog(
    people: List<Person>,
    onDismiss: () -> Unit,
    onSubmit: (membershipId: String, permission: String, reason: String) -> Unit,
) {
    val activeMemberships = remember(people) {
        people.flatMap { p ->
            p.memberships.filter { it.status == "active" }.map { m -> Triple(m.membershipId, p.displayName, m.role) }
        }
    }
    var selectedMembership by remember(activeMemberships) { mutableStateOf(activeMemberships.firstOrNull()?.first.orEmpty()) }
    var permission by remember { mutableStateOf("tuition") }
    var reason by remember { mutableStateOf("") }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.grant_add)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                Text(stringResource(R.string.grant_holder_label), style = MaterialTheme.typography.labelLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s1)) {
                    activeMemberships.forEach { (id, name, role) ->
                        FilterChip(
                            selected = selectedMembership == id,
                            onClick = { selectedMembership = id },
                            label = { Text("$name · ${roleLabel(role)}") },
                        )
                    }
                }
                Text(stringResource(R.string.grant_permission_label), style = MaterialTheme.typography.labelLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s1)) {
                    SENSITIVE_PERMISSIONS.forEach { perm ->
                        FilterChip(
                            selected = permission == perm,
                            onClick = { permission = perm },
                            label = { Text(permissionLabel(perm)) },
                        )
                    }
                }
                OutlinedTextField(
                    value = reason,
                    onValueChange = { reason = it },
                    label = { Text(stringResource(R.string.grant_reason_label)) },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            Button(
                onClick = { onSubmit(selectedMembership, permission, reason) },
                enabled = selectedMembership.isNotBlank() && reason.trim().length >= 3,
            ) {
                Text(stringResource(R.string.grant_submit))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}
