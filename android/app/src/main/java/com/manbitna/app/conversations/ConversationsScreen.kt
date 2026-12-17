package com.manbitna.app.conversations

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.TextButton
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.ConversationOptionsResult
import com.manbitna.app.api.ConversationPostItem
import com.manbitna.app.api.ConversationSettings
import com.manbitna.app.api.ConversationSummary
import com.manbitna.app.api.ConversationsApi
import com.manbitna.app.api.PollOptionItem
import com.manbitna.app.api.RoomPreviewResult
import com.manbitna.app.api.SegmentSpec
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.time.Instant
import kotlin.math.max
import kotlin.math.roundToInt

// MARK: - Formatting helpers

@Composable
private fun relativeTimeLabel(isoTimestamp: String): String {
    val parsed = remember(isoTimestamp) { runCatching { Instant.parse(isoTimestamp) }.getOrNull() }
    val seconds = if (parsed != null) {
        max(0L, Instant.now().epochSecond - parsed.epochSecond)
    } else {
        return ""
    }
    return when {
        seconds < 45L -> stringResource(R.string.conversations_time_now)
        seconds < 60L -> stringResource(R.string.conversations_time_secs, seconds.toString())
        seconds < 3600L -> stringResource(R.string.conversations_time_mins, (seconds / 60L).toString())
        seconds < 86400L -> stringResource(R.string.conversations_time_hours, (seconds / 3600L).toString())
        else -> stringResource(R.string.conversations_time_days, (seconds / 86400L).toString())
    }
}

private fun initialsFor(label: String): String {
    val parts = label.split(' ', '·', '-').filter { it.isNotBlank() }
    return when {
        parts.size >= 2 -> "${parts[0].first()}${parts[1].first()}"
        parts.isNotEmpty() -> parts[0].take(2)
        else -> "؟"
    }
}

private fun clampedQuote(raw: String): String {
    val collapsed = raw.replace('\n', ' ').trim()
    return if (collapsed.length <= 160) collapsed else collapsed.take(159) + "…"
}

@Composable
private fun Hairline(modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val sp = LocalMbSpacing.current
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(sp.hair)
            .background(colors.line),
    )
}

// MARK: - List screen

@OptIn(ExperimentalMaterial3Api::class)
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
    var showCreateRoom by remember { mutableStateOf(false) }
    var showSettings by remember { mutableStateOf(false) }
    var isRefreshing by remember { mutableStateOf(false) }

    LaunchedEffect(vm) {
        vm.loadList()
        vm.loadOptions()
        tick++
    }

    DisposableEffect(vm) {
        val handle = vm.connectLive(
            onStateChanged = { connected -> scope.launch { vm.updateLiveConnected(connected) } },
            onRefresh = {
                scope.launch {
                    vm.loadList()
                }
            },
        )
        onDispose { handle?.close() }
    }

    val sp = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(colors.bg),
    ) {
        // Search + Filter + Create/Settings header
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(colors.bg)
                .padding(horizontal = sp.s4, vertical = sp.s3),
            verticalArrangement = Arrangement.spacedBy(sp.s3),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 42.dp)
                    .clip(RoundedCornerShape(sp.radiusControl))
                    .background(colors.raised)
                    .border(sp.hair, colors.line, RoundedCornerShape(sp.radiusControl))
                    .padding(horizontal = sp.s3),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(sp.s2),
            ) {
                Icon(
                    painter = painterResource(R.drawable.ic_search),
                    contentDescription = null,
                    tint = colors.fg2,
                    modifier = Modifier.size(18.dp),
                )
                Box(modifier = Modifier.weight(1f)) {
                    if (searchText.isEmpty()) {
                        BasicText(
                            text = stringResource(R.string.conversations_search_placeholder),
                            style = type.body.copy(color = colors.fg2),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    BasicTextField(
                        value = searchText,
                        onValueChange = { next ->
                            searchText = next
                            scope.launch { vm.search(next); tick++ }
                        },
                        singleLine = true,
                        textStyle = type.body.copy(color = colors.fg, textDirection = TextDirection.Content),
                        cursorBrush = SolidColor(colors.main),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (searchText.isNotEmpty()) {
                    Box(
                        modifier = Modifier
                            .size(28.dp)
                            .clip(CircleShape)
                            .clickable {
                                searchText = ""
                                scope.launch { vm.search(""); tick++ }
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_x),
                            contentDescription = stringResource(R.string.conversations_cancel),
                            tint = colors.fg2,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(sp.s2),
            ) {
                listOf(
                    "all" to R.string.conversations_filter_all,
                    "notice_discussion" to R.string.conversations_filter_notices,
                    "group_room" to R.string.conversations_filter_groups,
                ).forEach { (kind, resId) ->
                    val active = vm.filterKind == kind
                    Box(
                        modifier = Modifier
                            .height(34.dp)
                            .clip(CircleShape)
                            .background(if (active) colors.mainTint else colors.surface)
                            .border(
                                sp.hair,
                                if (active) colors.main.copy(alpha = 0.28f) else colors.line,
                                CircleShape,
                            )
                            .clickable(role = Role.Button) {
                                scope.launch { vm.loadList(kind); tick++ }
                            }
                            .padding(horizontal = sp.s3),
                        contentAlignment = Alignment.Center,
                    ) {
                        BasicText(
                            text = stringResource(resId),
                            style = (if (active) type.bodyStrong else type.small).copy(
                                color = if (active) colors.mainText else colors.fg2,
                            ),
                        )
                    }
                }
                Spacer(modifier = Modifier.weight(1f))
                if (vm.settings?.canManage == true) {
                    val settingsLabel = stringResource(R.string.conversations_settings_title)
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .background(colors.surface)
                            .clickable(role = Role.Button) { showSettings = true }
                            .semantics { contentDescription = settingsLabel },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_settings),
                            contentDescription = null,
                            tint = colors.fg2,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
                if (vm.options?.canCreateRoom == true) {
                    val createLabel = stringResource(R.string.conversations_new_group)
                    Box(
                        modifier = Modifier
                            .size(34.dp)
                            .clip(CircleShape)
                            .background(colors.main)
                            .clickable(role = Role.Button) { showCreateRoom = true }
                            .semantics { contentDescription = createLabel },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_plus),
                            contentDescription = null,
                            tint = colors.onMain,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }
        }

        Hairline()

        PullToRefreshBox(
            isRefreshing = isRefreshing,
            onRefresh = {
                isRefreshing = true
                scope.launch {
                    vm.loadList()
                    vm.loadOptions()
                    isRefreshing = false
                    tick++
                }
            },
            modifier = Modifier.weight(1f),
        ) {
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                vm.lastError?.takeIf { it.isNotBlank() }?.let { err ->
                    item(key = "list-error") {
                        MbBanner(
                            kind = MbBannerKind.Error,
                            text = err,
                            modifier = Modifier.padding(horizontal = sp.s4, vertical = sp.s2),
                        )
                    }
                }

                if (searchText.isNotBlank()) {
                    if (vm.searchHits.isEmpty()) {
                        item(key = "search-empty") {
                            MbEmptyState(
                                text = stringResource(R.string.conversations_search_empty),
                                icon = R.drawable.ic_search,
                                modifier = Modifier.padding(top = sp.s8),
                            )
                        }
                    } else {
                        items(vm.searchHits, key = { it.postId }) { hit ->
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { onOpenConversation(hit.conversationId) },
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = sp.s4, vertical = sp.s3),
                                    horizontalArrangement = Arrangement.spacedBy(sp.s3),
                                    verticalAlignment = Alignment.Top,
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(40.dp)
                                            .clip(RoundedCornerShape(sp.radiusControl))
                                            .background(colors.mainTint),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Icon(
                                            painter = painterResource(R.drawable.ic_search),
                                            contentDescription = null,
                                            tint = colors.main,
                                            modifier = Modifier.size(18.dp),
                                        )
                                    }
                                    Column(
                                        modifier = Modifier.weight(1f),
                                        verticalArrangement = Arrangement.spacedBy(4.dp),
                                    ) {
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            BasicText(
                                                text = hit.conversationName,
                                                style = type.bodyStrong.copy(color = colors.fg),
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                                modifier = Modifier.weight(1f),
                                            )
                                            Spacer(Modifier.width(sp.s2))
                                            BasicText(
                                                text = relativeTimeLabel(hit.createdAt),
                                                style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
                                            )
                                        }
                                        BasicText(
                                            text = "${hit.authorLabel} · ${hit.excerpt}",
                                            style = type.small.copy(color = colors.fg2, textDirection = TextDirection.Content),
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                                Hairline(modifier = Modifier.padding(start = 68.dp))
                            }
                        }
                    }
                } else if (vm.items.isEmpty()) {
                    item(key = "list-empty") {
                        MbEmptyState(
                            text = stringResource(R.string.conversations_empty),
                            icon = R.drawable.ic_message_circle,
                            modifier = Modifier.padding(top = sp.s8),
                        )
                    }
                } else {
                    items(vm.items, key = { it.id }) { item ->
                        ConversationRowItem(item = item, onClick = { onOpenConversation(item.id) })
                    }
                }

                // Tucked-away partner preview disclosure
                item(key = "partner-preview") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = sp.s4, vertical = sp.s4),
                        verticalArrangement = Arrangement.spacedBy(sp.s2),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(sp.radiusControl))
                                .background(colors.surface)
                                .border(sp.hair, colors.line, RoundedCornerShape(sp.radiusControl))
                                .clickable { showPartnerConcept = !showPartnerConcept }
                                .padding(horizontal = sp.s3, vertical = sp.s2),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(sp.s2),
                        ) {
                            Icon(
                                painter = painterResource(R.drawable.ic_info),
                                contentDescription = null,
                                tint = colors.fg2,
                                modifier = Modifier.size(16.dp),
                            )
                            BasicText(
                                text = stringResource(R.string.conversations_partner_preview),
                                style = type.caption.copy(color = colors.fg2),
                                modifier = Modifier.weight(1f),
                            )
                            Icon(
                                painter = painterResource(
                                    if (showPartnerConcept) R.drawable.ic_chevron_up else R.drawable.ic_chevron_down,
                                ),
                                contentDescription = null,
                                tint = colors.fg2,
                                modifier = Modifier.size(14.dp),
                            )
                        }

                        if (showPartnerConcept) {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(sp.radiusCard))
                                    .background(colors.raised)
                                    .border(sp.hair, colors.line, RoundedCornerShape(sp.radiusCard))
                                    .padding(sp.s3),
                                verticalArrangement = Arrangement.spacedBy(sp.s2),
                            ) {
                                PartnerStep(
                                    stringResource(R.string.conversations_partner_step1_title),
                                    stringResource(R.string.conversations_partner_step1_body),
                                )
                                PartnerStep(
                                    stringResource(R.string.conversations_partner_step2_title),
                                    stringResource(R.string.conversations_partner_step2_body),
                                )
                                PartnerStep(
                                    stringResource(R.string.conversations_partner_step3_title),
                                    stringResource(R.string.conversations_partner_step3_body),
                                )
                                BasicText(
                                    text = stringResource(R.string.conversations_partner_unavailable),
                                    style = type.caption.copy(color = colors.fg2),
                                )
                            }
                        }
                    }
                }
            }
        }

        if (tick < 0) BasicText("")
    }

    val opts = vm.options
    if (showCreateRoom && opts != null) {
        CreateRoomSheet(
            vm = vm,
            options = opts,
            onDismiss = { showCreateRoom = false },
            onCreated = {
                showCreateRoom = false
                tick++
            },
        )
    }

    val currentSettings = vm.settings
    if (showSettings && currentSettings != null) {
        ConversationSettingsSheet(
            vm = vm,
            current = currentSettings,
            onDismiss = { showSettings = false },
            onSaved = {
                showSettings = false
                tick++
            },
        )
    }
}

