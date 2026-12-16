package com.manbitna.app.conversations

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.ConversationsApi
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.launch

@Composable
private fun ConvCard(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val colors = LocalMbColors.current
    val sp = LocalMbSpacing.current
    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(colors.surface)
            .padding(sp.s3),
        verticalArrangement = Arrangement.spacedBy(sp.s1),
    ) {
        content()
    }
}

@Composable
internal fun ConversationsListScreen(
    api: ConversationsApi,
    schoolId: String,
    role: String,
    onOpenConversation: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val vm = remember(api, schoolId, role) { ConversationsViewModel(api, schoolId, role) }
    val scope = rememberCoroutineScope()
    var tick by remember { mutableIntStateOf(0) }
    var searchText by remember { mutableStateOf("") }
    var showPartnerConcept by remember { mutableStateOf(false) }

    LaunchedEffect(vm) {
        vm.loadList()
        vm.loadOptions()
        tick++
    }

    val sp = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current

    Column(
        modifier = modifier.fillMaxSize().padding(sp.s4),
        verticalArrangement = Arrangement.spacedBy(sp.s3),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(sp.s2)) {
            listOf(
                "all" to R.string.conversations_filter_all,
                "notice_discussion" to R.string.conversations_filter_notices,
                "group_room" to R.string.conversations_filter_groups,
            ).forEach { (kind, resId) ->
                MbButton(
                    text = stringResource(resId),
                    variant = if (vm.filterKind == kind) MbButtonVariant.Primary else MbButtonVariant.Secondary,
                    onClick = { scope.launch { vm.loadList(kind); tick++ } },
                )
            }
        }

        MbTextField(
            label = stringResource(R.string.conversations_search_placeholder),
            value = searchText,
            onValueChange = { next ->
                searchText = next
                scope.launch { vm.search(next); tick++ }
            },
        )

        if (showPartnerConcept) {
            ConvCard {
                BasicText(stringResource(R.string.conversations_partner_preview), style = type.heading.copy(color = colors.fg))
                BasicText(stringResource(R.string.conversations_partner_step1_body), style = type.small.copy(color = colors.fg))
                BasicText(stringResource(R.string.conversations_partner_step2_body), style = type.small.copy(color = colors.fg))
                BasicText(stringResource(R.string.conversations_partner_step3_body), style = type.small.copy(color = colors.fg))
                BasicText(stringResource(R.string.conversations_partner_unavailable), style = type.small.copy(color = colors.fg2))
                MbButton(text = stringResource(R.string.action_close), variant = MbButtonVariant.Secondary, onClick = { showPartnerConcept = false })
            }
        }

        if (searchText.isNotBlank()) {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(sp.s2), modifier = Modifier.weight(1f)) {
                items(vm.searchHits, key = { it.postId }) { hit ->
                    ConvCard(modifier = Modifier.clickable { onOpenConversation(hit.conversationId) }) {
                        BasicText(hit.conversationName, style = type.bodyStrong.copy(color = colors.fg))
                        BasicText("${hit.authorLabel} · ${hit.excerpt}", style = type.small.copy(color = colors.fg2))
                    }
                }
            }
        } else if (vm.items.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.conversations_empty))
        } else {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(sp.s2), modifier = Modifier.weight(1f)) {
                items(vm.items, key = { it.id }) { item ->
                    ConvCard(modifier = Modifier.clickable { onOpenConversation(item.id) }) {
                        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            BasicText(item.name, style = type.bodyStrong.copy(color = colors.fg))
                            if (item.unreadCount > 0) {
                                BasicText("${item.unreadCount}", style = type.small.copy(color = colors.main))
                            }
                        }
                        item.latestExcerpt?.takeIf { it.isNotBlank() }?.let { excerpt ->
                            BasicText(excerpt, style = type.small.copy(color = colors.fg2))
                        }
                    }
                }
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(sp.s2)) {
            MbButton(
                text = stringResource(R.string.conversations_refresh),
                variant = MbButtonVariant.Secondary,
                onClick = { scope.launch { vm.loadList(); tick++ } },
            )
            MbButton(
                text = stringResource(R.string.conversations_partner_preview),
                variant = MbButtonVariant.Quiet,
                onClick = { showPartnerConcept = !showPartnerConcept },
            )
        }
        if (tick < 0) BasicText("")
    }
}

