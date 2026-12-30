package com.manbitna.app.conversations

import com.manbitna.app.home.rememberKept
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
import androidx.compose.runtime.saveable.rememberSaveable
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
import com.manbitna.app.context.roleLabel
import com.manbitna.app.ui.components.MbBadge
import com.manbitna.app.api.PollOptionItem
import com.manbitna.app.api.RoomPreviewResult
import com.manbitna.app.api.SegmentSpec
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.components.MbViewTabs
import com.manbitna.app.ui.schoolDates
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
    /** 031 FR-012: opens the 005 composer; null for roles that cannot write notices. */
    onNewNotice: ((discussion: Boolean) -> Unit)? = null,
    /** 054: an older private thread of the list; [handover] for one waiting to be taken over. */
    onOpenThread: (id: String, handover: Boolean) -> Unit = { _, _ -> },
    /** 054 FR-023: a guardian's «+», an enquiry to the office about a child. */
    onEnquiry: (() -> Unit)? = null,
    onBack: (() -> Unit)? = null,
    /** 054: the Messages segments, under the title. */
    segments: @Composable () -> Unit = {},
) {
    var showFilters by remember { mutableStateOf(false) }
    val vm = rememberKept("conversations", api, schoolId, role) { ConversationsViewModel(api, schoolId, role) }
    val scope = rememberCoroutineScope()
    var tick by remember { mutableIntStateOf(0) }
    var searchText by remember { mutableStateOf("") }
    var showCreateRoom by remember { mutableStateOf(false) }
    var showSettings by remember { mutableStateOf(false) }
    var showRecipients by remember { mutableStateOf(false) }
    var showReports by remember { mutableStateOf(false) }
    // 054: students never write to people; guardians only answer.
    val canWrite = role in setOf("director", "administrator", "finance_officer", "teacher")
    var isRefreshing by remember { mutableStateOf(false) }

    // The model is kept, so a return shows the rooms at once; they are still asked again, as chats must stay
    // current (031), and the list never blanks while they are (028 FR-036).
    LaunchedEffect(vm) {
        vm.loadList()
        vm.loadOptions()
        vm.loadReports()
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

    fun open(item: ConversationSummary) {
        if (item.kind == "thread") onOpenThread(item.id, vm.only == "handover") else onOpenConversation(item.id)
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(colors.bg),
    ) {
        // 031 FR-012: a group needs the right to create rooms and group chat switched on (FR-011).
        val canCreateGroup = vm.options?.canCreateRoom == true && vm.settings?.groupChatEnabled != false
        MbTopBar(
            title = stringResource(R.string.nav_messages),
            onBack = onBack,
            actions = {
                if (vm.settings?.canManage == true) {
                    MbIconButton(R.drawable.ic_settings, stringResource(R.string.conversations_settings_title), { showSettings = true })
                }
                if (canWrite || canCreateGroup || onNewNotice != null || onEnquiry != null) MbIconButton(
                    R.drawable.ic_plus,
                    stringResource(
                        when {
                            canWrite && (canCreateGroup || onNewNotice != null) -> R.string.conversations_new_title
                            canWrite -> R.string.conversations_direct_new
                            canCreateGroup -> R.string.conversations_new_group
                            onNewNotice != null -> R.string.conversations_new_notice
                            else -> R.string.inbox_office_enquiry
                        },
                    ),
                    {
                        when {
                            canWrite -> showRecipients = true
                            canCreateGroup -> showCreateRoom = true
                            onNewNotice != null -> onNewNotice(false)
                            else -> onEnquiry?.invoke()
                        }
                    },
                )
            },
        )
        segments()
        // Search and filters.
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(colors.raised)
                .padding(start = sp.s4, end = sp.s4, top = sp.s3),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(sp.s2)) {
            Row(
                modifier = Modifier
                    .weight(1f)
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

            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(RoundedCornerShape(sp.radiusControl))
                    .background(if (vm.only != null) colors.mainTint else colors.raised)
                    .border(sp.hair, colors.line, RoundedCornerShape(sp.radiusControl))
                    .clickable(role = Role.Button) { showFilters = true },
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painterResource(R.drawable.ic_funnel),
                    contentDescription = stringResource(R.string.conversations_filter_button),
                    tint = if (vm.only != null) colors.mainText else colors.fg2,
                    modifier = Modifier.size(18.dp),
                )
            }
            }
        }
        Box(Modifier.background(colors.raised)) {
            MbViewTabs(
                listOf(
                    MbViewTab("all", stringResource(R.string.conversations_filter_all), null),
                    MbViewTab("private", stringResource(R.string.conversations_filter_private), null),
                    MbViewTab("groups", stringResource(R.string.conversations_filter_groups), null),
                    MbViewTab("discussions", stringResource(R.string.conversations_filter_notices), null),
                ),
                vm.filterKind,
            ) { kind -> scope.launch { vm.loadList(kind); tick++ } }
        }

        Hairline()

        if (showFilters) {
            val filters = listOfNotNull(
                Triple("unread", R.string.conversations_filter_unread_only, R.drawable.ic_bell)
                    .takeIf { vm.only == "unread" || vm.items.any { it.unreadCount > 0 } },
                Triple("enquiries", R.string.conversations_filter_enquiries, R.drawable.ic_mail)
                    .takeIf { vm.only == "enquiries" || vm.hasEnquiries },
                Triple("handover", R.string.conversations_filter_handover, R.drawable.ic_users)
                    .takeIf { vm.only == "handover" || vm.hasHandover },
            )
            MbBottomSheet(onDismiss = { showFilters = false }, title = stringResource(R.string.conversations_filter_button)) {
                MbListCard(Modifier.padding(sp.s4)) {
                    filters.forEach { (value, label, icon) ->
                        MbListRow(
                            primary = stringResource(label), icon = icon, chevron = vm.only != value,
                            trailing = if (vm.only == value) ({ Icon(painterResource(R.drawable.ic_check), null, tint = colors.main) }) else null,
                            showDivider = value != filters.last().first,
                            onClick = { showFilters = false; scope.launch { vm.filter(value); tick++ } },
                        )
                    }
                }
            }
        }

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

                if (vm.reports.isNotEmpty() && searchText.isBlank()) {
                    item(key = "direct-reports") {
                        MbListRow(
                            primary = stringResource(R.string.conversations_direct_reports),
                            icon = R.drawable.ic_lock,
                            chevron = true,
                            trailing = { MbBadge(vm.reports.size) },
                            onClick = { showReports = true },
                        )
                    }
                }

                if (searchText.isNotBlank()) {
                    if (vm.searchRows.isEmpty() && vm.searchPeople.isEmpty() && vm.searchHits.isEmpty()) {
                        item(key = "search-empty") {
                            MbEmptyState(
                                text = stringResource(R.string.conversations_search_empty),
                                icon = R.drawable.ic_search,
                                modifier = Modifier.padding(top = sp.s8),
                            )
                        }
                    } else {
                        if (vm.searchRows.isNotEmpty()) {
                            item(key = "s-rows") { MbSectionHeader(stringResource(R.string.conversations_search_conversations)) }
                            items(vm.searchRows, key = { "found-${it.id}" }) { item ->
                                ConversationRowItem(item = item, onClick = { open(item) })
                            }
                        }
                        if (vm.searchPeople.isNotEmpty()) {
                            item(key = "s-people") { MbSectionHeader(stringResource(R.string.conversations_search_people)) }
                            items(vm.searchPeople, key = { "${it.audience}-${it.personId}" }) { person ->
                                RecipientRow(person) {
                                    scope.launch { vm.openDirect(person)?.let(onOpenConversation) }
                                }
                            }
                        }
                        if (vm.searchHits.isNotEmpty()) {
                            item(key = "s-posts") { MbSectionHeader(stringResource(R.string.conversations_search_messages)) }
                        }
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
                } else if (vm.rows.isEmpty()) {
                    item(key = "list-empty") {
                        MbEmptyState(
                            text = stringResource(R.string.conversations_empty),
                            icon = R.drawable.ic_message_circle,
                            modifier = Modifier.padding(top = sp.s8),
                        )
                    }
                } else {
                    items(vm.rows, key = { it.id }) { item ->
                        ConversationRowItem(item = item, onClick = { open(item) })
                    }
                    if (vm.nextBefore != null) {
                        item(key = "older") {
                            MbButton(
                                text = stringResource(R.string.conversations_older),
                                variant = MbButtonVariant.Quiet,
                                onClick = { scope.launch { vm.loadOlder() } },
                                modifier = Modifier.fillMaxWidth().padding(sp.s4),
                            )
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

    if (showRecipients) {
        val canCreateGroup = vm.options?.canCreateRoom == true && vm.settings?.groupChatEnabled != false
        val discussionsOn = vm.settings?.noticeDiscussionsEnabled != false
        RecipientSheet(
            create = {
                if (canCreateGroup || onNewNotice != null) MbListCard(Modifier.padding(horizontal = sp.s4)) {
                    if (canCreateGroup) MbListRow(
                        primary = stringResource(R.string.conversations_new_group),
                        secondary = stringResource(R.string.conversations_new_group_hint),
                        icon = R.drawable.ic_users, chevron = true, showDivider = onNewNotice != null,
                        onClick = { showRecipients = false; showCreateRoom = true },
                    )
                    if (onNewNotice != null) {
                        MbListRow(
                            primary = stringResource(R.string.conversations_new_notice),
                            secondary = stringResource(R.string.conversations_new_notice_hint),
                            icon = R.drawable.ic_pencil, chevron = true,
                            onClick = { showRecipients = false; onNewNotice.invoke(false) },
                        )
                        MbListRow(
                            primary = stringResource(R.string.conversations_kind_discussion),
                            secondary = stringResource(if (discussionsOn) R.string.conversations_new_discussion_hint else R.string.conversations_new_discussion_off),
                            icon = R.drawable.ic_message_circle, chevron = true, showDivider = false,
                            // Off: the row leads to the setting, for whoever may change it (054 FR-025).
                            onClick = {
                                showRecipients = false
                                if (discussionsOn) onNewNotice.invoke(true) else if (vm.settings?.canManage == true) showSettings = true
                            },
                        )
                    }
                }
            },
            
            vm = vm,
            onDismiss = { showRecipients = false },
            onOpen = { id ->
                showRecipients = false
                onOpenConversation(id)
            },
        )
    }
    if (showReports) {
        DirectReportsSheet(vm = vm, onDismiss = { showReports = false; vm.endReview() })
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
                if (item.kind == "thread") {
                    Icon(painterResource(R.drawable.ic_mail), null, tint = colors.main, modifier = Modifier.size(20.dp))
                } else if (item.isDirect) {
                    BasicText(initialsFor(item.title), style = type.bodyStrong.copy(color = colors.mainText))
                } else {
                    Icon(
                        painter = painterResource(if (isNotice) R.drawable.ic_inbox else R.drawable.ic_users),
                        contentDescription = null,
                        tint = if (isNotice) colors.secondUi else colors.main,
                        modifier = Modifier.size(20.dp),
                    )
                }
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
                            text = item.title,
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

                // A private thread says its kind, subject and child on a line of their own.
                if (item.kind == "thread" && item.detail != null && item.latestExcerpt != null) {
                    BasicText(item.detail, style = type.small.copy(color = colors.fg2), maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                ) {
                    // FR-017: the role or kind, then the last message.
                    val label = when {
                        item.kind == "thread" -> item.detail ?: stringResource(R.string.conversations_kind_thread)
                        item.isDirect -> roleLabel(item.peerRole.orEmpty(), item.peerForm)
                        isNotice -> stringResource(R.string.conversations_kind_discussion)
                        else -> stringResource(R.string.conversations_kind_room)
                    }
                    val excerpt = item.latestExcerpt?.takeIf { it.isNotBlank() } ?: item.purpose.takeIf { it.isNotBlank() }
                    val preview = if (item.kind == "thread") excerpt ?: label else if (excerpt == null) label else "$label · $excerpt"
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
    /** 054 FR-014: «الملف» opens the other person's page. */
    onProfile: (kind: String, id: String) -> Unit = { _, _ -> },
    /** What the page that opened this conversation proposes to write; used once, and only sent by the person (166). */
    initialDraft: String? = null,
) {
    val vm = rememberKept("conversation", api, schoolId, role) { ConversationsViewModel(api, schoolId, role) }
    val scope = rememberCoroutineScope()
    val listState = rememberLazyListState()
    var tick by remember { mutableIntStateOf(0) }
    var proposed by rememberSaveable(conversationId) { mutableStateOf(false) }
    var draft by remember(conversationId) {
        if (!proposed && initialDraft != null && vm.draftFor(conversationId, "public").isEmpty()) vm.setDraft(conversationId, "public", initialDraft)
        mutableStateOf(vm.draftFor(conversationId, "public"))
    }
    LaunchedEffect(conversationId) { proposed = true }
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
            .navigationBarsPadding(),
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
                        text = summary.title,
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
                            text = if (summary.isDirect) {
                                summary.peerRole?.let { roleLabel(it, summary.peerForm) }.orEmpty()
                            } else {
                                "${summary.memberCount} ${stringResource(R.string.conversations_members_count)}"
                            },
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

                summary.peerProfile?.let { (kind, id) ->
                    MbButton(stringResource(R.string.conversations_profile), { onProfile(kind, id) }, variant = MbButtonVariant.Secondary)
                }

                if (summary.kind == "group_room" || summary.isDirect) {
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
                        if (summary.kind == "group_room" || summary.isDirect) {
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

            // 054: who can read this, and each time the administration did.
            if (summary.isDirect) {
                Column(
                    modifier = Modifier.fillMaxWidth().background(colors.surface).padding(horizontal = sp.s4, vertical = sp.s2),
                    verticalArrangement = Arrangement.spacedBy(sp.s1),
                ) {
                    BasicText(
                        text = stringResource(R.string.conversations_direct_private),
                        style = type.caption.copy(color = colors.fg2),
                    )
                    summary.reviews.forEach { r ->
                        BasicText(
                            text = stringResource(
                                R.string.conversations_review_notice, r.actor, schoolDates().moment(r.at), r.reason,
                            ),
                            style = type.caption.copy(color = colors.fg),
                        )
                    }
                }
                Hairline()
            }

            // Read-only state banner
            if (!summary.canPost) {
                val stateRes = if (summary.isDirect) R.string.conversations_direct_readonly else when (summary.state) {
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
                                if (summary.isDirect) R.string.conversations_placeholder_private
                                else if (summary.kind != "notice_discussion") R.string.conversations_placeholder_chat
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
                    if (summary.kind != "notice_discussion") R.string.conversations_send_chat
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
                            val quote = if (summary.kind != "notice_discussion") replyTarget?.id else null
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
                        if ((post.isOwn || summary?.canModerate == true) && summary?.isDirect != true) {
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
    var audience by remember { mutableStateOf(RoomAudience()) }
    var preview by remember { mutableStateOf<RoomPreviewResult?>(null) }
    var previewing by remember { mutableStateOf(false) }
    var creating by remember { mutableStateOf(false) }

    fun selectedSegments(): List<SegmentSpec> = audience.segments()

    LaunchedEffect(audience) {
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

    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    // Same chrome as MbBottomSheet (#36): raised panel, panel corners, house scrim, no Material handle.
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        shape = RoundedCornerShape(topStart = sp.radiusPanel, topEnd = sp.radiusPanel),
        containerColor = colors.raised,
        scrimColor = colors.scrim,
        tonalElevation = 0.dp,
        dragHandle = null,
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
                RoomAudiencePicker(audience, options) { audience = it }
            }

            // Sticky live reach summary + Create CTA
            Hairline()
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(colors.raised)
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
