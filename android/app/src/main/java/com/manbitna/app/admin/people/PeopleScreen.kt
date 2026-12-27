package com.manbitna.app.admin.people

import com.manbitna.app.ui.components.MbProfilePhotoPicker
import com.manbitna.app.ui.components.ProfilePhotoDraft
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.api.Invitation
import com.manbitna.api.Person
import com.manbitna.api.PersonMembership
import com.manbitna.app.R
import com.manbitna.app.home.DataListView
import com.manbitna.app.home.printBody
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.components.mbLtr
import com.manbitna.app.context.roleLabel
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.monthStyleOf
import com.manbitna.app.ui.failureRes
import com.manbitna.app.ui.theme.MbTokens
import java.time.DayOfWeek
import java.time.LocalDate

private val ALL_ROLES = listOf("director", "administrator", "teacher", "finance_officer", "guardian", "student")
private val ALL_GRANTS = listOf("manage_roles", "tuition", "salary_visibility", "contact_visibility", "cover_announcements")

/**
 * People and invitations administration screen (feature 001 T050, T062; FR-006, FR-007, FR-025).
 */
@Composable
fun PeopleAdminScreen(
    viewModel: PeopleViewModel,
    onManageMembership: (Person, PersonMembership) -> Unit,
    modifier: Modifier = Modifier,
    monthNames: String? = null,
    weekendDays: List<Int> = emptyList(),
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray = { _, _ -> ByteArray(0) },
) {
    val state by viewModel.state.collectAsState()
    var showCreateDialog by remember { mutableStateOf(false) }
    var inviteTarget by remember { mutableStateOf<Person?>(null) }
    var emailTarget by remember { mutableStateOf<Person?>(null) }
    var revokeTarget by remember { mutableStateOf<Invitation?>(null) }

    val data = viewModel.data
    val editEmail = stringResource(R.string.field_email)
    val inviteLabel = stringResource(R.string.invite_submit)
    val endRole = stringResource(R.string.membership_end_title)
    val needsEmail = stringResource(R.string.person_email_needed_hint)
    val mark = com.manbitna.app.home.rememberInsuranceMark("admin/people") { data.load() }
    val insuredLabel = com.manbitna.app.home.insuranceLabel(true)
    val uninsuredLabel = com.manbitna.app.home.insuranceLabel(false)
    val markLabel = stringResource(R.string.insurance_mark)
    val unmarkLabel = stringResource(R.string.insurance_unmark)
    // The staff is the default audience, for the mark as for the print.
    val audience = { body: org.json.JSONObject ->
        val chosen = body.getJSONObject("filters")
        if (!chosen.has("show") && !chosen.has("role")) chosen.put("show", "staff")
        body
    }
    val ids = data.page.items.map { it.personId }
    val write = com.manbitna.app.conversations.rememberWrite(ids, "guardian") + com.manbitna.app.conversations.rememberWrite(ids, "staff")
    val writeLabel = stringResource(R.string.conversations_write)
    val rows = data.page.items.map { person ->
        val roles = person.memberships.map { roleLabel(it.role) }.distinct()
        val current = person.memberships.firstOrNull { it.status == "active" } ?: person.memberships.firstOrNull { it.status == "invited" }
        val open = person.memberships.filter { it.status == "active" || it.status == "invited" }
        val ends = open.map { m -> roleLabel(m.role).let { role -> (if (open.size > 1) "$endRole · $role" else endRole) to m } }
        MbDataRow(
            id = person.personId,
            title = person.displayName,
            second = (listOfNotNull(person.insured?.let { if (it) insuredLabel else uninsuredLabel }) + roles + listOf(person.email?.takeIf { it.isNotBlank() }?.let(::mbLtr) ?: needsEmail)).joinToString(" · "),
            chip = (current?.status ?: person.memberships.firstOrNull()?.status)?.let { status ->
                membershipStatusLabel(status)?.let { label ->
                    MbDataChip(
                        when (status) {
                            "active" -> MbStatusKind.Present
                            "invited" -> MbStatusKind.Late
                            else -> MbStatusKind.Neutral
                        },
                        label,
                    )
                }
            },
            menu = listOf(MbDataAction(editEmail, R.drawable.ic_pencil) { emailTarget = person }) +
                listOfNotNull(
                    write[person.personId]?.let { MbDataAction(writeLabel, R.drawable.ic_message_circle, onClick = it) },
                    if (person.email.isNullOrBlank()) null else MbDataAction(inviteLabel, R.drawable.ic_mail) { inviteTarget = person },
                ) +
                ends.map { (label, m) -> MbDataAction(label, R.drawable.ic_log_out, danger = true) { onManageMembership(person, m) } } +
                listOfNotNull(
                    person.insured?.let { insured ->
                        MbDataAction(if (insured) unmarkLabel else markLabel, if (insured) R.drawable.ic_circle_minus else R.drawable.ic_shield_check) {
                            mark(audience(com.manbitna.app.home.oneForInsurance(person.personId).put("filters", org.json.JSONObject(data.state.filters))), !insured)
                        }
                    },
                ),
        )
    }
    val views = data.page.views.map { (key, count) ->
        val label = when (key) {
            "without-email" -> R.string.people_view_without_email
            "address-unset" -> R.string.people_view_address_unset
            "invited" -> R.string.people_view_invited
            else -> R.string.people_view_all
        }
        MbViewTab(key, stringResource(label), count)
    }
    val filters = listOf(
        MbDataFilter(
            "show", stringResource(R.string.people_filter_label),
            listOf(
                MbOption("guardians", stringResource(R.string.people_filter_guardians)),
                MbOption("students", stringResource(R.string.people_filter_students)),
                MbOption("all", stringResource(R.string.people_filter_all)),
            ),
            any = stringResource(R.string.people_filter_staff),
        ),
        MbDataFilter("role", stringResource(R.string.invite_role_label), ALL_ROLES.map { MbOption(it, roleLabel(it)) }),
        com.manbitna.app.home.insuranceFilter(),
    )

    Column(modifier = modifier.fillMaxSize()) {
        Column(
            modifier = Modifier.padding(horizontal = MbTokens.Space.s4),
            verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2),
        ) {
            Button(onClick = { showCreateDialog = true }) {
                Text(stringResource(R.string.people_add))
            }
            state.noticeCode?.let { code ->
                val res = when (code) {
                    "person_created" -> R.string.person_created
                    "invite_sent" -> R.string.invite_sent
                    "invite_queued" -> R.string.invite_queued
                    "invite_revoked" -> R.string.invite_revoked
                    "invite_resent" -> R.string.invite_resent
                    else -> R.string.saved_notice
                }
                Text(text = stringResource(res), color = MaterialTheme.colorScheme.primary)
            }
            if (state.errorTitle != null || state.failure != null) {
                // The school's own sentence, or a translated one when it sent none; never exception text.
                val why = state.errorTitle ?: state.failure?.let { stringResource(failureRes(it)) }.orEmpty()
                Text(text = why, color = MaterialTheme.colorScheme.error)
                state.fieldErrors.values.forEach { fieldErr ->
                    Text(text = fieldErr, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
                }
            }
            state.recentInvitations.forEach { inv ->
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(MbTokens.Space.s3)) {
                        Text(text = "${inv.email} · ${roleLabel(inv.role)}", style = MaterialTheme.typography.bodyLarge)
                        invitationStatusLabel(inv.status)?.let { label ->
                            Text(text = label, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                        if (inv.status == "pending" || inv.status == "queued") {
                            Row(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                                TextButton(onClick = { viewModel.resendInvitation(inv.invitationId) }) {
                                    Text(stringResource(R.string.invite_resend))
                                }
                                TextButton(onClick = { revokeTarget = inv }) {
                                    Text(stringResource(R.string.invite_revoke))
                                }
                            }
                        }
                    }
                }
            }
        }
        DataListView(
            name = "people-list",
            list = data,
            rows = rows,
            emptyText = stringResource(R.string.people_empty),
            print = { print("admin/people/print", audience(it)) },
            modifier = Modifier.weight(1f),
            views = views,
            searchLabel = stringResource(R.string.people_search_label),
            filters = filters,
            onOpen = { row -> emailTarget = data.page.items.firstOrNull { it.personId == row.id } },
            bulk = com.manbitna.app.home.insuranceBulk(mark) { audience(data.state.printBody()) },
        )
    }

    if (showCreateDialog) {
        CreatePersonDialog(
            onDismiss = { showCreateDialog = false },
            onSubmit = { ar, latin, email ->
                showCreateDialog = false
                viewModel.createPerson(ar, latin, email)
            },
        )
    }
    emailTarget?.let { person ->
        EditEmailDialog(
            initial = person.email.orEmpty(),
            onDismiss = { emailTarget = null },
            onSubmit = { email ->
                emailTarget = null
                viewModel.updateEmail(person.personId, email)
            },
        )
    }
    inviteTarget?.let { person ->
        InviteDialog(
            person = person,
            onDismiss = { inviteTarget = null },
            onSubmit = { role, grants, startsOn, endsOn, photo ->
                inviteTarget = null
                viewModel.invite(person.personId, role, grants, startsOn, endsOn, photo)
            },
            monthNames = monthNames,
            weekendDays = weekendDays,
        )
    }
    revokeTarget?.let { inv ->
        ReasonDialog(
            title = stringResource(R.string.invite_revoke),
            onDismiss = { revokeTarget = null },
            onSubmit = { reason ->
                revokeTarget = null
                viewModel.revokeInvitation(inv.invitationId, reason)
            },
        )
    }
}