@Composable
private fun PartnerStep(title: String, body: String) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        BasicText(title, style = type.small.copy(color = colors.fg, fontWeight = FontWeight.SemiBold))
        BasicText(body, style = type.caption.copy(color = colors.fg2))
    }
}

@Composable
private fun ConversationRowItem(
    item: ConversationSummary,
    onClick: () -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    val isNotice = item.kind == "notice_discussion"

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = sp.s4, vertical = sp.s3),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(sp.s3),
        ) {
            Box(
                modifier = Modifier
                    .size(46.dp)
                    .clip(RoundedCornerShape(sp.radiusCard))
                    .background(if (isNotice) colors.secondUi.copy(alpha = 0.14f) else colors.mainTint),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painter = painterResource(if (isNotice) R.drawable.ic_inbox else R.drawable.ic_users),
                    contentDescription = null,
                    tint = if (isNotice) colors.secondUi else colors.main,
                    modifier = Modifier.size(20.dp),
                )
            }

            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                ) {
                    Row(
                        modifier = Modifier.weight(1f),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        BasicText(
                            text = item.name,
                            style = type.bodyStrong.copy(color = colors.fg),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        if (item.muted) {
                            Icon(
                                painter = painterResource(R.drawable.ic_bell),
                                contentDescription = null,
                                tint = colors.stone,
                                modifier = Modifier.size(13.dp),
                            )
                        }
                    }
                    BasicText(
                        text = relativeTimeLabel(item.updatedAt),
                        style = type.caption.copy(
                            color = if (item.unreadCount > 0) colors.mainText else colors.fg2,
                            fontFeatureSettings = "tnum",
                        ),
                    )
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                ) {
                    val preview = item.latestExcerpt?.takeIf { it.isNotBlank() }
                        ?: item.purpose.takeIf { it.isNotBlank() }
                        ?: stringResource(R.string.conversations_empty_chat)
                    BasicText(
                        text = preview,
                        style = type.small.copy(
                            color = if (item.unreadCount > 0) colors.fg else colors.fg2,
                            textDirection = TextDirection.Content,
                        ),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    if (item.unreadCount > 0) {
                        Box(
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(colors.main)
                                .padding(horizontal = 7.dp, vertical = 2.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            BasicText(
                                text = "${item.unreadCount}",
                                style = type.caption.copy(
                                    color = colors.onMain,
                                    fontWeight = FontWeight.SemiBold,
                                    fontFeatureSettings = "tnum",
                                ),
                            )
                        }
                    }
                }
            }
        }
        Hairline(modifier = Modifier.padding(start = 74.dp))
    }
}

// MARK: - Detail screen

