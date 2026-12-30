package com.manbitna.app.context

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.api.transportFailure
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import java.time.LocalDate

/** The explanation for each [ConnectionIssue]; none of them asks the person to sign in (015 FR-030). */
@Composable
fun connectionIssueText(issue: ConnectionIssue?): String = when (issue) {
    ConnectionIssue.Timeout -> stringResource(R.string.offline_issue_timeout)
    ConnectionIssue.Server -> stringResource(R.string.offline_issue_server)
    ConnectionIssue.Unrecognized -> stringResource(R.string.offline_issue_unrecognized)
    ConnectionIssue.Offline, null -> stringResource(R.string.offline_issue_offline)
}

/**
 * The explanation of a request that got no usable answer (status 0; 015 FR-039), or null for an
 * answer from the school, whose own localised title applies. Never the technical code.
 */
@Composable
fun transportProblemText(problem: ApiProblem?): String? = when (problem?.transportFailure) {
    TransportFailure.Offline -> stringResource(R.string.offline_issue_offline)
    TransportFailure.Timeout -> stringResource(R.string.offline_issue_timeout)
    TransportFailure.Unrecognized -> stringResource(R.string.offline_issue_unrecognized)
    null -> null
}

/**
 * Shown instead of sign-in when the school cannot be reached and nothing verified is saved on
 * this phone (a first start offline, or a copy older than 72 h): explains why, offers a retry.
 */
@Composable
fun ConnectionIssueScreen(issue: ConnectionIssue, onRetry: () -> Unit, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .fillMaxSize()
            .background(LocalMbColors.current.bg)
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState()),
        contentAlignment = Alignment.Center,
    ) {
        MbEmptyState(
            text = stringResource(R.string.offline_issue_title),
            detail = connectionIssueText(issue),
            icon = R.drawable.ic_wifi_off,
            actionLabel = stringResource(R.string.sync_retry),
            onAction = onRetry,
        )
    }
}

/**
 * Above signed-in screens while the school cannot be reached: what is shown is the copy saved
 * on this phone, and new marks are kept there until they reach the school. A timeout, a server
 * failure or an unexpected answer adds its own explanation.
 */
@Composable
fun OfflineBanner(issue: ConnectionIssue?, onRetry: () -> Unit, modifier: Modifier = Modifier) {
    val banner = stringResource(R.string.offline_banner)
    MbBanner(
        kind = MbBannerKind.Warning,
        text = if (issue == null || issue == ConnectionIssue.Offline) banner else banner + " " + connectionIssueText(issue),
        actionLabel = stringResource(R.string.sync_retry),
        onAction = onRetry,
        modifier = modifier.padding(horizontal = LocalMbSpacing.current.s4, vertical = LocalMbSpacing.current.s2),
    )
}

/** Sign-out would delete marks the school has not received: the person decides (004 R4). */
@Composable
fun UnsentSignOutDialog(pending: PendingSignOut, onConfirm: () -> Unit, onDismiss: () -> Unit) {
    val count = pending.unsentMarks
    MbDialog(
        title = stringResource(if (count == null) R.string.action_sign_out else R.string.offline_signout_title),
        body = if (count == null) stringResource(R.string.offline_signout_unknown) else {
            val sendable = count - pending.differingMarks
            listOfNotNull(
                if (sendable > 0) pluralStringResource(R.plurals.offline_signout_body, sendable, sendable, isolate(LocalMbDigits.current.format(sendable))) else null,
                stringResource(R.string.offline_signout_differ).takeIf { pending.differingMarks > 0 },
            ).joinToString("\n")
        },
        confirmLabel = stringResource(R.string.offline_signout_confirm),
        cancelLabel = stringResource(R.string.action_cancel),
        onConfirm = onConfirm,
        onDismiss = onDismiss,
        destructive = true,
    )
}

/**
 * Unsent marks of roles this account no longer holds (ended role or cover): no roster is shown,
 * only which register they belong to, and they leave the phone only when the person says so.
 */
@Composable
fun EndedRoleUnsentNotice(
    items: List<UnsentWork>,
    onDiscard: (membershipId: String) -> Unit,
    modifier: Modifier = Modifier,
    language: String = LocalConfiguration.current.locales[0]?.language ?: "ar",
    monthNames: String? = null,
) {
    if (items.isEmpty()) return
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    Column(modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
        items.groupBy { it.membershipId }.forEach { (membershipId, work) ->
            work.forEach { item ->
                val date = runCatching { LocalDate.parse(item.sessionDate) }.getOrNull()
                    ?.let { formatDayDate(it, language, monthNames, digits) }
                    ?: isolate(digits.format(item.sessionDate))
                MbBanner(
                    kind = MbBannerKind.Warning,
                    text = stringResource(R.string.offline_ended_role_body, isolate(item.groupLabel), date),
                )
            }
            MbButton(
                text = stringResource(R.string.offline_ended_role_discard),
                onClick = { onDiscard(membershipId) },
                variant = MbButtonVariant.Danger,
            )
        }
    }
}

/**
 * Register data from the app's previous storage version is quarantined on this phone (015
 * FR-031): it has no verified owner, so it is never shown or sent. The notice says only that it
 * exists and what to do; it names no pupil, register or number of marks. Show it to staff who
 * take registers, while [AppContextState.legacyRegisterData] is true.
 */
@Composable
fun LegacyRegisterDataNotice(onClose: () -> Unit, modifier: Modifier = Modifier) {
    MbBanner(
        kind = MbBannerKind.Info,
        text = stringResource(R.string.android_register_legacy_help),
        onClose = onClose,
        modifier = modifier.padding(horizontal = LocalMbSpacing.current.s4, vertical = LocalMbSpacing.current.s2),
    )
}
