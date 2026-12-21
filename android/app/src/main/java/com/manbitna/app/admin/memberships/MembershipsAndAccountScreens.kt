package com.manbitna.app.admin.memberships

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.Me
import com.manbitna.api.Person
import com.manbitna.api.PersonMembership
import com.manbitna.app.R
import com.manbitna.app.admin.people.ReasonDialog
import com.manbitna.app.context.roleLabel
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.monthStyleOf
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.theme.MbTokens
import kotlinx.coroutines.launch
import java.time.DayOfWeek
import java.time.LocalDate

/**
 * End role and end all sessions screen for a target membership (feature 001 T074; US5, FR-018, FR-019).
 * Refusal to remove the last manager shows the server's Arabic `last_manager` message directly.
 */
@Composable
fun ManageMembershipScreen(
    api: ManbitnaApi,
    actorMembershipId: String,
    person: Person,
    target: PersonMembership,
    onDone: () -> Unit,
    modifier: Modifier = Modifier,
    monthNames: String? = null,
    weekendDays: List<Int> = emptyList(),
) {
    val scope = rememberCoroutineScope()
    // The end date is chosen on a calendar in the school's language and digits, not typed as `2026-12-04`.
    var endsOn by rememberSaveable { mutableStateOf(LocalDate.now().toString()) }
    var reason by rememberSaveable { mutableStateOf("") }
    var loading by remember { mutableStateOf(false) }
    var notice by remember { mutableStateOf<Int?>(null) }
    // What went wrong with the end-role request, and with the end-sessions request, each beside its own button.
    var endFailure by remember { mutableStateOf<Throwable?>(null) }
    var sessionsFailure by remember { mutableStateOf<Throwable?>(null) }
    var showEndSessions by rememberSaveable { mutableStateOf(false) }
    val endDate = runCatching { LocalDate.parse(endsOn) }.getOrNull()
    val pickerWeekend = remember(weekendDays) {
        weekendDays.mapNotNull { runCatching { DayOfWeek.of(it) }.getOrNull() }.toSet()
            .ifEmpty { setOf(DayOfWeek.FRIDAY, DayOfWeek.SATURDAY) }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .imePadding()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        Text(
            text = "${person.displayName} · ${roleLabel(target.role)}",
            style = MaterialTheme.typography.titleMedium,
        )
        Text(
            text = stringResource(R.string.membership_end_warning),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                Text(stringResource(R.string.membership_end_title), style = MaterialTheme.typography.titleMedium)
                MbDatePicker(
                    label = stringResource(R.string.membership_end_date_label),
                    value = endDate,
                    onChange = { endsOn = it.toString() },
                    weekendDays = pickerWeekend,
                    monthStyle = monthStyleOf(monthNames),
                )
                OutlinedTextField(
                    value = reason,
                    onValueChange = { reason = it },
                    label = { Text(stringResource(R.string.membership_end_reason_label)) },
                    modifier = Modifier.fillMaxWidth(),
                )
                // The outcome sits right above the button that caused it. The school's refusal (for
                // example the last manager) is its own localized sentence; anything else is translated here.
                endFailure?.let { Text(failureText(it), color = MaterialTheme.colorScheme.error) }
                Button(
                    onClick = {
                        scope.launch {
                            loading = true
                            endFailure = null
                            sessionsFailure = null
                            notice = null
                            runCatching { api.endMembership(actorMembershipId, target.membershipId, endsOn.trim(), reason.trim()) }
                                .onSuccess {
                                    notice = R.string.membership_ended
                                    onDone()
                                }
                                .onFailure { err -> endFailure = err }
                            loading = false
                        }
                    },
                    enabled = !loading && endDate != null && reason.trim().length >= 3,
                    colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.error),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(stringResource(R.string.membership_end_submit))
                }
            }
        }

        notice?.let { res -> Text(stringResource(res), color = MaterialTheme.colorScheme.primary) }
        sessionsFailure?.let { Text(failureText(it), color = MaterialTheme.colorScheme.error) }
        OutlinedButton(
            onClick = { showEndSessions = true },
            enabled = !loading,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text(stringResource(R.string.end_sessions_action))
        }
    }

    if (showEndSessions) {
        ReasonDialog(
            title = stringResource(R.string.end_sessions_action),
            onDismiss = { showEndSessions = false },
            onSubmit = { sessionReason ->
                showEndSessions = false
                scope.launch {
                    loading = true
                    endFailure = null
                    sessionsFailure = null
                    notice = null
                    runCatching { api.endMemberSessions(actorMembershipId, target.membershipId, sessionReason.trim()) }
                        .onSuccess { notice = R.string.end_sessions_done }
                        .onFailure { err -> sessionsFailure = err }
                    loading = false
                }
            },
        )
    }
}

