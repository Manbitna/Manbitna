package com.manbitna.app.inbox

import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbBottomSheet
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.Alignment
import androidx.compose.material3.Icon
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.clickable
import androidx.compose.foundation.background
import com.manbitna.app.ui.components.LocalMbShell
import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.MembershipContext
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.NoticeItem
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbListRow

private sealed interface InboxRoute {
    data object List : InboxRoute
    data class Compose(val id: String?) : InboxRoute
    data class Notice(val id: String) : InboxRoute
    data class History(val id: String) : InboxRoute
    data class Status(val id: String) : InboxRoute
    data object Threads : InboxRoute
    data class Thread(val id: String, val review: Boolean, val canAssign: Boolean = false) : InboxRoute
    data object Preferences : InboxRoute
    data object Settings : InboxRoute
}

/** Ids are UUIDs, so `:` never occurs inside one; nothing but the route's identity is kept. */
private fun InboxRoute.encode(): String = when (this) {
    InboxRoute.List -> "list"
    is InboxRoute.Compose -> "compose:${id.orEmpty()}"
    is InboxRoute.Notice -> "notice:$id"
    is InboxRoute.History -> "history:$id"
    is InboxRoute.Status -> "status:$id"
    InboxRoute.Threads -> "threads"
    is InboxRoute.Thread -> "thread:$id:$review:$canAssign"
    InboxRoute.Preferences -> "preferences"
    InboxRoute.Settings -> "settings"
}

private fun decodeInboxRoute(saved: String): InboxRoute {
    val parts = saved.split(':')
    val id = parts.getOrNull(1).orEmpty()
    return when (parts.first()) {
        "compose" -> InboxRoute.Compose(id.ifEmpty { null })
        "notice" -> InboxRoute.Notice(id)
        "history" -> InboxRoute.History(id)
        "status" -> InboxRoute.Status(id)
        "threads" -> InboxRoute.Threads
        "thread" -> InboxRoute.Thread(id, parts.getOrNull(2) == "true", parts.getOrNull(3) == "true")
        "preferences" -> InboxRoute.Preferences
        "settings" -> InboxRoute.Settings
        else -> InboxRoute.List
    }
}

/** Keeps the inbox's own position across rotation and recreation, without any content. */
private val InboxRouteSaver = Saver<InboxRoute, String>(save = { it.encode() }, restore = ::decodeInboxRoute)

enum class NoticeView(val query: String, val label: Int) {
    Received("received", R.string.inbox_received),
    Sent("sent", R.string.inbox_sent),
    Drafts("drafts", R.string.inbox_drafts),
    Archived("archived", R.string.inbox_archive),
}

/** Marks a route id as "open this notice's read status" rather than the notice itself. */
const val STATUS_PREFIX = "status:"

/** Marks a route id as "open the composer" (Home's announcement action). */
const val COMPOSE_ID = "compose"

