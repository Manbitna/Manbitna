package com.manbitna.app.demo

import com.manbitna.app.home.LoadEffect
import androidx.appcompat.app.AppCompatDelegate
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.os.LocaleListCompat
import com.manbitna.api.demo.DemoMailboxMessage
import com.manbitna.api.demo.DemoPersona
import com.manbitna.app.R
import com.manbitna.app.ui.FailureKind
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.failureRes
import com.manbitna.app.ui.formatMoment
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage

/**
 * Demo entrance screen shown instead of sign-in when the server answers `GET /demo/personas`
 * (feature 010 T022; FR-004, FR-005).
 */
@Composable
fun DemoEntranceScreen(
    state: DemoState,
    onPickPersona: (String) -> Unit,
    onLanguageSelected: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .background(colors.bg)
            .statusBarsPadding()
            .padding(horizontal = space.s4, vertical = space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                BasicText(
                    text = stringResource(R.string.demo_entrance_title),
                    style = type.title.copy(color = colors.fg),
                    modifier = Modifier.weight(1f).semantics { heading() },
                )
            }
            Spacer(Modifier.height(space.s2))
            Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                listOf(
                    "ar" to R.string.language_ar,
                    "fr" to R.string.language_fr,
                    "en" to R.string.language_en,
                ).forEach { (code, labelRes) ->
                    MbButton(
                        text = stringResource(labelRes),
                        onClick = {
                            AppCompatDelegate.setApplicationLocales(LocaleListCompat.forLanguageTags(com.manbitna.app.appLocaleTag(code, null)))
                            onLanguageSelected(code)
                        },
                        variant = MbButtonVariant.Quiet,
                    )
                }
            }
        }

        item {
            BasicText(
                text = stringResource(R.string.demo_entrance_intro),
                style = type.body.copy(color = colors.fg2),
            )
        }

        item {
            MbBanner(
                kind = MbBannerKind.Warning,
                text = stringResource(R.string.demo_entrance_warning),
            )
        }

        val bannerText = when (state.errorCode) {
            "demo_busy" -> R.string.demo_entrance_busy
            "demo_rate_limited" -> R.string.demo_entrance_limited
            "demo_copy_ended" -> R.string.demo_entrance_ended
            "demo_unknown_persona" -> R.string.demo_entrance_unknown
            else -> null
        }
        if (bannerText != null) {
            item {
                MbBanner(
                    kind = if (state.errorCode == "demo_copy_ended") MbBannerKind.Info else MbBannerKind.Error,
                    text = stringResource(bannerText),
                )
            }
        } else if (!state.errorTitle.isNullOrBlank() || state.failure != null) {
            item {
                // The school's own sentence, or a translated line for the kind of failure; never exception text.
                MbBanner(kind = MbBannerKind.Error, text = demoFailureText(state.errorTitle, state.failure).orEmpty())
            }
        } else if (state.hasCopy) {
            item {
                MbBanner(
                    kind = MbBannerKind.Info,
                    text = stringResource(R.string.demo_entrance_continue),
                )
            }
        }

        item {
            BasicText(
                text = stringResource(R.string.demo_entrance_roles),
                style = type.heading.copy(color = colors.fg),
                modifier = Modifier.padding(top = space.s2).semantics { heading() },
            )
        }

        items(state.personas, key = { it.key }) { persona ->
            MbListRow(
                primary = "${persona.role} — ${persona.name}",
                secondary = persona.description,
                enabled = !state.busy,
                onClick = { onPickPersona(persona.key) },
            )
        }
    }
}

/**
 * Persistent demo bar rendered above every signed-in screen (FR-006): shows "demo school" +
 * warning, and provides change role, demo mailbox and start over (with confirmation dialog #35).
 * Leaves the school's palette untouched.
 */
@Composable
fun DemoBar(
    state: DemoState,
    onSwitchRole: (String) -> Unit,
    onOpenMailbox: () -> Unit,
    onStartOver: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    var menuExpanded by remember { mutableStateOf(false) }
    var showRoleSheet by remember { mutableStateOf(false) }
    var showStartOverDialog by remember { mutableStateOf(false) }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(colors.late.copy(alpha = 0.10f).compositeOver(colors.bg))
            .statusBarsPadding()
            .drawBehind {
                // One hairline at the bottom edge, not a frame around the bar.
                drawLine(colors.late, Offset(0f, size.height), Offset(size.width, size.height), strokeWidth = space.hair.toPx())
            },
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = space.s3, vertical = space.s2),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            Column(modifier = Modifier.weight(1f)) {
                BasicText(
                    text = stringResource(R.string.demo_bar_label),
                    style = type.bodyStrong.copy(color = colors.fg),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                BasicText(
                    text = stringResource(R.string.demo_bar_warning),
                    style = type.small.copy(color = colors.fg2),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            MbButton(
                text = stringResource(R.string.demo_bar_role),
                onClick = { showRoleSheet = true },
                variant = MbButtonVariant.Secondary,
                enabled = !state.busy && state.personas.isNotEmpty(),
            )
            MbButton(
                text = stringResource(R.string.demo_bar_menu),
                onClick = { menuExpanded = true },
                variant = MbButtonVariant.Quiet,
                enabled = !state.busy,
            )
            DropdownMenu(
                expanded = menuExpanded,
                onDismissRequest = { menuExpanded = false },
            ) {
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.demo_bar_mailbox)) },
                    onClick = {
                        menuExpanded = false
                        onOpenMailbox()
                    },
                )
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.demo_bar_start_over)) },
                    onClick = {
                        menuExpanded = false
                        showStartOverDialog = true
                    },
                )
            }
        }
        demoFailureText(state.errorTitle, state.failure)?.let { text ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = text,
                modifier = Modifier.padding(horizontal = space.s3, vertical = space.s1),
            )
        }
        HorizontalDivider(color = colors.line)
    }

    if (showRoleSheet) {
        MbBottomSheet(
            onDismiss = { showRoleSheet = false },
            title = stringResource(R.string.demo_bar_role),
        ) {
            state.personas.forEach { persona: DemoPersona ->
                MbListRow(
                    primary = "${persona.role} — ${persona.name}",
                    secondary = persona.description,
                    selected = persona.key == state.activePersona,
                    onClick = {
                        showRoleSheet = false
                        if (persona.key != state.activePersona) {
                            onSwitchRole(persona.key)
                        }
                    },
                )
            }
        }
    }

    if (showStartOverDialog) {
        MbDialog(
            title = stringResource(R.string.demo_start_over_title),
            body = stringResource(R.string.demo_start_over_body),
            confirmLabel = stringResource(R.string.demo_start_over_confirm),
            cancelLabel = stringResource(R.string.action_cancel),
            destructive = true,
            onConfirm = {
                showStartOverDialog = false
                onStartOver()
            },
            onDismiss = { showStartOverDialog = false },
        )
    }
}