private sealed class ActionPrompt {
    data class Report(val post: ConversationPostItem) : ActionPrompt()
    data class Hide(val post: ConversationPostItem) : ActionPrompt()
    data class Correct(val post: ConversationPostItem) : ActionPrompt()
    data class RoomState(val action: String, val title: String) : ActionPrompt()
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ConversationDetailScreen(
    api: ConversationsApi,
    schoolId: String,
    role: String,
    conversationId: String,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val vm = remember(api, schoolId, role) { ConversationsViewModel(api, schoolId, role) }
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    var tick by remember { mutableIntStateOf(0) }
    var draft by remember(conversationId) { mutableStateOf(vm.draftFor(conversationId, "public")) }
    var replyTarget by remember(conversationId) { mutableStateOf<ConversationPostItem?>(null) }
    var highlightedPostId by remember(conversationId) { mutableStateOf<String?>(null) }
    var showCreatePoll by remember { mutableStateOf(false) }
    var activePrompt by remember { mutableStateOf<ActionPrompt?>(null) }
    var showGuardianNotice by remember(conversationId) { mutableStateOf(true) }
    var roomMenuExpanded by remember { mutableStateOf(false) }
    var toastText by remember { mutableStateOf<String?>(null) }
    var isRefreshing by remember { mutableStateOf(false) }
    var hasScrolledInitially by remember(conversationId) { mutableStateOf(false) }

    LaunchedEffect(vm, conversationId) {
        vm.syncConversation(conversationId, fullReload = true)
        tick++
    }

    DisposableEffect(vm, conversationId) {
        val handle = vm.connectLive(
            onStateChanged = { connected -> scope.launch { vm.updateLiveConnected(connected) } },
            onRefresh = {
                scope.launch {
                    vm.syncConversation(conversationId, fullReload = false)
                }
            },
        )
        onDispose { handle?.close() }
    }

    val lastPostId = vm.posts.lastOrNull()?.id
    LaunchedEffect(lastPostId, vm.pendingSends.size) {
        val total = vm.posts.size + vm.pendingSends.size
        if (total > 0) {
            if (!hasScrolledInitially) {
                hasScrolledInitially = true
                listState.scrollToItem(total - 1)
            } else {
                listState.animateScrollToItem(total - 1)
            }
        }
    }

    fun jumpToPost(postId: String) {
        val idx = vm.posts.indexOfFirst { it.id == postId }
        if (idx >= 0) {
            scope.launch {
                listState.animateScrollToItem(idx)
                highlightedPostId = postId
                delay(1500)
                if (highlightedPostId == postId) highlightedPostId = null
            }
        }
    }

    val sp = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val summary = vm.activeSummary

    if (vm.accessDenied) {
        Box(
            modifier = modifier
                .fillMaxSize()
                .background(colors.bg),
            contentAlignment = Alignment.Center,
        ) {
            MbEmptyState(
                text = stringResource(R.string.conversations_error_denied),
                icon = R.drawable.ic_lock,
            )
        }
        return
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(colors.bg)
            .navigationBarsPadding()
            .imePadding(),
    ) {
        // Single unified room toolbar (back + room name/status + mute + menu)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(colors.bg)
                .padding(horizontal = sp.s3, vertical = sp.s2),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(sp.s2),
        ) {
            if (onBack != null) {
                val backDesc = stringResource(R.string.action_back)
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(CircleShape)
                        .background(colors.raised)
                        .border(sp.hair, colors.line, CircleShape)
                        .clickable(role = Role.Button, onClick = onBack)
                        .semantics { contentDescription = backDesc },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(R.drawable.ic_arrow_left),
                        contentDescription = null,
                        tint = colors.fg,
                        modifier = Modifier.size(18.dp),
                    )
                }
            }

