package com.manbitna.app.admin.memberships

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.Me
import com.manbitna.api.Person
import com.manbitna.api.PersonMembership
import com.manbitna.api.ProblemException
import com.manbitna.app.R
import com.manbitna.app.admin.people.ReasonDialog
import com.manbitna.app.context.roleLabel
import com.manbitna.app.ui.theme.MbTokens
import kotlinx.coroutines.launch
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
) {
    val scope = rememberCoroutineScope()
    var endsOn by remember { mutableStateOf(LocalDate.now().toString()) }
    var reason by remember { mutableStateOf("") }
    var loading by remember { mutableStateOf(false) }
    var notice by remember { mutableStateOf<Int?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var showEndSessions by remember { mutableStateOf(false) }

    Column(
        modifier = modifier
            .fillMaxSize()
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

        notice?.let { res -> Text(stringResource(res), color = MaterialTheme.colorScheme.primary) }
        error?.let { msg -> Text(msg, color = MaterialTheme.colorScheme.error) }

        Card(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.padding(MbTokens.Space.s4), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                Text(stringResource(R.string.membership_end_title), style = MaterialTheme.typography.titleMedium)
                CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                    OutlinedTextField(
                        value = endsOn,
                        onValueChange = { endsOn = it },
                        label = { Text(stringResource(R.string.membership_end_date_label)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                OutlinedTextField(
                    value = reason,
                    onValueChange = { reason = it },
                    label = { Text(stringResource(R.string.membership_end_reason_label)) },
                    modifier = Modifier.fillMaxWidth(),
                )
                Button(
                    onClick = {
                        scope.launch {
                            loading = true
                            error = null
                            notice = null
                            runCatching { api.endMembership(actorMembershipId, target.membershipId, endsOn.trim(), reason.trim()) }
                                .onSuccess {
                                    notice = R.string.membership_ended
                                    onDone()
                                }
                                .onFailure { err ->
                                    error = (err as? ProblemException)?.problem?.title ?: err.message
                                }
                            loading = false
                        }
                    },
                    enabled = !loading && reason.trim().length >= 3,
                    colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.error),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(stringResource(R.string.membership_end_submit))
                }
            }
        }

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
                    error = null
                    notice = null
                    runCatching { api.endMemberSessions(actorMembershipId, target.membershipId, sessionReason.trim()) }
                        .onSuccess { notice = R.string.end_sessions_done }
                        .onFailure { err -> error = (err as? ProblemException)?.problem?.title ?: err.message }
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
) {
    var language by remember(me) { mutableStateOf(me.preferredLanguage) }
    var appearance by remember(me) { mutableStateOf(me.appearance) }
    var confirmSignOutAll by remember { mutableStateOf(false) }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        Text(stringResource(R.string.account_title), style = MaterialTheme.typography.headlineMedium)
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
            Text(me.email, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        errorTitle?.let { msg -> Text(msg, color = MaterialTheme.colorScheme.error) }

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
                Button(
                    onClick = { onSavePreferences(language, appearance) },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(stringResource(R.string.action_save))
                }
            }
        }

        OutlinedButton(onClick = { onSignOut(false) }, modifier = Modifier.fillMaxWidth()) {
            Text(stringResource(R.string.action_sign_out))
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
