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
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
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
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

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
                // Grants go to staff; every page, or a holder further down would read as unknown.
                val p = buildList {
                    var cursor: String? = null
                    do {
                        val page = api.peopleList(membershipId, buildMap { put("show", "staff"); cursor?.let { put("cursor", it) } })
                        addAll(page.items)
                        cursor = page.nextCursor
                    } while (cursor != null && size < 2000)
                }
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
        CreateGrantSheet(
            holders = remember(people) { grantHolders(people) },
            onDismiss = { showCreate = false },
            create = { target, permission, reason ->
                api.createGrant(membershipId, GrantCreate(target, permission, reason.trim()))
                showCreate = false
                notice = R.string.grant_created
                load()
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

/** Someone a permission can be given to, and the permissions that mean something for their role. */
internal data class GrantHolder(val membershipId: String, val name: String, val role: String, val permissions: List<String>)

/** 057 FR-016: only the roles in force that at least one permission applies to, by name. */
internal fun grantHolders(people: List<Person>): List<GrantHolder> = people
    .flatMap { p ->
        p.memberships.filter { it.status == "active" && it.applicablePermissions.isNotEmpty() }
            .map { GrantHolder(it.membershipId, p.displayName, it.role, it.applicablePermissions) }
    }
    .sortedWith(compareBy(java.text.Collator.getInstance(java.util.Locale.forLanguageTag("ar"))) { it.name })

/** Who, which permission and why. A refusal is shown above the button and nothing typed is lost. */
@Composable
internal fun CreateGrantSheet(
    holders: List<GrantHolder>,
    onDismiss: () -> Unit,
    create: suspend (membershipId: String, permission: String, reason: String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var holderId by rememberSaveable { mutableStateOf<String?>(null) }
    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    var reason by rememberSaveable { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    val holder = holders.firstOrNull { it.membershipId == holderId }
    // Changing the person keeps the permission while it still applies.
    val permission = chosen?.takeIf { it in holder?.permissions.orEmpty() }

    MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.grant_add)) {
        Column(Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3)) {
            MbSelect(
                options = holders.map { MbOption(it.membershipId, "${it.name} · ${roleLabel(it.role)}") },
                selectedId = holderId, onSelect = { holderId = it }, label = stringResource(R.string.grant_holder_label),
            )
            if (holder != null) MbSelect(
                options = holder.permissions.map { MbOption(it, permissionLabel(it)) },
                selectedId = permission, onSelect = { chosen = it }, label = stringResource(R.string.grant_permission_label),
            )
            MbTextArea(reason, { reason = it }, stringResource(R.string.grant_reason_label))
            failure?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
            MbButton(
                stringResource(R.string.grant_submit),
                {
                    if (holderId != null && permission != null) scope.launch {
                        saving = true
                        failure = null
                        try {
                            create(holderId!!, permission, reason)
                        } catch (cancelled: CancellationException) {
                            throw cancelled
                        } catch (error: Exception) {
                            failure = error
                        } finally {
                            saving = false
                        }
                    }
                },
                Modifier.fillMaxWidth(), loading = saving, enabled = !saving && permission != null && reason.trim().length >= 3,
            )
        }
    }
}