            if (summary != null) {
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    BasicText(
                        text = summary.name,
                        style = type.heading.copy(color = colors.fg),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(7.dp)
                                .clip(CircleShape)
                                .background(if (vm.isLiveConnected) colors.present else colors.stone),
                        )
                        BasicText(
                            text = "${summary.memberCount} ${stringResource(R.string.conversations_members_count)}",
                            style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
                        )
                        if (summary.muted) {
                            BasicText(
                                text = "· ${stringResource(R.string.conversations_muted)}",
                                style = type.caption.copy(color = colors.fg2),
                            )
                        }
                    }
                }

                if (summary.kind == "group_room") {
                    val muteDesc = stringResource(if (summary.muted) R.string.conversations_unmute else R.string.conversations_mute)
                    Box(
                        modifier = Modifier
                            .size(36.dp)
                            .clip(CircleShape)
                            .background(if (summary.muted) colors.surface else colors.raised)
                            .border(sp.hair, colors.line, CircleShape)
                            .alpha(if (summary.muted) 0.6f else 1f)
                            .clickable(role = Role.Button) {
                                scope.launch { vm.toggleMute(conversationId); tick++ }
                            }
                            .semantics { contentDescription = muteDesc },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_bell),
                            contentDescription = null,
                            tint = if (summary.muted) colors.stone else colors.fg,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }

                Box {
                    val moreDesc = stringResource(R.string.conversations_title)
                    Box(
                        modifier = Modifier
                            .size(36.dp)
                            .clip(CircleShape)
                            .background(colors.raised)
                            .border(sp.hair, colors.line, CircleShape)
                            .clickable(role = Role.Button) { roomMenuExpanded = true }
                            .semantics { contentDescription = moreDesc },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_ellipsis),
                            contentDescription = null,
                            tint = colors.fg,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    val closeLabel = stringResource(R.string.conversations_close)
                    val reopenLabel = stringResource(R.string.conversations_reopen)
                    val archiveLabel = stringResource(R.string.conversations_archive)
                    DropdownMenu(
                        expanded = roomMenuExpanded,
                        onDismissRequest = { roomMenuExpanded = false },
                        containerColor = colors.raised,
                    ) {
                        DropdownMenuItem(
                            leadingIcon = {
                                Icon(painterResource(R.drawable.ic_refresh_cw), null, tint = colors.fg, modifier = Modifier.size(18.dp))
                            },
                            text = { BasicText(stringResource(R.string.conversations_refresh), style = type.body.copy(color = colors.fg)) },
                            onClick = {
                                roomMenuExpanded = false
                                scope.launch { vm.syncConversation(conversationId, fullReload = true); tick++ }
                            },
                        )
                        if (summary.kind == "group_room") {
                            DropdownMenuItem(
                                leadingIcon = {
                                    Icon(painterResource(R.drawable.ic_bell), null, tint = colors.fg, modifier = Modifier.size(18.dp))
                                },
                                text = {
                                    BasicText(
                                        stringResource(if (summary.muted) R.string.conversations_unmute else R.string.conversations_mute),
                                        style = type.body.copy(color = colors.fg),
                                    )
                                },
                                onClick = {
                                    roomMenuExpanded = false
                                    scope.launch { vm.toggleMute(conversationId); tick++ }
                                },
                            )
                        }
                        if (summary.canModerate) {
                            if (summary.state == "active") {
                                DropdownMenuItem(
                                    leadingIcon = {
                                        Icon(painterResource(R.drawable.ic_lock), null, tint = colors.fg, modifier = Modifier.size(18.dp))
                                    },
                                    text = { BasicText(closeLabel, style = type.body.copy(color = colors.fg)) },
                                    onClick = {
                                        roomMenuExpanded = false
                                        activePrompt = ActionPrompt.RoomState("close", closeLabel)
                                    },
                                )
                            } else if (summary.state == "closed") {
                                DropdownMenuItem(
                                    leadingIcon = {
                                        Icon(painterResource(R.drawable.ic_lock), null, tint = colors.fg, modifier = Modifier.size(18.dp))
                                    },
                                    text = { BasicText(reopenLabel, style = type.body.copy(color = colors.fg)) },
                                    onClick = {
                                        roomMenuExpanded = false
                                        activePrompt = ActionPrompt.RoomState("reopen", reopenLabel)
                                    },
                                )
                            }
                            if (summary.state != "archived") {
                                DropdownMenuItem(
                                    leadingIcon = {
                                        Icon(painterResource(R.drawable.ic_trash_2), null, tint = colors.absent, modifier = Modifier.size(18.dp))
                                    },
                                    text = { BasicText(archiveLabel, style = type.body.copy(color = colors.absent)) },
                                    onClick = {
                                        roomMenuExpanded = false
                                        activePrompt = ActionPrompt.RoomState("archive", archiveLabel)
                                    },
                                )
                            }
                        }
                    }
                }
            } else {
                Spacer(Modifier.weight(1f))
            }
        }
        Hairline()

        if (summary != null) {

            // Pinned post strip (tappable to jump)
            summary.pinnedText?.takeIf { it.isNotBlank() }?.let { pinned ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(colors.surface)
                        .clickable { summary.pinnedPostId?.let(::jumpToPost) }
                        .padding(horizontal = sp.s4, vertical = sp.s2),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                ) {
                    Box(
                        modifier = Modifier
                            .width(3.dp)
                            .height(28.dp)
                            .clip(CircleShape)
                            .background(colors.main),
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        BasicText(
                            text = stringResource(R.string.conversations_pinned),
                            style = type.caption.copy(color = colors.mainText, fontWeight = FontWeight.SemiBold),
                        )
                        BasicText(
                            text = pinned,
                            style = type.caption.copy(color = colors.fg, textDirection = TextDirection.Content),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
                Hairline()
            }

            // Dismissible guardian/public warning strip
            if (showGuardianNotice && (summary.includesGuardians || summary.kind == "notice_discussion")) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(colors.surface.copy(alpha = 0.65f))
                        .padding(horizontal = sp.s4, vertical = sp.s2),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                ) {
                    Icon(
                        painter = painterResource(R.drawable.ic_info),
                        contentDescription = null,
                        tint = colors.fg2,
                        modifier = Modifier.size(14.dp),
                    )
                    BasicText(
                        text = stringResource(
                            if (summary.kind == "notice_discussion") R.string.conversations_public_warning
                            else R.string.conversations_guardian_warning,
                        ),
                        style = type.caption.copy(color = colors.fg2),
                        modifier = Modifier.weight(1f),
                    )
                    Box(
                        modifier = Modifier
                            .size(24.dp)
                            .clickable { showGuardianNotice = false },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_x),
                            contentDescription = stringResource(R.string.conversations_cancel),
                            tint = colors.fg2,
                            modifier = Modifier.size(14.dp),
                        )
                    }
                }
                Hairline()
            }

            // Read-only state banner
            if (!summary.canPost) {
                val stateRes = when (summary.state) {
                    "closed" -> R.string.conversations_closed_banner
                    "paused" -> R.string.conversations_paused_banner
                    "archived" -> R.string.conversations_archived_banner
                    else -> R.string.conversations_disabled_banner
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(colors.surface)
                        .padding(horizontal = sp.s4, vertical = sp.s2),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                ) {
                    Icon(
                        painter = painterResource(R.drawable.ic_lock),
                        contentDescription = null,
                        tint = colors.fg2,
                        modifier = Modifier.size(15.dp),
                    )
                    BasicText(
                        text = stringResource(stateRes),
                        style = type.caption.copy(color = colors.fg2),
                        modifier = Modifier.weight(1f),
                    )
                }
                Hairline()
            }
        }

        toastText?.let { msg ->
            MbBanner(
                kind = MbBannerKind.Info,
                text = msg,
                modifier = Modifier.padding(horizontal = sp.s4, vertical = sp.s2),
            )
        }

        vm.lastError?.takeIf { it.isNotBlank() }?.let { err ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = err,
                modifier = Modifier.padding(horizontal = sp.s4, vertical = sp.s2),
            )
        }

        // Message list
        PullToRefreshBox(
            isRefreshing = isRefreshing,
            onRefresh = {
                isRefreshing = true
                scope.launch {
                    vm.syncConversation(conversationId, fullReload = true)
                    isRefreshing = false
                    tick++
                }
            },
            modifier = Modifier.weight(1f),
        ) {
            if (vm.posts.isEmpty() && vm.pendingSends.isEmpty()) {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    MbEmptyState(
                        text = stringResource(
                            if (summary?.kind == "notice_discussion") R.string.conversations_empty_discussion
                            else R.string.conversations_empty_chat,
                        ),
                        icon = R.drawable.ic_message_circle,
                    )
                }
            } else {
                LazyColumn(
                    state = listState,
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(horizontal = sp.s3),
                    verticalArrangement = Arrangement.spacedBy(sp.s3),
                ) {
                    item(key = "top-spacer") { Spacer(Modifier.height(sp.s1)) }

                    items(vm.posts, key = { it.id }) { post ->
                        val pinReason = stringResource(
                            if (summary?.pinnedPostId == post.id) R.string.conversations_unpin
                            else R.string.conversations_pin,
                        )
                        ConversationPostBubble(
                            post = post,
                            summary = summary,
                            isHighlighted = highlightedPostId == post.id,
                            onTapQuote = ::jumpToPost,
                            onVote = { kind, active, optionId ->
                                scope.launch {
                                    vm.vote(conversationId, post.id, kind, active, optionId)
                                    tick++
                                }
                            },
                            onReply = { replyTarget = post },
                            onReport = { activePrompt = ActionPrompt.Report(post) },
                            onCorrect = { activePrompt = ActionPrompt.Correct(post) },
                            onPinToggle = {
                                val action = if (summary?.pinnedPostId == post.id) "unpin_post" else "pin_post"
                                scope.launch {
                                    vm.moderate(conversationId, action, pinReason, targetPostId = post.id)
                                    tick++
                                }
                            },
                            onHide = { activePrompt = ActionPrompt.Hide(post) },
                        )
                    }

                    items(vm.pendingSends, key = { it.clientId }) { p ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(sp.radiusCard))
                                .background(colors.surface)
                                .border(sp.hair, colors.line, RoundedCornerShape(sp.radiusCard))
                                .padding(sp.s3),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            BasicText(
                                text = p.text,
                                style = type.body.copy(color = colors.fg2, textDirection = TextDirection.Content),
                                modifier = Modifier.weight(1f),
                            )
                            Spacer(Modifier.width(sp.s2))
                            if (p.failed) {
                                MbButton(
                                    text = stringResource(R.string.conversations_retry),
                                    variant = MbButtonVariant.Secondary,
                                    onClick = { scope.launch { vm.retryPending(p.clientId); tick++ } },
                                )
                            } else {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(14.dp),
                                        strokeWidth = 2.dp,
                                        color = colors.main,
                                    )
                                    BasicText(
                                        text = stringResource(R.string.conversations_pending),
                                        style = type.caption.copy(color = colors.fg2),
                                    )
                                }
                            }
                        }
                    }

                    item(key = "bottom-spacer") { Spacer(Modifier.height(sp.s2)) }
                }
            }
        }

        // Pinned bottom composer
        if (summary?.canPost == true) {
            Hairline()

            replyTarget?.let { target ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(colors.surface)
                        .padding(horizontal = sp.s4, vertical = sp.s2),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                ) {
                    Box(
                        modifier = Modifier
                            .width(3.dp)
                            .height(30.dp)
                            .clip(CircleShape)
                            .background(colors.main),
                    )
                    Column(modifier = Modifier.weight(1f)) {
                        BasicText(
                            text = "${stringResource(R.string.conversations_replying_to)} ${target.authorLabel}",
                            style = type.caption.copy(color = colors.mainText, fontWeight = FontWeight.SemiBold),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        BasicText(
                            text = clampedQuote(target.body),
                            style = type.caption.copy(color = colors.fg2, textDirection = TextDirection.Content),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    Box(
                        modifier = Modifier
                            .size(30.dp)
                            .clip(CircleShape)
                            .clickable { replyTarget = null },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_x),
                            contentDescription = stringResource(R.string.conversations_cancel),
                            tint = colors.fg2,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
                Hairline()
            }

            val canSend = draft.trim().isNotEmpty()
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(colors.bg)
                    .padding(horizontal = sp.s3, vertical = sp.s2),
                verticalAlignment = Alignment.Bottom,
                horizontalArrangement = Arrangement.spacedBy(sp.s2),
            ) {
                if (summary.kind == "group_room") {
                    val pollDesc = stringResource(R.string.conversations_poll_create)
                    Box(
                        modifier = Modifier
                            .size(40.dp)
                            .clip(CircleShape)
                            .background(colors.mainTint)
                            .clickable(role = Role.Button) { showCreatePoll = true }
                            .semantics { contentDescription = pollDesc },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_chart_bar),
                            contentDescription = null,
                            tint = colors.main,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }

                Box(
                    modifier = Modifier
                        .weight(1f)
                        .heightIn(min = 40.dp, max = 128.dp)
                        .clip(RoundedCornerShape(20.dp))
                        .background(colors.raised)
                        .border(sp.hair, colors.line, RoundedCornerShape(20.dp))
                        .padding(horizontal = sp.s3, vertical = 10.dp),
                    contentAlignment = Alignment.CenterStart,
                ) {
                    if (draft.isEmpty()) {
                        BasicText(
                            text = stringResource(
                                if (summary.kind == "group_room") R.string.conversations_placeholder_chat
                                else R.string.conversations_placeholder_question,
                            ),
                            style = type.body.copy(color = colors.fg2),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    BasicTextField(
                        value = draft,
                        onValueChange = { next ->
                            draft = next
                            vm.setDraft(conversationId, "public", next, replyTarget?.id ?: "root")
                        },
                        maxLines = 5,
                        textStyle = type.body.copy(color = colors.fg, textDirection = TextDirection.Content),
                        cursorBrush = SolidColor(colors.main),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                val sendDesc = stringResource(
                    if (summary.kind == "group_room") R.string.conversations_send_chat
                    else R.string.conversations_send_public,
                )
                Box(
                    modifier = Modifier
                        .size(40.dp)
                        .clip(CircleShape)
                        .background(if (canSend) colors.main else colors.surface)
                        .clickable(enabled = canSend, role = Role.Button) {
                            val textToSend = draft
                            val parent = if (summary.kind == "notice_discussion") replyTarget?.id else null
                            val quote = if (summary.kind == "group_room") replyTarget?.id else null
                            draft = ""
                            replyTarget = null
                            scope.launch {
                                vm.sendPost(conversationId, "public", textToSend, parent, quote)
                                tick++
                            }
                        }
                        .semantics { contentDescription = sendDesc },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(R.drawable.ic_send),
                        contentDescription = null,
                        tint = if (canSend) colors.onMain else colors.stone,
                        modifier = Modifier.size(19.dp),
                    )
                }
            }
        }

        if (tick < 0) BasicText("")
    }

    if (showCreatePoll) {
        CreatePollSheet(
            onDismiss = { showCreatePoll = false },
            onCreate = { question, options ->
                showCreatePoll = false
                scope.launch {
                    vm.sendPost(conversationId, "public", question, pollOptions = options)
                    tick++
                }
            },
        )
    }

    val prompt = activePrompt
    if (prompt != null) {
        val reportSentMsg = stringResource(R.string.conversations_report_sent)
        ActionReasonDialog(
            prompt = prompt,
            onDismiss = { activePrompt = null },
            onSubmit = { reason, correctionText ->
                activePrompt = null
                scope.launch {
                    when (prompt) {
                        is ActionPrompt.Report -> {
                            vm.report(conversationId, prompt.post.id, reason)
                            toastText = reportSentMsg
                            delay(2500)
                            if (toastText == reportSentMsg) toastText = null
                        }
                        is ActionPrompt.Hide -> vm.moderate(conversationId, "hide_post", reason, targetPostId = prompt.post.id)
                        is ActionPrompt.Correct -> vm.moderate(
                            conversationId,
                            "correction",
                            reason,
                            targetPostId = prompt.post.id,
                            correctionText = correctionText,
                        )
                        is ActionPrompt.RoomState -> vm.moderate(conversationId, prompt.action, reason)
                    }
                    tick++
                }
            },
        )
    }
}

// MARK: - Message bubble

@Composable
private fun ConversationPostBubble(
    post: ConversationPostItem,
    summary: ConversationSummary?,
    isHighlighted: Boolean,
    onTapQuote: (String) -> Unit,
    onVote: (kind: String, active: Boolean, optionId: String?) -> Unit,
    onReply: () -> Unit,
    onReport: () -> Unit,
    onCorrect: () -> Unit,
    onPinToggle: () -> Unit,
    onHide: () -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    var menuExpanded by remember { mutableStateOf(false) }

    val targetFill = when {
        isHighlighted -> colors.mainTint
        post.isOfficialAnswer -> colors.present.copy(alpha = 0.09f)
        post.isOwn -> colors.mainTint.copy(alpha = 0.55f)
        else -> colors.raised
    }
    val targetBorder = when {
        isHighlighted -> colors.main
        post.isOfficialAnswer -> colors.present.copy(alpha = 0.35f)
        post.isOwn -> colors.main.copy(alpha = 0.22f)
        else -> colors.line
    }
    val fill by animateColorAsState(targetFill, label = "bubbleFill")
    val border by animateColorAsState(targetBorder, label = "bubbleBorder")
    val isPinned = summary?.pinnedPostId == post.id
    val isCompact = post.body.length < 28 && post.quotedPost == null && post.pollOptions.isEmpty()
    val bubbleShape = RoundedCornerShape(
        topStart = if (post.isOwn) 6.dp else sp.radiusCard,
        topEnd = if (post.isOwn) sp.radiusCard else 6.dp,
        bottomStart = sp.radiusCard,
        bottomEnd = sp.radiusCard,
    )

    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = if (post.isOwn) Arrangement.Start else Arrangement.End,
    ) {
        if (!post.isOwn) Spacer(Modifier.width(52.dp))

        Column(
            modifier = Modifier
                .weight(1f, fill = false)
                .widthIn(min = 210.dp, max = if (isCompact) 275.dp else 360.dp)
                .clip(bubbleShape)
                .background(fill)
                .border(if (isHighlighted) 1.5.dp else sp.hair, border, bubbleShape)
                .padding(horizontal = sp.s3, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(sp.s2),
        ) {
            // Author + badges + relative timestamp
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(sp.s2),
            ) {
                Box(
                    modifier = Modifier
                        .size(26.dp)
                        .clip(CircleShape)
                        .background(if (post.isOwn) colors.main.copy(alpha = 0.16f) else colors.surface),
                    contentAlignment = Alignment.Center,
                ) {
                    BasicText(
                        text = initialsFor(post.authorLabel),
                        style = type.caption.copy(
                            color = if (post.isOwn) colors.mainText else colors.fg,
                            fontWeight = FontWeight.SemiBold,
                        ),
                    )
                }

                BasicText(
                    text = post.authorLabel,
                    style = type.small.copy(color = colors.fg, fontWeight = FontWeight.SemiBold),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false),
                )

                if (post.isOfficialAnswer) {
                    Row(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(colors.present.copy(alpha = 0.12f))
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_circle_check),
                            contentDescription = null,
                            tint = colors.present,
                            modifier = Modifier.size(12.dp),
                        )
                        BasicText(
                            text = stringResource(R.string.conversations_official_answer),
                            style = type.caption.copy(color = colors.present, fontWeight = FontWeight.SemiBold),
                        )
                    }
                }

                if (isPinned) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(colors.mainTint)
                            .padding(horizontal = 6.dp, vertical = 2.dp),
                    ) {
                        BasicText(
                            text = stringResource(R.string.conversations_pinned),
                            style = type.caption.copy(color = colors.mainText),
                        )
                    }
                }

                Spacer(Modifier.weight(1f))

                BasicText(
                    text = relativeTimeLabel(post.createdAt),
                    style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
                )
            }

            if (post.correctsPostId != null) {
                BasicText(
                    text = stringResource(R.string.conversations_correction_label),
                    style = type.caption.copy(color = colors.mainText),
                )
            }

            // Quoted reply (strictly 2 lines, clickable jump)
            post.quotedPost?.let { q ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(sp.radiusControl))
                        .background(colors.surface.copy(alpha = 0.85f))
                        .clickable { onTapQuote(q.postId) }
                        .padding(horizontal = sp.s2, vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .width(3.dp)
                            .height(32.dp)
                            .clip(CircleShape)
                            .background(colors.main),
                    )
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        BasicText(
                            text = q.authorLabel,
                            style = type.caption.copy(color = colors.mainText, fontWeight = FontWeight.SemiBold),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        BasicText(
                            text = clampedQuote(q.body),
                            style = type.caption.copy(color = colors.fg2, textDirection = TextDirection.Content),
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }

            // Body
            BasicText(
                text = post.body,
                style = type.body.copy(color = colors.fg, textDirection = TextDirection.Content),
            )

            // Interactive bar-filled poll options
            if (post.pollOptions.isNotEmpty()) {
                PollOptionsCard(
                    options = post.pollOptions,
                    canVote = summary?.canPost == true,
                    onSelect = { optId -> onVote("poll", true, optId) },
                )
            }

            // Action bar: Reply 1st from leading edge (right in RTL), Like 2nd (grows into free middle), ⋯ on trailing edge
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(32.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(sp.s2),
            ) {
                if (summary?.canPost == true) {
                    val replyDesc = stringResource(R.string.conversations_reply)
                    Box(
                        modifier = Modifier
                            .size(32.dp)
                            .clip(CircleShape)
                            .clickable(role = Role.Button, onClick = onReply)
                            .semantics { contentDescription = replyDesc },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_reply),
                            contentDescription = null,
                            tint = colors.fg2,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }

                if (summary?.kind == "notice_discussion" && post.kind == "question") {
                    ReactionIconButton(
                        active = post.usefulVoted,
                        count = post.usefulCount,
                        label = stringResource(R.string.conversations_useful),
                        onClick = { onVote("useful", !post.usefulVoted, null) },
                    )
                } else if (summary?.kind == "group_room") {
                    ReactionIconButton(
                        active = post.liked,
                        count = post.likeCount,
                        label = stringResource(R.string.conversations_like),
                        onClick = { onVote("like", !post.liked, null) },
                    )
                }

                Spacer(Modifier.weight(1f))

                Box {
                    val menuDesc = stringResource(R.string.conversations_title)
                    Box(
                        modifier = Modifier
                            .size(32.dp)
                            .clip(CircleShape)
                            .clickable(role = Role.Button) { menuExpanded = true }
                            .semantics { contentDescription = menuDesc },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_ellipsis),
                            contentDescription = null,
                            tint = colors.fg2,
                            modifier = Modifier.size(16.dp),
                        )
                    }

                    DropdownMenu(
                        expanded = menuExpanded,
                        onDismissRequest = { menuExpanded = false },
                        containerColor = colors.raised,
                    ) {
                        if (post.isOwn || summary?.canModerate == true) {
                            DropdownMenuItem(
                                leadingIcon = {
                                    Icon(painterResource(R.drawable.ic_pencil), null, tint = colors.fg, modifier = Modifier.size(18.dp))
                                },
                                text = { BasicText(stringResource(R.string.conversations_correct), style = type.body.copy(color = colors.fg)) },
                                onClick = { menuExpanded = false; onCorrect() },
                            )
                        }
                        if (summary?.canModerate == true) {
                            DropdownMenuItem(
                                leadingIcon = {
                                    Icon(painterResource(R.drawable.ic_check), null, tint = colors.fg, modifier = Modifier.size(18.dp))
                                },
                                text = {
                                    BasicText(
                                        stringResource(if (isPinned) R.string.conversations_unpin else R.string.conversations_pin),
                                        style = type.body.copy(color = colors.fg),
                                    )
                                },
                                onClick = { menuExpanded = false; onPinToggle() },
                            )
                            DropdownMenuItem(
                                leadingIcon = {
                                    Icon(painterResource(R.drawable.ic_eye_off), null, tint = colors.absent, modifier = Modifier.size(18.dp))
                                },
                                text = { BasicText(stringResource(R.string.conversations_hide), style = type.body.copy(color = colors.absent)) },
                                onClick = { menuExpanded = false; onHide() },
                            )
                        }
                        DropdownMenuItem(
                            leadingIcon = {
                                Icon(painterResource(R.drawable.ic_triangle_alert), null, tint = colors.absent, modifier = Modifier.size(18.dp))
                            },
                            text = { BasicText(stringResource(R.string.conversations_report), style = type.body.copy(color = colors.absent)) },
                            onClick = { menuExpanded = false; onReport() },
                        )
                    }
                }
            }
        }

        if (post.isOwn) Spacer(Modifier.width(52.dp))
    }
}

