package com.manbitna.app.home

import androidx.annotation.DrawableRes
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import com.manbitna.app.ui.theme.LocalMbSpacing
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.app.R
import com.manbitna.app.api.ConversationSummary
import com.manbitna.app.api.SchoolClients
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbBadge
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException

/**
 * 032 Messages: the Inbox page is the tab; announcements, chat and suggestions are its segments.
 * The counts of the two readable segments add up to the tab's badge. Suggestions are never counted (030 FR-007).
 */
internal data class MessagesSummary(
    val inboxUnread: Int? = null,
    val roomUnread: Int = 0,
) {
    val total: Int? get() = inboxUnread?.plus(roomUnread)
}

/** Unread conversations; a muted one adds nothing (054 FR-020). */
internal fun roomUnread(rooms: List<ConversationSummary>): Int = rooms.count { !it.muted && it.unreadCount > 0 }

/** Whether the suggestion box is offered to this person: the school opted in, or the person is the director (030). */
internal fun suggestionsOffered(access: SchoolAccess): Boolean =
    access.allows(SchoolPage.Suggestions) && (access.suggestionBox || access.role == "director")

/**
 * The segments the person may use, in order; one segment means no row (FR-015). Conversations stay when
 * group chat is off, as private conversations live there (054 FR-012).
 */
internal fun messageSegments(access: SchoolAccess, summary: MessagesSummary = MessagesSummary()): List<SchoolPage> =
    listOf(SchoolPage.Conversations, SchoolPage.Inbox, SchoolPage.Suggestions).filter {
        access.allows(it) && when (it) {
            SchoolPage.Suggestions -> suggestionsOffered(access)
            else -> true
        }
    }

/** The bar tab a page belongs to: its entry's, or «المدرسة» for what the office's bar has no room for. */
internal fun barOwner(page: SchoolPage, access: SchoolAccess): SchoolPage {
    if (page == SchoolPage.Inbox || page == SchoolPage.Conversations || page == SchoolPage.Suggestions) return messagesRoot(access)
    val bar = barPages(access)
    val owner = viewOwner(drawerOwner(page))
    if (owner in bar) return owner
    // The notifications are a bell on the home.
    if (owner == SchoolPage.NotificationCenter) return SchoolPage.Home
    val entry = places(access).firstOrNull { p -> p.tabs.any { it.page == owner } }?.tabs?.first()?.page
    if (entry != null && entry in bar) return entry
    val listed = entry != null || owner == SchoolPage.Admin || adminGroups(access).any { g -> g.rows.any { it.tab.page == owner } }
    return if (listed && SchoolPage.School in bar) SchoolPage.School else page
}

/**
 * The tab to mark for a stack: the nearest page, from the top, that a tab owns, so a chat opened from
 * Messages keeps Messages marked (033 FR-001). The stack starts at Home, hence the fallback.
 */
internal fun selectedTab(stack: List<SchoolPage>, tabs: List<SchoolPage>, access: SchoolAccess): SchoolPage =
    stack.asReversed().asSequence().map { barOwner(it, access) }.firstOrNull { it in tabs } ?: SchoolPage.Home

/** Reads the unread counts for the bar and the segment row; refreshed whenever the page changes. */
@Composable
internal fun rememberMessagesSummary(
    api: KtorManbitnaApi,
    clients: SchoolClients,
    membershipId: String,
    session: String,
    access: SchoolAccess,
    page: SchoolPage,
): State<MessagesSummary> {
    // Kept so a page's badges do not blink to zero while the counts are asked again (on every page change).
    val state = rememberKept("messages-summary", membershipId, session) { mutableStateOf(MessagesSummary()) }
    LaunchedEffect(membershipId, session, page) {
        val inbox = try {
            api.inbox.withSession(session).forMembership(membershipId).notices("received", null).unreadCount
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            null
        }
        val rooms = if (access.allows(SchoolPage.Conversations)) {
            try {
                clients.conversations.list()
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                null
            }
        } else null
        state.value = MessagesSummary(inbox, rooms?.let { roomUnread(it.items) } ?: 0)
    }
    return state
}