@Composable
internal fun ConversationDetailScreen(
    api: ConversationsApi,
    schoolId: String,
    role: String,
    conversationId: String,
    modifier: Modifier = Modifier,
) {
    val vm = remember(api, schoolId, role) { ConversationsViewModel(api, schoolId, role) }
    val scope = rememberCoroutineScope()
    var tick by remember { mutableIntStateOf(0) }
    var draft by remember(conversationId) { mutableStateOf(vm.draftFor(conversationId, "public")) }
    var replyTargetId by remember(conversationId) { mutableStateOf<String?>(null) }

    LaunchedEffect(vm, conversationId) {
        vm.syncConversation(conversationId, fullReload = true)
        tick++
    }

    val sp = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val summary = vm.activeSummary

    Column(
        modifier = modifier.fillMaxSize().padding(sp.s4),
        verticalArrangement = Arrangement.spacedBy(sp.s3),
    ) {
        if (vm.accessDenied) {
            MbEmptyState(text = stringResource(R.string.conversations_error_denied))
            return
        }

        if (summary != null) {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                BasicText(summary.name, style = type.heading.copy(color = colors.fg))
                Row(horizontalArrangement = Arrangement.spacedBy(sp.s2)) {
                    MbButton(
                        text = stringResource(R.string.conversations_refresh),
                        variant = MbButtonVariant.Quiet,
                        onClick = { scope.launch { vm.syncConversation(conversationId); tick++ } },
                    )
                    if (summary.kind == "group_room") {
                        MbButton(
                            text = stringResource(if (summary.muted) R.string.conversations_unmute else R.string.conversations_mute),
                            variant = MbButtonVariant.Secondary,
                            onClick = { scope.launch { vm.toggleMute(conversationId); tick++ } },
                        )
                    }
                }
            }
            if (summary.includesGuardians) {
                BasicText(stringResource(R.string.conversations_guardian_warning), style = type.small.copy(color = colors.fg2))
            }
            summary.pinnedText?.let { pin ->
                ConvCard {
                    BasicText("${stringResource(R.string.conversations_pinned)}: $pin", style = type.small.copy(color = colors.fg))
                }
            }
        }

        LazyColumn(verticalArrangement = Arrangement.spacedBy(sp.s2), modifier = Modifier.weight(1f)) {
            items(vm.posts, key = { it.id }) { post ->
                ConvCard {
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        BasicText(post.authorLabel, style = type.bodyStrong.copy(color = colors.fg))
                        if (post.isOfficialAnswer) {
                            BasicText(stringResource(R.string.conversations_official_answer), style = type.small.copy(color = colors.main))
                        }
                    }
                    post.quotedPost?.let { q ->
                        BasicText("❝ ${q.authorLabel}: ${q.body}", style = type.small.copy(color = colors.fg2))
                    }
                    BasicText(post.body, style = type.body.copy(color = colors.fg))
                    post.pollOptions.forEach { opt ->
                        MbButton(
                            text = "${opt.label} (${opt.votes})",
                            variant = if (opt.selected) MbButtonVariant.Primary else MbButtonVariant.Secondary,
                            onClick = {
                                scope.launch {
                                    vm.vote(conversationId, post.id, "poll", true, opt.id)
                                    tick++
                                }
                            },
                        )
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(sp.s2)) {
                        if (summary?.kind == "notice_discussion" && post.kind == "question") {
                            MbButton(
                                text = "${stringResource(R.string.conversations_useful)} · ${post.usefulCount}",
                                variant = if (post.usefulVoted) MbButtonVariant.Secondary else MbButtonVariant.Quiet,
                                onClick = { scope.launch { vm.vote(conversationId, post.id, "useful", !post.usefulVoted); tick++ } },
                            )
                        } else if (summary?.kind == "group_room") {
                            MbButton(
                                text = "${stringResource(R.string.conversations_like)} · ${post.likeCount}",
                                variant = if (post.liked) MbButtonVariant.Secondary else MbButtonVariant.Quiet,
                                onClick = { scope.launch { vm.vote(conversationId, post.id, "like", !post.liked); tick++ } },
                            )
                        }
                        if (summary?.canPost == true) {
                            MbButton(
                                text = stringResource(R.string.conversations_reply),
                                variant = MbButtonVariant.Quiet,
                                onClick = { replyTargetId = post.id },
                            )
                        }
                    }
                }
            }
            items(vm.pendingSends, key = { it.clientId }) { p ->
                ConvCard {
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        BasicText(p.text, style = type.body.copy(color = colors.fg2))
                        if (p.failed) {
                            MbButton(
                                text = stringResource(R.string.conversations_retry),
                                variant = MbButtonVariant.Secondary,
                                onClick = { scope.launch { vm.retryPending(p.clientId); tick++ } },
                            )
                        } else {
                            BasicText(stringResource(R.string.conversations_pending), style = type.small.copy(color = colors.fg2))
                        }
                    }
                }
            }
        }

        if (summary?.canPost == true) {
            if (summary.kind == "notice_discussion") {
                BasicText(stringResource(R.string.conversations_public_warning), style = type.small.copy(color = colors.fg2))
            }
            MbTextField(
                label = stringResource(R.string.conversations_placeholder_chat),
                value = draft,
                onValueChange = { next ->
                    draft = next
                    vm.setDraft(conversationId, "public", next, replyTargetId ?: "root")
                },
            )
            MbButton(
                text = stringResource(if (summary.kind == "group_room") R.string.conversations_send_chat else R.string.conversations_send_public),
                variant = MbButtonVariant.Primary,
                onClick = {
                    val textToSend = draft
                    val parent = if (summary.kind == "notice_discussion") replyTargetId else null
                    val quote = if (summary.kind == "group_room") replyTargetId else null
                    draft = ""
                    replyTargetId = null
                    scope.launch {
                        vm.sendPost(conversationId, "public", textToSend, parent, quote)
                        tick++
                    }
                },
            )
        }
        if (tick < 0) BasicText("")
    }
}