/**
 * Signed-in person's account screen: language preference, appearance, sign out, and sign out of all devices
 * (feature 001 T074; FR-010, 009 FR-019).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun AccountScreen(
    me: Me,
    errorTitle: String?,
    onSavePreferences: (language: String?, appearance: String?) -> Unit,
    onSignOut: (allDevices: Boolean) -> Unit,
    modifier: Modifier = Modifier,
    signOutAllUnconfirmed: Boolean = false,
    onNotificationPreferences: () -> Unit = {},
) {
    var language by rememberSaveable(me) { mutableStateOf(me.preferredLanguage) }
    var appearance by rememberSaveable(me) { mutableStateOf(me.appearance) }
    var saveRequested by rememberSaveable { mutableStateOf(false) }
    var confirmSignOutAll by rememberSaveable { mutableStateOf(false) }
    // Saved is what the account now holds: the choices on screen are the ones the school returned.
    val saved = saveRequested && errorTitle == null && language == me.preferredLanguage && appearance == me.appearance

    // The account scrolls, so at 200% text the save and sign-out actions stay reachable (015 FR-034).
    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        Text(stringResource(R.string.account_title), style = MaterialTheme.typography.headlineMedium)
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
            Text(me.email, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        if (!saveRequested) errorTitle?.let { msg -> Text(msg, color = MaterialTheme.colorScheme.error) }

        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                Text(stringResource(R.string.account_preferences_title), style = MaterialTheme.typography.titleMedium)
                Text(stringResource(R.string.account_language), style = MaterialTheme.typography.labelLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                    listOf(
                        null to R.string.language_default,
                        "ar" to R.string.language_ar,
                        "fr" to R.string.language_fr,
                        "en" to R.string.language_en,
                    ).forEach { (code, res) ->
                        FilterChip(
                            selected = language == code,
                            onClick = { language = code },
                            label = { Text(stringResource(res)) },
                        )
                    }
                }
                Text(stringResource(R.string.account_appearance), style = MaterialTheme.typography.labelLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                    listOf(
                        "system" to R.string.appearance_system,
                        "light" to R.string.appearance_light,
                        "dark" to R.string.appearance_dark,
                    ).forEach { (mode, res) ->
                        FilterChip(
                            selected = appearance == mode,
                            onClick = { appearance = mode },
                            label = { Text(stringResource(res)) },
                        )
                    }
                }
                Spacer(Modifier.height(MbTokens.Space.s1))
                // The outcome of the save sits right above the button that caused it (015 FR-041).
                if (saveRequested) {
                    when {
                        errorTitle != null -> Text(errorTitle, color = MaterialTheme.colorScheme.error)
                        saved -> Text(stringResource(R.string.account_preferences_saved), color = MaterialTheme.colorScheme.primary)
                    }
                }
                Button(
                    onClick = {
                        saveRequested = true
                        onSavePreferences(language, appearance)
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(stringResource(R.string.action_save))
                }
            }
        }

        Card(modifier = Modifier.fillMaxWidth()) {
            MbListRow(
                primary = stringResource(R.string.inbox_alert_preferences),
                icon = R.drawable.ic_bell,
                chevron = true,
                showDivider = false,
                onClick = onNotificationPreferences,
            )
        }

        OutlinedButton(onClick = { onSignOut(false) }, modifier = Modifier.fillMaxWidth()) {
            Text(stringResource(R.string.action_sign_out))
        }
        if (signOutAllUnconfirmed) {
            Text(stringResource(R.string.offline_signout_all_unconfirmed), color = MaterialTheme.colorScheme.error)
        }
        Button(
            onClick = { confirmSignOutAll = true },
            colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.error),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text(stringResource(R.string.action_sign_out_all))
        }
    }

    if (confirmSignOutAll) {
        AlertDialog(
            onDismissRequest = { confirmSignOutAll = false },
            title = { Text(stringResource(R.string.action_sign_out_all)) },
            text = { Text(stringResource(R.string.account_sign_out_all_confirm)) },
            confirmButton = {
                Button(onClick = {
                    confirmSignOutAll = false
                    onSignOut(true)
                }) {
                    Text(stringResource(R.string.action_confirm))
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmSignOutAll = false }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }
}