@Composable
private fun CreatePersonDialog(
    onDismiss: () -> Unit,
    onSubmit: (String, String, String) -> Unit,
) {
    var nameAr by remember { mutableStateOf("") }
    var nameLatin by remember { mutableStateOf("") }
    var email by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.person_form_title)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                OutlinedTextField(
                    value = nameAr,
                    onValueChange = { nameAr = it },
                    label = { Text(stringResource(R.string.field_name_ar)) },
                    singleLine = true,
                )
                CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                    OutlinedTextField(
                        value = nameLatin,
                        onValueChange = { nameLatin = it },
                        label = { Text(stringResource(R.string.field_name_latin)) },
                        singleLine = true,
                    )
                    OutlinedTextField(
                        value = email,
                        onValueChange = { email = it },
                        label = { Text(stringResource(R.string.field_email)) },
                        singleLine = true,
                    )
                }
            }
        },
        confirmButton = {
            Button(
                onClick = { onSubmit(nameAr, nameLatin, email) },
                enabled = nameAr.isNotBlank() || nameLatin.isNotBlank(),
            ) {
                Text(stringResource(R.string.action_save))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}

@Composable
private fun EditEmailDialog(initial: String, onDismiss: () -> Unit, onSubmit: (String) -> Unit) {
    var email by remember { mutableStateOf(initial) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.field_email)) },
        text = {
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                OutlinedTextField(
                    value = email,
                    onValueChange = { email = it },
                    label = { Text(stringResource(R.string.field_email)) },
                    singleLine = true,
                )
            }
        },
        confirmButton = {
            Button(onClick = { onSubmit(email) }) { Text(stringResource(R.string.action_save)) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun InviteDialog(
    person: Person,
    onDismiss: () -> Unit,
    onSubmit: (String, List<String>, String?, String?, String?) -> Unit,
    monthNames: String? = null,
    weekendDays: List<Int> = emptyList(),
) {
    val photo = remember { ProfilePhotoDraft() }
    var role by rememberSaveable { mutableStateOf("teacher") }
    var grants by rememberSaveable { mutableStateOf(setOf<String>()) }
    // The dates are optional and chosen on a calendar in the school's language and digits, not typed.
    var startsOn by rememberSaveable { mutableStateOf<String?>(null) }
    var endsOn by rememberSaveable { mutableStateOf<String?>(null) }
    val start = startsOn?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    val end = endsOn?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    val pickerWeekend = remember(weekendDays) {
        weekendDays.mapNotNull { runCatching { DayOfWeek.of(it) }.getOrNull() }.toSet()
            .ifEmpty { setOf(DayOfWeek.FRIDAY, DayOfWeek.SATURDAY) }
    }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("${stringResource(R.string.invite_form_title)} · ${person.displayName}") },
        text = {
            // The dialog scrolls, so at 200% text its fields and calendar stay reachable (015 FR-034).
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2),
            ) {
                Text(stringResource(R.string.invite_role_label), style = MaterialTheme.typography.labelLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s1)) {
                    ALL_ROLES.forEach { r ->
                        FilterChip(
                            selected = role == r,
                            onClick = { role = r },
                            label = { Text(roleLabel(r)) },
                        )
                    }
                }
                if (role != "guardian") MbProfilePhotoPicker(photo)
                Text(stringResource(R.string.invite_initial_grants_label), style = MaterialTheme.typography.labelLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s1)) {
                    ALL_GRANTS.forEach { g ->
                        FilterChip(
                            selected = g in grants,
                            onClick = { grants = if (g in grants) grants - g else grants + g },
                            label = { Text(permissionLabel(g)) },
                        )
                    }
                }
                MbDatePicker(
                    label = stringResource(R.string.android_invite_start_date),
                    value = start,
                    onChange = { startsOn = it.toString() },
                    weekendDays = pickerWeekend,
                    monthStyle = monthStyleOf(monthNames),
                )
                if (start != null) {
                    TextButton(onClick = { startsOn = null }) { Text(stringResource(R.string.android_date_clear)) }
                }
                MbDatePicker(
                    label = stringResource(R.string.membership_end_date_label),
                    value = end,
                    onChange = { endsOn = it.toString() },
                    weekendDays = pickerWeekend,
                    monthStyle = monthStyleOf(monthNames),
                    error = stringResource(R.string.android_absence_error_order).takeIf { start != null && end != null && end.isBefore(start) },
                )
                if (end != null) {
                    TextButton(onClick = { endsOn = null }) { Text(stringResource(R.string.android_date_clear)) }
                }
            }
        },
        confirmButton = {
            Button(
                onClick = { onSubmit(role, grants.toList(), startsOn, endsOn, photo.jpeg.takeUnless { role == "guardian" }) },
                enabled = !photo.loading && (start == null || end == null || !end.isBefore(start)),
            ) {
                Text(stringResource(R.string.invite_submit))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}

/** An invitation's state in words; null for a state this version does not know, never the raw code. */
@Composable
private fun invitationStatusLabel(status: String): String? = when (status) {
    "pending" -> R.string.invite_status_pending
    "queued" -> R.string.invite_status_queued
    "accepted" -> R.string.invite_status_accepted
    "expired" -> R.string.invite_status_expired
    "revoked" -> R.string.invite_status_revoked
    else -> null
}?.let { stringResource(it) }

/** A role's state in words; null for a state this version does not know, never the raw code. */
@Composable
private fun membershipStatusLabel(status: String): String? = when (status) {
    "active" -> R.string.status_active
    "invited" -> R.string.status_invited
    "ended" -> R.string.status_ended
    else -> null
}?.let { stringResource(it) }

@Composable
fun permissionLabel(permission: String): String = stringResource(
    when (permission) {
        "manage_roles" -> R.string.permission_manage_roles
        "tuition" -> R.string.permission_tuition
        "salary_visibility" -> R.string.permission_salary_visibility
        "contact_visibility" -> R.string.permission_contact_visibility
        else -> R.string.permission_cover_announcements
    },
)

@Composable
fun ReasonDialog(title: String, onDismiss: () -> Unit, onSubmit: (String) -> Unit) {
    var reason by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            OutlinedTextField(
                value = reason,
                onValueChange = { reason = it },
                label = { Text(stringResource(R.string.field_reason_required)) },
                modifier = Modifier.fillMaxWidth(),
            )
        },
        confirmButton = {
            Button(
                onClick = { onSubmit(reason) },
                enabled = reason.trim().length >= 3,
            ) {
                Text(stringResource(R.string.action_confirm))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}