@Composable
fun InboxScreen(
    api: KtorManbitnaApi,
    context: MembershipContext,
    token: String,
    initialNotice: String?,
    onExit: () -> Unit,
    modifier: Modifier = Modifier,
    suggestions: Boolean = false,
    onSuggestions: () -> Unit = {},
    initialDestination: String? = null,
) {
    val membership = remember(api, context.membershipId, token) {
        api.inbox.withSession(token).forMembership(context.membershipId)
    }
    val androidContext = LocalContext.current.applicationContext
    val recovery = remember(token, context.membershipId) {
        DraftRecovery(androidContext, token, context.membershipId)
    }
    var route by rememberSaveable(initialNotice, initialDestination, stateSaver = InboxRouteSaver) {
        mutableStateOf<InboxRoute>(
            when {
                initialDestination == "handover" -> InboxRoute.Threads
                initialDestination == "thread" && initialNotice != null -> InboxRoute.Thread(initialNotice, false)
                initialNotice == null -> InboxRoute.List
                initialNotice == COMPOSE_ID -> InboxRoute.Compose(null)
                // Home opens "who has not read it" straight on the notice's status (022 FR-010).
                initialNotice.startsWith(STATUS_PREFIX) -> InboxRoute.Status(initialNotice.removePrefix(STATUS_PREFIX))
                else -> InboxRoute.Notice(initialNotice)
            },
        )
    }
    var view by rememberSaveable { mutableStateOf(NoticeView.Received) }
    var child by rememberSaveable { mutableStateOf<String?>(null) }
    var threadView by rememberSaveable(initialDestination) {
        mutableStateOf(if (initialDestination == "handover") ThreadView.Handover else ThreadView.Mine)
    }
    val office = context.role == "director" || context.role == "administrator"
    val canCompose = office || context.role == "teacher"
    val back: () -> Unit = {
        route = when (val current = route) {
            is InboxRoute.Compose -> if (initialNotice == COMPOSE_ID) { onExit(); current } else InboxRoute.List
            // A notice opened from outside the inbox (Home, a link, a push) returns to where it came from,
            // not to an inbox list the person never visited.
            is InboxRoute.Notice -> if (current.id == initialNotice) { onExit(); current } else InboxRoute.List
            is InboxRoute.History -> InboxRoute.Notice(current.id)
            is InboxRoute.Status -> if (initialNotice == STATUS_PREFIX + current.id) { onExit(); current } else InboxRoute.Notice(current.id)
            is InboxRoute.Thread -> if (initialDestination == "thread") { onExit(); current } else InboxRoute.Threads
            InboxRoute.Threads -> if (initialDestination == "handover") { onExit(); current } else InboxRoute.List
            InboxRoute.List -> { onExit(); InboxRoute.List }
            else -> InboxRoute.List
        }
    }
    BackHandler(onBack = back)
    val openThread: (String) -> Unit = { route = InboxRoute.Thread(it, false) }
    // The list stays loaded under the composer and the reader, which are sheets (028 M06, M07).
    key(if (route is InboxRoute.List || route is InboxRoute.Compose || route is InboxRoute.Notice) "list" else route) {
        when (val current = route) {
            InboxRoute.List, is InboxRoute.Compose, is InboxRoute.Notice -> {
                InboxList(
                    api, membership, context, view, { view = it }, child, { child = it }, canCompose, office,
                    suggestions, onSuggestions,
                    onCompose = { route = InboxRoute.Compose(null) },
                    onOpen = { route = InboxRoute.Notice(it) },
                    onOpenDraft = { route = InboxRoute.Compose(it) },
                    onThreads = { route = InboxRoute.Threads },
                    onPreferences = { route = InboxRoute.Preferences },
                    onSettings = { route = InboxRoute.Settings }.takeIf { office && (context.role == "director" || "manage_roles" in context.permissions) },
                    // As a bottom-bar root the list hands the header the navigator's own back, which it hides (028 M01).
                    back = if (onExit === LocalMbShell.current.rootBack) onExit else back,
                    modifier = modifier,
                )
                key(route) {
                    when (val sheet = route) {
                        is InboxRoute.Compose -> ComposeNoticeScreen(membership, recovery, sheet.id, office, back) { route = InboxRoute.Notice(it) }
                        is InboxRoute.Notice -> MbBottomSheet(onDismiss = back, title = stringResource(R.string.inbox_notice)) {
                            Column(Modifier.padding(LocalMbSpacing.current.s4)) {
                                NoticeScreen(
                                    membership, sheet.id, context.settings.timezone, Modifier, back,
                                    onHistory = { route = InboxRoute.History(sheet.id) },
                                    onStatus = { route = InboxRoute.Status(sheet.id) },
                                    onThread = openThread,
                                    sheet = true,
                                )
                            }
                        }
                        else -> Unit
                    }
                }
            }
            is InboxRoute.History -> NoticeHistoryScreen(membership, current.id, context.settings.timezone, modifier, back)
            is InboxRoute.Status -> NoticeStatusScreen(membership, current.id, modifier, back)
            InboxRoute.Threads -> OfficeThreadsScreen(
                membership, context, threadView, { threadView = it }, modifier, back,
            ) { id, review, canAssign -> route = InboxRoute.Thread(id, review, canAssign) }
            is InboxRoute.Thread -> ThreadScreen(
                membership, current.id, current.review, current.canAssign,
                office, context.settings.timezone, modifier, back,
            )
            InboxRoute.Preferences -> NotificationPreferencesScreen(membership, context.membershipId, token, modifier, back)
            InboxRoute.Settings -> InboxSettingsScreen(membership, modifier, back)
        }
    }
}

