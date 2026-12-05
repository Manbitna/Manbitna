package com.manbitna.app.auth

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.app.R
import com.manbitna.app.ui.failureRes
import com.manbitna.app.ui.theme.MbTokens

/**
 * Sign-in and invitation App Link screens (feature 001 T049; US1).
 * Uses only Fluent-exported string resources (`R.string.*`) and server problem titles.
 */
@Composable
fun SignInFlow(viewModel: SignInViewModel) {
    val state by viewModel.state.collectAsState()
    Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        // The form scrolls and keeps clear of the system bars and the keyboard, so at 200% text the
        // field, the button and the hint stay reachable (015 FR-034). Short content stays centred.
        BoxWithConstraints(Modifier.fillMaxSize().safeDrawingPadding()) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = maxHeight)
                    .verticalScroll(rememberScrollState())
                    .padding(MbTokens.Space.s6),
                verticalArrangement = Arrangement.Center,
            ) {
                Text(
                    text = stringResource(R.string.app_name),
                    style = MaterialTheme.typography.headlineMedium,
                    color = MaterialTheme.colorScheme.primary,
                )
                Spacer(Modifier.height(MbTokens.Space.s4))

                when (state.step) {
                    SignInStep.Email -> EmailStep(state, viewModel)
                    SignInStep.Code -> CodeStep(state, viewModel)
                    SignInStep.Invitation -> InvitationStep(state, viewModel)
                }

                if (state.loading) {
                    Spacer(Modifier.height(MbTokens.Space.s4))
                    CircularProgressIndicator()
                }
            }
        }
    }
}

@Composable
private fun EmailStep(state: SignInUiState, viewModel: SignInViewModel) {
    Text(text = stringResource(R.string.sign_in_title), style = MaterialTheme.typography.titleMedium)
    Spacer(Modifier.height(MbTokens.Space.s2))
    Text(
        text = stringResource(R.string.sign_in_intro),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Spacer(Modifier.height(MbTokens.Space.s4))

    ErrorBanner(state)

    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
        OutlinedTextField(
            value = state.email,
            onValueChange = viewModel::setEmail,
            label = { Text(stringResource(R.string.sign_in_email_label)) },
            singleLine = true,
            isError = state.fieldErrors.containsKey("email"),
            supportingText = state.fieldErrors["email"]?.let { err -> { Text(err) } },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email, imeAction = ImeAction.Go),
            // Go on the keyboard sends the code, so the action is reachable without leaving the keyboard (FR-034).
            keyboardActions = KeyboardActions(onGo = { if (!state.loading && state.email.isNotBlank()) viewModel.requestCode() }),
            modifier = Modifier.fillMaxWidth(),
        )
    }

    Spacer(Modifier.height(MbTokens.Space.s4))
    Button(
        onClick = viewModel::requestCode,
        enabled = !state.loading && state.email.isNotBlank(),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(stringResource(R.string.sign_in_submit))
    }
    Spacer(Modifier.height(MbTokens.Space.s3))
    Text(
        text = stringResource(R.string.sign_in_no_account_hint),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun CodeStep(state: SignInUiState, viewModel: SignInViewModel) {
    Text(text = stringResource(R.string.sign_in_code_title), style = MaterialTheme.typography.titleMedium)
    Spacer(Modifier.height(MbTokens.Space.s2))
    Text(
        text = pluralStringResource(R.plurals.sign_in_code_intro, 10, 10),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Spacer(Modifier.height(MbTokens.Space.s4))

    ErrorBanner(state)

    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
        OutlinedTextField(
            value = state.code,
            onValueChange = viewModel::setCode,
            label = { Text(stringResource(R.string.sign_in_code_label)) },
            singleLine = true,
            isError = state.fieldErrors.containsKey("code") || state.errorCode == "code_invalid",
            supportingText = state.fieldErrors["code"]?.let { err -> { Text(err) } }
                ?: state.attemptsLeft?.let { left ->
                    { Text(pluralStringResource(R.plurals.problem_code_attempts_left, left, left)) }
                },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { if (!state.loading && state.code.isNotBlank()) viewModel.verifyCode() }),
            modifier = Modifier.fillMaxWidth(),
        )
    }

    Spacer(Modifier.height(MbTokens.Space.s4))
    Button(
        onClick = viewModel::verifyCode,
        enabled = !state.loading && state.code.isNotBlank(),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(stringResource(R.string.sign_in_code_submit))
    }
    Spacer(Modifier.height(MbTokens.Space.s2))
    OutlinedButton(
        onClick = viewModel::requestCode,
        enabled = !state.loading,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(stringResource(R.string.sign_in_code_resend))
    }
    TextButton(onClick = viewModel::backToEmail) {
        Text(stringResource(R.string.sign_in_change_email))
    }
}

@Composable
private fun InvitationStep(state: SignInUiState, viewModel: SignInViewModel) {
    if (state.errorCode == "invitation_unavailable") {
        Text(
            text = stringResource(R.string.invitation_gone_title),
            style = MaterialTheme.typography.titleMedium,
            color = MaterialTheme.colorScheme.error,
        )
        Spacer(Modifier.height(MbTokens.Space.s2))
        Text(
            text = stringResource(R.string.invitation_gone_body),
            style = MaterialTheme.typography.bodyMedium,
        )
        Spacer(Modifier.height(MbTokens.Space.s4))
        OutlinedButton(onClick = viewModel::backToEmail, modifier = Modifier.fillMaxWidth()) {
            Text(stringResource(R.string.sign_in_title))
        }
        return
    }

    Text(text = stringResource(R.string.invitation_title), style = MaterialTheme.typography.titleMedium)
    Spacer(Modifier.height(MbTokens.Space.s2))
    Text(
        text = stringResource(R.string.invitation_accept_note),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Spacer(Modifier.height(MbTokens.Space.s4))

    ErrorBanner(state)

    Button(
        onClick = viewModel::acceptInvitation,
        enabled = !state.loading,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text(stringResource(R.string.invitation_accept))
    }
    Spacer(Modifier.height(MbTokens.Space.s2))
    TextButton(onClick = viewModel::backToEmail) {
        Text(stringResource(R.string.action_cancel))
    }
}

@Composable
private fun ErrorBanner(state: SignInUiState) {
    // The school's own sentence, or a translated one when it sent none; never exception text (015 FR-039).
    val msg = state.errorTitle ?: state.failure?.let { stringResource(failureRes(it)) } ?: return
    Text(
        text = msg,
        color = MaterialTheme.colorScheme.error,
        style = MaterialTheme.typography.bodyMedium,
        modifier = Modifier.padding(bottom = MbTokens.Space.s3),
    )
}
