package com.manbitna.app.auth

import androidx.compose.ui.text.style.TextAlign
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCodeInput
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbLink
import com.manbitna.app.ui.components.MbMark
import com.manbitna.app.ui.components.MbMarkKind
import com.manbitna.app.ui.components.MbSpinner
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.failureRes
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

/**
 * Sign-in and invitation App Link screens (feature 001 T049; US1). Same structure as iOS `SignInView`
 * (017 FR-003): brand lockup, heading, intro, then the form, centred on the screen.
 * Uses only Fluent-exported string resources (`R.string.*`) and server problem titles.
 */
@Composable
fun SignInFlow(viewModel: SignInViewModel) {
    val state by viewModel.state.collectAsState()
    val colors = LocalMbColors.current
    val rtl = LocalLayoutDirection.current == LayoutDirection.Rtl
    // The form scrolls and keeps clear of the system bars and the keyboard, so at 200% text the
    // field, the button and the hint stay reachable (015 FR-034). Short content stays centred.
    BoxWithConstraints(Modifier.fillMaxSize().background(colors.bg).safeDrawingPadding()) {
        val viewportHeight = maxHeight
        Box(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState()),
            contentAlignment = Alignment.TopCenter,
        ) {
            Column(
                modifier = Modifier
                    .widthIn(max = 520.dp)
                    .fillMaxWidth()
                    .heightIn(min = viewportHeight)
                    .padding(MbTokens.Space.s6),
                verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3, Alignment.CenterVertically),
            ) {
                MbMark(
                    kind = if (rtl) MbMarkKind.LockupAr else MbMarkKind.LockupLat,
                    size = 40.dp,
                    modifier = Modifier
                        .align(Alignment.CenterHorizontally)
                        .padding(bottom = MbTokens.Space.s4),
                )
                when (state.step) {
                    SignInStep.Email -> EmailStep(state, viewModel)
                    SignInStep.Code -> CodeStep(state, viewModel)
                    SignInStep.Invitation -> InvitationStep(state, viewModel)
                }
                if (state.loading) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        MbSpinner(size = 24.dp)
                        BasicText(
                            text = stringResource(R.string.loading),
                            style = LocalMbType.current.small.copy(color = colors.fg2),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ColumnScope.EmailStep(state: SignInUiState, viewModel: SignInViewModel) {
    val canRequest = !state.loading && state.email.isNotBlank()
    Heading(stringResource(R.string.sign_in_title))
    Paragraph(stringResource(R.string.sign_in_intro))
    ErrorBanner(state)
    MbTextField(
        value = state.email,
        onValueChange = viewModel::setEmail,
        label = stringResource(R.string.sign_in_email_label),
        kind = MbFieldKind.Ltr,
        labelCentered = true,
        error = state.fieldErrors["email"] ?: stringResource(R.string.validation_email_invalid).takeIf { state.emailInvalid },
        // Go on the keyboard sends the code, so the action is reachable without leaving the keyboard (FR-034).
        imeAction = ImeAction.Go,
        keyboardActions = KeyboardActions(onGo = { if (canRequest) viewModel.requestCode() }),
    )
    MbButton(
        text = stringResource(R.string.sign_in_submit),
        onClick = viewModel::requestCode,
        size = MbButtonSize.Wide,
        loading = state.loading,
        enabled = canRequest,
        modifier = Modifier.fillMaxWidth(),
    )
    Paragraph(stringResource(R.string.sign_in_no_account_hint))
}

@Composable
private fun ColumnScope.CodeStep(state: SignInUiState, viewModel: SignInViewModel) {
    Heading(stringResource(R.string.sign_in_code_title))
    Paragraph(pluralStringResource(R.plurals.sign_in_code_intro, 10, 10))
    BasicText(
        text = state.email.trim(),
        style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg, textAlign = TextAlign.Center, textDirection = TextDirection.Ltr),
        modifier = Modifier.fillMaxWidth(),
    )
    MbLink(
        text = stringResource(R.string.sign_in_change_email),
        onClick = viewModel::backToEmail,
        modifier = Modifier.align(Alignment.CenterHorizontally),
    )
    if (state.resent && state.errorTitle == null && state.failure == null) MbBanner(MbBannerKind.Info, stringResource(R.string.sign_in_code_requested))
    ErrorBanner(state)
    MbCodeInput(
        value = state.code,
        onValueChange = { next ->
            val complete = state.code.length < 6 && next.length == 6
            viewModel.setCode(next)
            // The sixth digit sends the code, as on iOS, so no keyboard action is needed (FR-034).
            if (complete && !state.loading) viewModel.verifyCode()
        },
        label = stringResource(R.string.sign_in_code_label),
        error = state.fieldErrors["code"]
            ?: state.attemptsLeft?.let { left -> pluralStringResource(R.plurals.problem_code_attempts_left, left, left) },
        locked = state.loading,
        autoFocus = true,
        // Six 42 dp boxes and five gaps: the row's own width, so the boxes sit centred like the rest.
        modifier = Modifier.width(42.dp * 6 + MbTokens.Space.s2 * 5).align(Alignment.CenterHorizontally),
    )
    MbButton(
        text = stringResource(R.string.sign_in_code_submit),
        onClick = viewModel::verifyCode,
        size = MbButtonSize.Wide,
        loading = state.loading,
        enabled = !state.loading && state.code.isNotBlank(),
        modifier = Modifier.fillMaxWidth(),
    )
    MbButton(
        text = stringResource(R.string.sign_in_code_resend),
        onClick = viewModel::requestCode,
        variant = MbButtonVariant.Secondary,
        size = MbButtonSize.Wide,
        enabled = !state.loading,
        modifier = Modifier.fillMaxWidth(),
    )
}

@Composable
private fun ColumnScope.InvitationStep(state: SignInUiState, viewModel: SignInViewModel) {
    if (state.errorCode == "invitation_unavailable") {
        Heading(stringResource(R.string.invitation_gone_title), color = LocalMbColors.current.absent)
        Paragraph(stringResource(R.string.invitation_gone_body))
        MbButton(
            text = stringResource(R.string.sign_in_title),
            onClick = viewModel::backToEmail,
            variant = MbButtonVariant.Secondary,
            size = MbButtonSize.Wide,
            modifier = Modifier.fillMaxWidth(),
        )
        return
    }

    Heading(stringResource(R.string.invitation_title))
    Paragraph(stringResource(R.string.invitation_accept_note))
    ErrorBanner(state)
    MbButton(
        text = stringResource(R.string.invitation_accept),
        onClick = viewModel::acceptInvitation,
        size = MbButtonSize.Wide,
        loading = state.loading,
        enabled = !state.loading,
        modifier = Modifier.fillMaxWidth(),
    )
    MbLink(
        text = stringResource(R.string.action_cancel),
        onClick = viewModel::backToEmail,
        modifier = Modifier.align(Alignment.CenterHorizontally),
    )
}

@Composable
private fun ErrorBanner(state: SignInUiState) {
    // The school's own sentence, or a translated one when it sent none; never exception text (015 FR-039).
    val msg = state.errorTitle ?: state.failure?.let { stringResource(failureRes(it)) } ?: return
    MbBanner(kind = MbBannerKind.Error, text = msg)
}

@Composable
private fun Heading(text: String, color: Color = LocalMbColors.current.fg) {
    BasicText(
        text = text,
        style = LocalMbType.current.title.copy(color = color, textAlign = TextAlign.Center),
        modifier = Modifier.fillMaxWidth().semantics { heading() },
    )
}

@Composable
private fun Paragraph(text: String) {
    BasicText(
        text = text,
        style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2, textAlign = TextAlign.Center),
        modifier = Modifier.fillMaxWidth(),
    )
}