/**
 * Copy-scoped demo mailbox showing messages the school would have sent, newest first (FR-012).
 */
@Composable
fun DemoMailboxScreen(
    state: DemoState,
    onRefresh: () -> Unit,
    onLoadMore: () -> Unit,
    timezone: String,
    monthNames: String?,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val timeUnavailable = stringResource(R.string.demo_mailbox_time_unavailable)
    fun time(value: String) = formatMoment(value, timezone, language, monthNames, digits).takeUnless { it == value } ?: timeUnavailable
    val problem = demoFailureText(state.mailboxError, state.mailboxFailure)
    var selectedMessage by remember { mutableStateOf<DemoMailboxMessage?>(null) }

    LoadEffect("demo-mailbox") { onRefresh() }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(colors.bg)
            .padding(horizontal = space.s4, vertical = space.s3),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        BasicText(
            text = stringResource(R.string.demo_mailbox_title),
            style = type.title.copy(color = colors.fg),
            modifier = Modifier.semantics { heading() },
        )
        BasicText(
            text = stringResource(R.string.demo_mailbox_intro),
            style = type.small.copy(color = colors.fg2),
        )
        problem?.let { text ->
            MbBanner(kind = MbBannerKind.Error, text = text, actionLabel = stringResource(R.string.sync_retry), onAction = onRefresh)
        }

        when {
            state.mailboxLoading && state.mailboxMessages.isEmpty() -> {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(space.s6),
                    horizontalArrangement = Arrangement.Center,
                ) {
                    CircularProgressIndicator()
                }
            }
            state.mailboxMessages.isEmpty() -> if (problem == null) {
                MbEmptyState(
                    text = stringResource(R.string.demo_mailbox_empty),
                    detail = stringResource(R.string.demo_mailbox_empty_detail),
                    icon = R.drawable.ic_mail,
                )
            }
            else -> {
                LazyColumn(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    items(state.mailboxMessages, key = { it.id }) { msg ->
                        MbListRow(
                            primary = msg.subject,
                            secondary = "${mailboxKindLabel(msg.kind)} · ${isolate(msg.recipient)} · ${time(msg.createdAt)}",
                            onClick = { selectedMessage = msg },
                        )
                    }
                    if (state.mailboxNextCursor != null) {
                        item {
                            MbButton(
                                text = stringResource(R.string.inbox_more),
                                onClick = onLoadMore,
                                variant = MbButtonVariant.Secondary,
                                loading = state.mailboxLoading,
                                modifier = Modifier.padding(top = space.s3),
                            )
                        }
                    }
                }
            }
        }
    }

    selectedMessage?.let { msg ->
        MbBottomSheet(
            onDismiss = { selectedMessage = null },
            title = msg.subject,
            footer = {
                MbButton(
                    text = stringResource(R.string.action_close),
                    onClick = { selectedMessage = null },
                    variant = MbButtonVariant.Secondary,
                )
            },
        ) {
            Column(
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
                verticalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                BasicText(
                    text = "${stringResource(R.string.demo_mailbox_to)}: ${isolate(msg.recipient)}",
                    style = type.small.copy(color = colors.fg2),
                )
                BasicText(
                    text = "${stringResource(R.string.demo_mailbox_kind)}: ${mailboxKindLabel(msg.kind)}",
                    style = type.small.copy(color = colors.fg2),
                )
                BasicText(
                    text = "${stringResource(R.string.demo_mailbox_time)}: ${time(msg.createdAt)}",
                    style = type.small.copy(color = colors.fg2),
                )
                HorizontalDivider(color = colors.line)
                BasicText(
                    text = msg.body,
                    style = type.body.copy(color = colors.fg),
                )
            }
        }
    }
}

@Composable
private fun mailboxKindLabel(kind: String): String = when (kind) {
    "invitation" -> stringResource(R.string.demo_mailbox_kind_invitation)
    "sign_in_code" -> stringResource(R.string.demo_mailbox_kind_sign_in_code)
    "inbox_push" -> stringResource(R.string.demo_mailbox_kind_inbox_push)
    "inbox_email" -> stringResource(R.string.demo_mailbox_kind_inbox_email)
    else -> stringResource(R.string.demo_mailbox_message)
}

/**
 * The words for a failed demo request: the demo school's own sentence when it sent one, otherwise a
 * translated line for the kind of failure. Null when nothing failed. Never exception text, which
 * can carry a network address (015 FR-039).
 */
@Composable
private fun demoFailureText(sentence: String?, failure: FailureKind?): String? =
    sentence?.takeIf { it.isNotBlank() } ?: failure?.let { stringResource(failureRes(it)) }