@Composable
private fun InboxList(
    api: KtorManbitnaApi,
    membership: InboxApi.Membership,
    context: MembershipContext,
    view: NoticeView,
    onView: (NoticeView) -> Unit,
    child: String?,
    onChild: (String?) -> Unit,
    canCompose: Boolean,
    office: Boolean,
    suggestions: Boolean,
    onSuggestions: () -> Unit,
    onCompose: () -> Unit,
    onOpen: (String) -> Unit,
    onOpenDraft: (String) -> Unit,
    onThreads: () -> Unit,
    onPreferences: () -> Unit,
    onSettings: (() -> Unit)?,
    back: () -> Unit,
    modifier: Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    var options by rememberSaveable { mutableStateOf(false) }
    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.inbox_title),
            onBack = back,
            actions = {
                val label = stringResource(R.string.inbox_options)
                Row(
                    Modifier
                        .defaultMinSize(minWidth = space.touchTarget, minHeight = space.touchTarget)
                        .clickable(role = Role.Button) { options = true }
                        .semantics(mergeDescendants = true) { contentDescription = label }
                        .padding(horizontal = space.s2),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s1),
                ) {
                    BasicText(label, style = LocalMbType.current.bodyStrong.copy(color = colors.mainText))
                }
            },
        )
        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical = space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            // Only the entry: no count, author or excerpt of the box shows here (030, 028 FR-029).
            if (suggestions) {
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    MbListRow(
                        primary = stringResource(R.string.suggestions_title), icon = R.drawable.ic_message_circle,
                        chevron = true, showDivider = false, onClick = onSuggestions,
                    )
                }
            }
            MbSectionHeader(
                stringResource(R.string.inbox_announcements),
                actionLabel = if (canCompose) stringResource(R.string.inbox_new_notice) else null,
                onAction = onCompose.takeIf { canCompose },
            )
            if (context.role == "guardian") {
                Column(Modifier.padding(horizontal = space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    GuardianFilter(api, context.membershipId, child, onChild)
                }
            }
            val folders = NoticeView.entries.filter { canCompose || it == NoticeView.Received || it == NoticeView.Archived }
            // A light segmented control, not the heavy tab strip (028 M06).
            MbSegmented(
                folders.map { MbOption(it.name, stringResource(it.label)) }, view.name, { id -> onView(NoticeView.valueOf(id)) },
                Modifier.padding(horizontal = space.s4),
            )
            Column(Modifier.padding(horizontal = space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                key(view, child) {
                    if (view == NoticeView.Drafts) DraftList(membership, onOpenDraft)
                    else NoticeList(membership, view, child, context.settings.timezone, { onView(NoticeView.Received) }, onOpen)
                }
            }
            MbListCard(Modifier.padding(horizontal = space.s4)) {
                MbListRow(
                    primary = stringResource(R.string.inbox_threads), icon = R.drawable.ic_message_circle,
                    chevron = true, showDivider = false, onClick = onThreads,
                )
            }
        }
    }
    if (options) {
        MbBottomSheet(onDismiss = { options = false }, title = stringResource(R.string.inbox_options)) {
            MbListCard(Modifier.padding(space.s4)) {
                MbListRow(
                    primary = stringResource(R.string.inbox_alert_preferences), icon = R.drawable.ic_settings, chevron = true,
                    showDivider = onSettings != null, onClick = { options = false; onPreferences() },
                )
                onSettings?.let {
                    MbListRow(
                        primary = stringResource(R.string.inbox_settings), icon = R.drawable.ic_settings, chevron = true,
                        showDivider = false, onClick = { options = false; it() },
                    )
                }
            }
        }
    }
}

@Composable
private fun GuardianFilter(api: KtorManbitnaApi, id: String, child: String?, onSelect: (String?) -> Unit) {
    val actions = rememberInboxActions()
    InboxLoad(actions, { api.children(id) }) { children, _ ->
        if (children.isNotEmpty()) {
            InboxHeading(R.string.inbox_filter_child)
            InboxChoice(stringResource(R.string.inbox_all_children), child == null) { onSelect(null) }
            children.forEach { option ->
                InboxChoice(option.name, child == option.studentId) { onSelect(option.studentId) }
            }
        }
    }
}

