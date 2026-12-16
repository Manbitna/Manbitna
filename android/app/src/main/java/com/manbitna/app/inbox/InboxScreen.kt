package com.manbitna.app.inbox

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
    data object Drafts : InboxRoute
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
    InboxRoute.Drafts -> "drafts"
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
        "drafts" -> InboxRoute.Drafts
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
    Archived("archived", R.string.inbox_archive),
}

/** Marks a route id as "open this notice's read status" rather than the notice itself. */
const val STATUS_PREFIX = "status:"

@Composable
fun InboxScreen(
    api: KtorManbitnaApi,
    context: MembershipContext,
    token: String,
    initialNotice: String?,
    onExit: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val membership = remember(api, context.membershipId, token) {
        api.inbox.withSession(token).forMembership(context.membershipId)
    }
    val androidContext = LocalContext.current.applicationContext
    val recovery = remember(token, context.membershipId) {
        DraftRecovery(androidContext, token, context.membershipId)
    }
    var route by rememberSaveable(initialNotice, stateSaver = InboxRouteSaver) {
        mutableStateOf<InboxRoute>(
            when {
                initialNotice == null -> InboxRoute.List
                // Home opens "who has not read it" straight on the notice's status (022 FR-010).
                initialNotice.startsWith(STATUS_PREFIX) -> InboxRoute.Status(initialNotice.removePrefix(STATUS_PREFIX))
                else -> InboxRoute.Notice(initialNotice)
            },
        )
    }
    var view by rememberSaveable { mutableStateOf(NoticeView.Received) }
    var child by rememberSaveable { mutableStateOf<String?>(null) }
    var threadView by rememberSaveable { mutableStateOf(ThreadView.Mine) }
    val office = context.role == "director" || context.role == "administrator"
    val canCompose = office || context.role == "teacher"
    val back: () -> Unit = {
        route = when (val current = route) {
            is InboxRoute.Compose -> InboxRoute.Drafts
            // A notice opened from outside the inbox (Home, a link, a push) returns to where it came from,
            // not to an inbox list the person never visited.
            is InboxRoute.Notice -> if (current.id == initialNotice) { onExit(); current } else InboxRoute.List
            is InboxRoute.History -> InboxRoute.Notice(current.id)
            is InboxRoute.Status -> if (initialNotice == STATUS_PREFIX + current.id) { onExit(); current } else InboxRoute.Notice(current.id)
            is InboxRoute.Thread -> InboxRoute.Threads
            InboxRoute.List -> { onExit(); InboxRoute.List }
            else -> InboxRoute.List
        }
    }
    BackHandler(onBack = back)
    val openThread: (String) -> Unit = { route = InboxRoute.Thread(it, false) }
    key(route) {
        when (val current = route) {
            // As a bottom-bar root the list hands the header the navigator's own back, which it hides (028 M01).
            InboxRoute.List -> InboxPage(R.string.inbox_title, modifier, if (onExit === LocalMbShell.current.rootBack) onExit else back) {
                InboxButton(R.string.inbox_threads) { route = InboxRoute.Threads }
                InboxButton(R.string.inbox_alert_preferences) { route = InboxRoute.Preferences }
                if (office && (context.role == "director" || "manage_roles" in context.permissions)) {
                    InboxButton(R.string.inbox_settings) { route = InboxRoute.Settings }
                }
                if (canCompose) InboxButton(R.string.inbox_drafts) { route = InboxRoute.Drafts }
                if (context.role == "guardian") {
                    GuardianFilter(api, context.membershipId, child) { child = it }
                }
                for (choice in NoticeView.entries.filter { it != NoticeView.Sent || canCompose }) {
                    InboxChoice(stringResource(choice.label), selected = view == choice) { view = choice }
                }
                key(view, child) {
                    NoticeList(membership, view, child, context.settings.timezone) { route = InboxRoute.Notice(it) }
                }
            }
            InboxRoute.Drafts -> DraftsScreen(membership, { route = InboxRoute.Compose(it) }, modifier, back)
            is InboxRoute.Compose -> ComposeNoticeScreen(
                membership, recovery, current.id, office, modifier, back,
            ) { route = InboxRoute.Notice(it) }
            is InboxRoute.Notice -> NoticeScreen(
                membership, current.id, context.settings.timezone, modifier, back,
                onHistory = { route = InboxRoute.History(current.id) },
                onStatus = { route = InboxRoute.Status(current.id) },
                onThread = openThread,
            )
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
private fun NoticeList(
    membership: InboxApi.Membership,
    view: NoticeView,
    child: String?,
    timezone: String,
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
        if (items.isEmpty()) InboxText(stringResource(R.string.inbox_no_notices))
        items.forEach { item ->
            val summary = listOf(
                item.attribution.label,
                inboxDate(item.publishedAt, timezone),
                *noticeBadges(item).toTypedArray(),
                *if (view == NoticeView.Received && item.state == NoticeItem.State.NOT_OPENED) {
                    arrayOf(stringResource(R.string.inbox_not_opened))
                } else emptyArray(),
                *item.classLabels.toTypedArray(),
            ).joinToString(" · ")
            MbListRow(item.summary, secondary = summary, onClick = { open(item.id) })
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