@Composable
private fun ReactionIconButton(
    active: Boolean,
    count: Int,
    label: String,
    onClick: () -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    val desc = if (count > 0) "$label $count" else label

    Row(
        modifier = Modifier
            .height(32.dp)
            .clip(CircleShape)
            .background(if (active) colors.mainTint else Color.Transparent)
            .border(
                sp.hair,
                if (active) colors.main.copy(alpha = 0.32f) else Color.Transparent,
                CircleShape,
            )
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = if (count > 0) 9.dp else 7.dp)
            .semantics { contentDescription = desc },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Icon(
            painter = painterResource(R.drawable.ic_thumbs_up),
            contentDescription = null,
            tint = if (active) colors.main else colors.fg2,
            modifier = Modifier.size(15.dp),
        )
        if (count > 0) {
            BasicText(
                text = "$count",
                style = type.caption.copy(
                    color = if (active) colors.mainText else colors.fg2,
                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                    fontFeatureSettings = "tnum",
                ),
            )
        }
    }
}

@Composable
private fun PollOptionsCard(
    options: List<PollOptionItem>,
    canVote: Boolean,
    onSelect: (String) -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    val totalVotes = options.sumOf { it.votes }

    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        options.forEach { opt ->
            val rawFraction = if (totalVotes > 0) opt.votes.toFloat() / totalVotes.toFloat() else 0f
            val fraction by animateFloatAsState(rawFraction, label = "pollFill")
            val percent = (rawFraction * 100f).roundToInt()
            val shape = RoundedCornerShape(sp.radiusControl)

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 40.dp)
                    .clip(shape)
                    .background(colors.bg.copy(alpha = 0.6f))
                    .border(
                        if (opt.selected) 1.2.dp else sp.hair,
                        if (opt.selected) colors.main else colors.line,
                        shape,
                    )
                    .clickable(enabled = canVote, role = Role.Button) { onSelect(opt.id) },
            ) {
                if (fraction > 0f) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth(fraction)
                            .matchParentSize()
                            .background(if (opt.selected) colors.main.copy(alpha = 0.18f) else colors.surface),
                    )
                }
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = sp.s3, vertical = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                ) {
                    if (opt.selected) {
                        Icon(
                            painter = painterResource(R.drawable.ic_circle_check),
                            contentDescription = null,
                            tint = colors.main,
                            modifier = Modifier.size(16.dp),
                        )
                    } else {
                        Box(
                            modifier = Modifier
                                .size(15.dp)
                                .border(1.5.dp, colors.stone, CircleShape),
                        )
                    }
                    BasicText(
                        text = opt.label,
                        style = (if (opt.selected) type.bodyStrong else type.small).copy(
                            color = colors.fg,
                            textDirection = TextDirection.Content,
                        ),
                        modifier = Modifier.weight(1f),
                    )
                    if (totalVotes > 0) {
                        BasicText(
                            text = "$percent%",
                            style = type.caption.copy(
                                color = if (opt.selected) colors.mainText else colors.fg2,
                                fontWeight = FontWeight.SemiBold,
                                fontFeatureSettings = "tnum",
                            ),
                        )
                    }
                }
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(sp.s2)) {
            BasicText(
                text = "$totalVotes ${stringResource(R.string.conversations_poll_votes)}",
                style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
            )
            if (canVote) {
                BasicText(
                    text = "· ${stringResource(R.string.conversations_poll_vote_hint)}",
                    style = type.caption.copy(color = colors.fg2),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}

// MARK: - Sheets & Dialogs

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CreatePollSheet(
    onDismiss: () -> Unit,
    onCreate: (question: String, options: List<String>) -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    var question by remember { mutableStateOf("") }
    val options = remember { mutableStateListOf("", "") }
    val cleaned = options.map { it.trim() }.filter { it.isNotEmpty() }
    val canSubmit = question.trim().isNotEmpty() && cleaned.size >= 2
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState, containerColor = colors.bg) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = sp.s4)
                .padding(bottom = sp.s6),
            verticalArrangement = Arrangement.spacedBy(sp.s3),
        ) {
            BasicText(
                text = stringResource(R.string.conversations_poll_create),
                style = type.heading.copy(color = colors.fg),
            )
            MbTextField(
                label = stringResource(R.string.conversations_poll_question),
                value = question,
                onValueChange = { question = it },
            )
            options.forEachIndexed { idx, value ->
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                ) {
                    MbTextField(
                        label = "${stringResource(R.string.conversations_poll_option)} ${idx + 1}",
                        value = value,
                        onValueChange = { options[idx] = it },
                        modifier = Modifier.weight(1f),
                    )
                    if (options.size > 2) {
                        Box(
                            modifier = Modifier
                                .size(34.dp)
                                .clip(CircleShape)
                                .background(colors.surface)
                                .clickable { options.removeAt(idx) },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                painter = painterResource(R.drawable.ic_x),
                                contentDescription = stringResource(R.string.conversations_cancel),
                                tint = colors.fg2,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
            }
            if (options.size < 6) {
                MbButton(
                    text = stringResource(R.string.conversations_poll_option),
                    variant = MbButtonVariant.Secondary,
                    onClick = { options.add("") },
                )
            }
            MbButton(
                text = stringResource(R.string.conversations_poll_create),
                variant = MbButtonVariant.Primary,
                size = MbButtonSize.Wide,
                enabled = canSubmit,
                onClick = { onCreate(question.trim(), cleaned) },
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CreateRoomSheet(
    vm: ConversationsViewModel,
    options: ConversationOptionsResult,
    onDismiss: () -> Unit,
    onCreated: (String) -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    val scope = rememberCoroutineScope()

    var name by remember { mutableStateOf("") }
    var purpose by remember { mutableStateOf("") }
    var allStaff by remember { mutableStateOf(false) }
    var teachersOnly by remember { mutableStateOf(false) }
    var groupTeachers by remember { mutableStateOf(setOf<String>()) }
    var groupGuardians by remember { mutableStateOf(setOf<String>()) }
    var committee by remember { mutableStateOf(setOf<String>()) }
    var showGroups by remember { mutableStateOf(true) }
    var showCommittee by remember { mutableStateOf(false) }
    var staffQuery by remember { mutableStateOf("") }
    var preview by remember { mutableStateOf<RoomPreviewResult?>(null) }
    var previewing by remember { mutableStateOf(false) }
    var creating by remember { mutableStateOf(false) }

    fun selectedSegments(): List<SegmentSpec> = buildList {
        if (allStaff) add(SegmentSpec("all_staff"))
        if (teachersOnly) add(SegmentSpec("teachers_only"))
        groupTeachers.sorted().forEach { add(SegmentSpec("group_teachers", groupId = it)) }
        groupGuardians.sorted().forEach { add(SegmentSpec("group_guardians", groupId = it)) }
        committee.sorted().forEach { add(SegmentSpec("committee_member", membershipId = it)) }
    }

    LaunchedEffect(allStaff, teachersOnly, groupTeachers, groupGuardians, committee) {
        val segs = selectedSegments()
        if (segs.isEmpty()) {
            preview = null
            previewing = false
            return@LaunchedEffect
        }
        previewing = true
        delay(200)
        preview = vm.previewRoom(segs)
        previewing = false
    }

    val filteredStaff = remember(options.staff, staffQuery) {
        val q = staffQuery.trim()
        if (q.isEmpty()) options.staff else options.staff.filter { it.second.contains(q, ignoreCase = true) }
    }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = colors.bg,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(0.86f)
                .navigationBarsPadding()
                .imePadding(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = sp.s4, vertical = sp.s2),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                BasicText(
                    text = stringResource(R.string.conversations_new_group),
                    style = type.heading.copy(color = colors.fg),
                )
                Box(
                    modifier = Modifier
                        .size(32.dp)
                        .clip(CircleShape)
                        .background(colors.surface)
                        .clickable(role = Role.Button, onClick = onDismiss),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(R.drawable.ic_x),
                        contentDescription = stringResource(R.string.conversations_cancel),
                        tint = colors.fg2,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
            Hairline()

            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = sp.s4, vertical = sp.s3),
                verticalArrangement = Arrangement.spacedBy(sp.s3),
            ) {
                vm.lastError?.takeIf { it.isNotBlank() }?.let { err ->
                    MbBanner(kind = MbBannerKind.Error, text = err)
                }
                MbTextField(
                    label = stringResource(R.string.conversations_room_name),
                    value = name,
                    onValueChange = { name = it },
                )
                MbTextField(
                    label = stringResource(R.string.conversations_room_purpose),
                    value = purpose,
                    onValueChange = { purpose = it },
                )
                BasicText(
                    text = stringResource(R.string.conversations_room_segments),
                    style = type.small.copy(color = colors.fg2, fontWeight = FontWeight.SemiBold),
                )

                // 1. School-wide staff toggles
                if (options.canTargetAllStaff || options.canTargetTeachersOnly) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(sp.radiusCard))
                            .background(colors.raised)
                            .border(sp.hair, colors.line, RoundedCornerShape(sp.radiusCard)),
                    ) {
                        if (options.canTargetAllStaff) {
                            AudienceCheckRow(stringResource(R.string.conversations_seg_all_staff), allStaff) {
                                allStaff = !allStaff
                            }
                        }
                        if (options.canTargetAllStaff && options.canTargetTeachersOnly) {
                            Hairline(modifier = Modifier.padding(start = sp.s3))
                        }
                        if (options.canTargetTeachersOnly) {
                            AudienceCheckRow(stringResource(R.string.conversations_seg_teachers_only), teachersOnly) {
                                teachersOnly = !teachersOnly
                            }
                        }
                    }
                }

                // 2. Classes / groups (1 clean row per class)
                if (options.groups.isNotEmpty()) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(sp.radiusCard))
                            .background(colors.raised)
                            .border(sp.hair, colors.line, RoundedCornerShape(sp.radiusCard)),
                    ) {
                        AudienceAccordionHeader(
                            title = stringResource(R.string.groups_title),
                            count = groupTeachers.size + groupGuardians.size,
                            expanded = showGroups,
                            onClick = { showGroups = !showGroups },
                        )
                        if (showGroups) {
                            Hairline()
                            options.groups.forEachIndexed { idx, (id, label) ->
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = sp.s3, vertical = 10.dp),
                                    verticalArrangement = Arrangement.spacedBy(sp.s2),
                                ) {
                                    BasicText(label, style = type.bodyStrong.copy(color = colors.fg))
                                    Row(horizontalArrangement = Arrangement.spacedBy(sp.s2)) {
                                        MiniRolePill(
                                            label = stringResource(R.string.conversations_seg_group_teachers),
                                            selected = id in groupTeachers,
                                            onClick = {
                                                groupTeachers = if (id in groupTeachers) groupTeachers - id else groupTeachers + id
                                            },
                                        )
                                        MiniRolePill(
                                            label = stringResource(R.string.conversations_seg_group_guardians),
                                            selected = id in groupGuardians,
                                            onClick = {
                                                groupGuardians = if (id in groupGuardians) groupGuardians - id else groupGuardians + id
                                            },
                                        )
                                    }
                                }
                                if (idx < options.groups.lastIndex) {
                                    Hairline(modifier = Modifier.padding(start = sp.s3))
                                }
                            }
                        }
                    }
                }

                // 3. Specific staff / committee (collapsed by default, searchable)
                if (options.staff.isNotEmpty()) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(sp.radiusCard))
                            .background(colors.raised)
                            .border(sp.hair, colors.line, RoundedCornerShape(sp.radiusCard)),
                    ) {
                        AudienceAccordionHeader(
                            title = stringResource(R.string.conversations_seg_committee),
                            count = committee.size,
                            expanded = showCommittee,
                            onClick = { showCommittee = !showCommittee },
                        )
                        if (showCommittee) {
                            Hairline()
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .background(colors.surface)
                                    .padding(horizontal = sp.s3, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(sp.s2),
                            ) {
                                Icon(painterResource(R.drawable.ic_search), null, tint = colors.fg2, modifier = Modifier.size(15.dp))
                                Box(modifier = Modifier.weight(1f)) {
                                    if (staffQuery.isEmpty()) {
                                        BasicText(stringResource(R.string.search_title), style = type.small.copy(color = colors.fg2))
                                    }
                                    BasicTextField(
                                        value = staffQuery,
                                        onValueChange = { staffQuery = it },
                                        singleLine = true,
                                        textStyle = type.small.copy(color = colors.fg, textDirection = TextDirection.Content),
                                        cursorBrush = SolidColor(colors.main),
                                        modifier = Modifier.fillMaxWidth(),
                                    )
                                }
                                if (staffQuery.isNotEmpty()) {
                                    Icon(
                                        painterResource(R.drawable.ic_x),
                                        contentDescription = stringResource(R.string.conversations_cancel),
                                        tint = colors.fg2,
                                        modifier = Modifier.size(15.dp).clickable { staffQuery = "" },
                                    )
                                }
                            }
                            Hairline()
                            filteredStaff.forEachIndexed { idx, (mid, label, _) ->
                                AudienceCheckRow(label, mid in committee) {
                                    committee = if (mid in committee) committee - mid else committee + mid
                                }
                                if (idx < filteredStaff.lastIndex) {
                                    Hairline(modifier = Modifier.padding(start = sp.s3))
                                }
                            }
                        }
                    }
                }
            }

            // Sticky live reach summary + Create CTA
            Hairline()
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(colors.bg)
                    .padding(horizontal = sp.s4, vertical = sp.s3),
                verticalArrangement = Arrangement.spacedBy(sp.s2),
            ) {
                if (previewing) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(sp.s2),
                    ) {
                        CircularProgressIndicator(modifier = Modifier.size(14.dp), strokeWidth = 2.dp, color = colors.main)
                        BasicText(stringResource(R.string.conversations_preview_reach), style = type.caption.copy(color = colors.fg2))
                    }
                } else {
                    preview?.let { p ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(sp.s2),
                        ) {
                            Icon(painterResource(R.drawable.ic_users), null, tint = colors.main, modifier = Modifier.size(15.dp))
                            BasicText(stringResource(R.string.conversations_preview_reach), style = type.caption.copy(color = colors.fg2))
                            BasicText("${p.uniqueReach}", style = type.bodyStrong.copy(color = colors.mainText))
                            Spacer(Modifier.weight(1f))
                            BasicText(
                                text = p.moderatorLabel,
                                style = type.caption.copy(color = colors.fg2),
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                        if (p.includesGuardians) {
                            BasicText(stringResource(R.string.conversations_guardian_warning), style = type.caption.copy(color = colors.fg2))
                        }
                    }
                }

                val currentPreview = preview
                MbButton(
                    text = stringResource(R.string.conversations_create_btn),
                    variant = MbButtonVariant.Primary,
                    size = MbButtonSize.Wide,
                    enabled = name.trim().isNotEmpty() && currentPreview != null && !previewing && !creating,
                    onClick = {
                        val p = currentPreview ?: return@MbButton
                        creating = true
                        scope.launch {
                            val created = vm.createRoom(name.trim(), purpose.trim(), selectedSegments(), p.previewToken)
                            creating = false
                            if (created != null) onCreated(created.id)
                        }
                    },
                )
            }
        }
    }
}

