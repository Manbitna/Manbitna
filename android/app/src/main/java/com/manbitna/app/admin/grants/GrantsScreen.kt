package com.manbitna.app.admin.grants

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
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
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
internal fun GrantsScreen(
    api: ManbitnaApi,
    source: QueueSource,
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
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }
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

    val revoke = stringResource(R.string.grant_revoke)
    LocalRows(
        source, "/admin/grants/print", stringResource(R.string.grants_title), stringResource(R.string.grants_empty),
        rows = grants.map { grant ->
            val status = grant.state ?: if (grant.revokedAt == null) "active" else "revoked"
            val holder = holders[grant.membershipId]?.let { (name, role) -> "$name (${roleLabel(role)})" } ?: stringResource(R.string.audit_actor_unknown)
            MbDataRow(
                grant.grantId, permissionLabel(grant.permission), listOfNotNull(holder, grant.reason).joinToString(" · "),
                chip = when (status) {
                    "expired" -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.grant_state_expired))
                    "revoked" -> MbDataChip(MbStatusKind.Neutral, stringResource(R.string.grant_state_revoked))
                    else -> MbDataChip(MbStatusKind.Present, stringResource(R.string.grant_state_active))
                },
                menu = if (status == "active" && grant.revokedAt == null) listOf(MbDataAction(revoke, R.drawable.ic_x, danger = true) { revokeTarget = grant }) else emptyList(),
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
                MbButton(stringResource(R.string.grant_add), { showCreate = true }, variant = MbButtonVariant.Secondary, icon = R.drawable.ic_plus)
                notice?.let { MbBanner(MbBannerKind.Success, stringResource(it)) }
                failure?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
            }
        },
    )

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