@Composable
private fun DraftList(membership: InboxApi.Membership, onOpen: (String) -> Unit) {
    val actions = rememberInboxActions()
    var nextCursor by remember { mutableStateOf<String?>(null) }
    var additional by remember { mutableStateOf<List<com.manbitna.api.inbox.generated.models.Draft>>(emptyList()) }
    InboxLoad(actions, { membership.drafts().also { nextCursor = it.nextCursor } }) { firstPage, _ ->
        val drafts = (firstPage.items + additional).distinctBy { it.id }
        if (drafts.isEmpty()) MbEmptyState(stringResource(R.string.inbox_no_drafts))
        else MbListCard {
            drafts.forEachIndexed { i, draft ->
                MbListRow(
                    draft.content.body.ifBlank { stringResource(R.string.inbox_empty_draft) },
                    icon = R.drawable.ic_mail, chevron = true, showDivider = i < drafts.lastIndex, onClick = { onOpen(draft.id) },
                )
            }
        }
        nextCursor?.let { cursor ->
            InboxButton(R.string.inbox_more, !actions.busy) {
                actions.run {
                    val page = membership.drafts(cursor)
                    additional = additional + page.items
                    nextCursor = page.nextCursor
                }
            }
        }
    }
}

@Composable
private fun NoticeList(
    membership: InboxApi.Membership,
    view: NoticeView,
    child: String?,
    timezone: String,
    onReceived: () -> Unit,
    open: (String) -> Unit,
) {
    val actions = rememberInboxActions()
    val filter = child.takeUnless { view == NoticeView.Sent }
    var additional by remember { mutableStateOf<List<NoticeItem>>(emptyList()) }
    var nextCursor by remember { mutableStateOf<String?>(null) }
    InboxLoad(actions, {
        membership.notices(view.query, filter).also { nextCursor = it.nextCursor }
    }) { firstPage, _ ->
        if (view == NoticeView.Received) InboxText(stringResource(R.string.inbox_unread, firstPage.unreadCount))
        val items = (firstPage.items + additional).distinctBy { it.id }
        if (items.isEmpty()) {
            MbEmptyState(
                stringResource(R.string.inbox_no_notices),
                actionLabel = stringResource(R.string.inbox_back_to_received).takeIf { view != NoticeView.Received },
                onAction = onReceived.takeIf { view != NoticeView.Received },
            )
        } else MbListCard {
            items.forEachIndexed { i, item ->
                val summary = listOf(
                    item.attribution.label,
                    inboxDate(item.publishedAt, timezone),
                    *noticeBadges(item).toTypedArray(),
                    *if (view == NoticeView.Received && item.state == NoticeItem.State.NOT_OPENED) {
                        arrayOf(stringResource(R.string.inbox_not_opened))
                    } else emptyArray(),
                    *item.classLabels.toTypedArray(),
                ).joinToString(" · ")
                MbListRow(
                    item.summary, secondary = summary, icon = R.drawable.ic_mail, chevron = true,
                    showDivider = i < items.lastIndex, onClick = { open(item.id) },
                )
            }
        }
        nextCursor?.let { cursor ->
            InboxButton(R.string.inbox_more, !actions.busy) {
                actions.run {
                    val page = membership.notices(view.query, filter, cursor)
                    additional = additional + page.items
                    nextCursor = page.nextCursor
                }
            }
        }
    }
}

@Composable
internal fun noticeBadges(item: NoticeItem): List<String> {
    val labels = mutableListOf<String>()
    if (item.flags.important) labels += stringResource(R.string.inbox_important)
    if (item.pinned == true) labels += stringResource(R.string.inbox_pinned)
    if (item.correctedAt != null) labels += stringResource(R.string.inbox_corrected)
    if (item.lastRemindedAt != null) labels += stringResource(R.string.inbox_reminded)
    if (item.archived) labels += stringResource(R.string.inbox_archived)
    return labels
}