@Composable
private fun AudienceAccordionHeader(title: String, count: Int, expanded: Boolean, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = sp.s3, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(sp.s2),
    ) {
        BasicText(title, style = type.bodyStrong.copy(color = colors.fg))
        if (count > 0) {
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(colors.main)
                    .padding(horizontal = 7.dp, vertical = 1.dp),
                contentAlignment = Alignment.Center,
            ) {
                BasicText("$count", style = type.caption.copy(color = colors.onMain, fontWeight = FontWeight.SemiBold))
            }
        }
        Spacer(Modifier.weight(1f))
        Icon(
            painterResource(if (expanded) R.drawable.ic_chevron_up else R.drawable.ic_chevron_down),
            contentDescription = null,
            tint = colors.fg2,
            modifier = Modifier.size(15.dp),
        )
    }
}

@Composable
private fun AudienceCheckRow(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(if (selected) colors.mainTint.copy(alpha = 0.45f) else Color.Transparent)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = sp.s3, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(sp.s3),
    ) {
        if (selected) {
            Icon(painterResource(R.drawable.ic_circle_check), null, tint = colors.main, modifier = Modifier.size(18.dp))
        } else {
            Box(modifier = Modifier.size(17.dp).border(1.5.dp, colors.stone, CircleShape))
        }
        BasicText(
            text = label,
            style = (if (selected) type.bodyStrong else type.body).copy(color = colors.fg),
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun MiniRolePill(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    Row(
        modifier = Modifier
            .height(30.dp)
            .clip(CircleShape)
            .background(if (selected) colors.mainTint else colors.surface)
            .border(sp.hair, if (selected) colors.main else colors.line, CircleShape)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        if (selected) {
            Icon(painterResource(R.drawable.ic_check), null, tint = colors.main, modifier = Modifier.size(13.dp))
        }
        BasicText(
            text = label,
            style = type.caption.copy(
                color = if (selected) colors.mainText else colors.fg2,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
            ),
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ConversationSettingsSheet(
    vm: ConversationsViewModel,
    current: ConversationSettings,
    onDismiss: () -> Unit,
    onSaved: () -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    val scope = rememberCoroutineScope()

    var groupChat by remember { mutableStateOf(current.groupChatEnabled) }
    var noticeDiscussions by remember { mutableStateOf(current.noticeDiscussionsEnabled) }
    var reason by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheetState, containerColor = colors.bg) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = sp.s4)
                .padding(bottom = sp.s6),
            verticalArrangement = Arrangement.spacedBy(sp.s3),
        ) {
            BasicText(
                text = stringResource(R.string.conversations_settings_title),
                style = type.heading.copy(color = colors.fg),
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                BasicText(
                    text = stringResource(R.string.conversations_settings_group_chat),
                    style = type.body.copy(color = colors.fg),
                    modifier = Modifier.weight(1f),
                )
                Switch(
                    checked = groupChat,
                    onCheckedChange = { groupChat = it },
                    colors = SwitchDefaults.colors(checkedTrackColor = colors.main),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                BasicText(
                    text = stringResource(R.string.conversations_settings_discussions),
                    style = type.body.copy(color = colors.fg),
                    modifier = Modifier.weight(1f),
                )
                Switch(
                    checked = noticeDiscussions,
                    onCheckedChange = { noticeDiscussions = it },
                    colors = SwitchDefaults.colors(checkedTrackColor = colors.main),
                )
            }
            MbTextField(
                label = stringResource(R.string.conversations_settings_reason),
                value = reason,
                onValueChange = { reason = it },
            )
            MbButton(
                text = stringResource(R.string.action_save),
                variant = MbButtonVariant.Primary,
                size = MbButtonSize.Wide,
                enabled = reason.trim().isNotEmpty() && !busy,
                onClick = {
                    busy = true
                    scope.launch {
                        val ok = vm.updateSettings(groupChat, noticeDiscussions, reason.trim())
                        busy = false
                        if (ok) onSaved()
                    }
                },
            )
        }
    }
}

@Composable
private fun ActionReasonDialog(
    prompt: ActionPrompt,
    onDismiss: () -> Unit,
    onSubmit: (reason: String, correctionText: String?) -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    var reason by remember { mutableStateOf("") }
    var correction by remember {
        mutableStateOf(if (prompt is ActionPrompt.Correct) prompt.post.body else "")
    }

    val title = when (prompt) {
        is ActionPrompt.Report -> stringResource(R.string.conversations_report)
        is ActionPrompt.Hide -> stringResource(R.string.conversations_hide)
        is ActionPrompt.Correct -> stringResource(R.string.conversations_correct)
        is ActionPrompt.RoomState -> prompt.title
    }
    val reasonLabel = when (prompt) {
        is ActionPrompt.Report -> stringResource(R.string.conversations_report_reason)
        is ActionPrompt.Hide -> stringResource(R.string.conversations_hide_reason)
        is ActionPrompt.Correct -> stringResource(R.string.conversations_correction_reason)
        is ActionPrompt.RoomState -> stringResource(R.string.conversations_settings_reason)
    }
    val canSubmit = reason.trim().isNotEmpty() && (prompt !is ActionPrompt.Correct || correction.trim().isNotEmpty())

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = colors.bg,
        title = { BasicText(title, style = type.heading.copy(color = colors.fg)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(sp.s3)) {
                if (prompt is ActionPrompt.Correct) {
                    MbTextField(
                        label = stringResource(R.string.conversations_correct),
                        value = correction,
                        onValueChange = { correction = it },
                    )
                }
                MbTextField(
                    label = reasonLabel,
                    value = reason,
                    onValueChange = { reason = it },
                )
            }
        },
        confirmButton = {
            TextButton(
                enabled = canSubmit,
                onClick = {
                    onSubmit(
                        reason.trim(),
                        if (prompt is ActionPrompt.Correct) correction.trim() else null,
                    )
                },
            ) {
                BasicText(title, style = type.bodyStrong.copy(color = if (canSubmit) colors.mainText else colors.stone))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                BasicText(stringResource(R.string.conversations_cancel), style = type.body.copy(color = colors.fg2))
            }
        },
    )
}