/** The segment row above Inbox, Conversations and Suggestions; nothing when only one segment remains. */
@Composable
internal fun MessagesSegmentRow(
    access: SchoolAccess,
    summary: MessagesSummary,
    current: SchoolPage,
    onSelect: (SchoolPage) -> Unit,
    modifier: Modifier = Modifier,
) {
    val segments = messageSegments(access, summary)
    // One segment: no row, but the page keeps a header, since the segment row is its only one (028 FR-033).
    if (segments.size < 2) {
        com.manbitna.app.ui.components.MbTopBar(title = stringResource(R.string.nav_messages))
        return
    }
    val tabs = segments.map {
        when (it) {
            SchoolPage.Conversations -> MbTabItem(it.name, stringResource(R.string.conversations_title), summary.roomUnread.takeIf { n -> n > 0 })
            SchoolPage.Suggestions -> MbTabItem(it.name, stringResource(R.string.suggestions_title))
            else -> MbTabItem(it.name, stringResource(R.string.messages_announcements), summary.inboxUnread?.takeIf { n -> n > 0 })
        }
    }
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Row(
        modifier = modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)
            .clip(RoundedCornerShape(14.dp)).background(colors.surface).padding(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        tabs.forEach { tab ->
            val active = tab.id == current.name
            Row(
                modifier = Modifier.weight(1f).defaultMinSize(minHeight = 48.dp)
                    .clip(RoundedCornerShape(11.dp))
                    .background(if (active) colors.mainTint else colors.surface)
                    .clickable(role = Role.Tab) { onSelect(SchoolPage.valueOf(tab.id)) }
                    .semantics { selected = active }.padding(horizontal = 4.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center,
            ) {
                Text(tab.label, modifier = Modifier.weight(1f, fill = false), textAlign = TextAlign.Center,
                    style = if (active) type.bodyStrong else type.body, color = if (active) colors.mainText else colors.fg2,
                    maxLines = 2)
                tab.badgeCount?.takeIf { it > 0 }?.let { MbBadge(count = it, modifier = Modifier.padding(start = 4.dp)) }
            }
        }
    }
}

/** A filter chip of [MessagesFilterRow]: [id] is handed back on tap. */
data class MessagesFilter(val id: String, val label: String)

/**
 * The row under the Messages segments, the same on every segment (028 FR-033, after التواصل): the filter chips,
 * then a settings button and a create button when the person may use them. Chips scroll when they do not fit.
 */
@Composable
fun MessagesFilterRow(
    filters: List<MessagesFilter>,
    selected: String?,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
    settingsLabel: String? = null,
    onSettings: (() -> Unit)? = null,
    createLabel: String? = null,
    onCreate: (() -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Row(modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
        Row(
            Modifier.weight(1f).horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            filters.forEach { filter ->
                val active = filter.id == selected
                Box(
                    Modifier
                        .height(34.dp)
                        .clip(CircleShape)
                        .background(if (active) colors.mainTint else colors.surface)
                        .border(space.hair, if (active) colors.main.copy(alpha = 0.28f) else colors.line, CircleShape)
                        .clickable(role = Role.Button) { onSelect(filter.id) }
                        .semantics { this.selected = active }
                        .padding(horizontal = space.s3),
                    contentAlignment = Alignment.Center,
                ) {
                    BasicText(
                        filter.label,
                        style = (if (active) type.bodyStrong else type.small).copy(color = if (active) colors.mainText else colors.fg2),
                        maxLines = 1,
                    )
                }
            }
        }
        if (onSettings != null && settingsLabel != null) {
            RoundAction(R.drawable.ic_settings, settingsLabel, colors.surface, colors.fg2, onSettings)
        }
        if (onCreate != null && createLabel != null) {
            RoundAction(R.drawable.ic_plus, createLabel, colors.main, colors.onMain, onCreate)
        }
    }
}

@Composable
private fun RoundAction(@DrawableRes icon: Int, label: String, fill: Color, tint: Color, onClick: () -> Unit) {
    Box(
        Modifier
            .size(34.dp)
            .clip(CircleShape)
            .background(fill)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Icon(painterResource(icon), contentDescription = null, tint = tint, modifier = Modifier.size(18.dp))
    }
}

/** 054: where an older private thread of the list opens. Staff read it in the inbox page, families on its own page. */
internal fun threadRoute(role: String, id: String, handover: Boolean): SchoolRoute = when {
    role == "guardian" || role == "student" -> SchoolRoute(SchoolPage.FamilyThread, id)
    handover -> SchoolRoute(SchoolPage.Inbox, relatedId = "handover")
    else -> SchoolRoute(SchoolPage.Inbox, id = id, relatedId = "thread")
}
