package com.manbitna.app.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.app.R
import com.manbitna.app.api.ConversationSummary
import com.manbitna.app.api.SchoolClients
import com.manbitna.app.ui.components.MbTabItem
import com.manbitna.app.ui.components.MbTabs
import kotlinx.coroutines.CancellationException

/**
 * 032 Messages: the Inbox page is the tab; announcements, chat and suggestions are its segments.
 * The counts of the two readable segments add up to the tab's badge. Suggestions are never counted (030 FR-007).
 */
internal data class MessagesSummary(
    val inboxUnread: Int? = null,
    val roomUnread: Int = 0,
    /** Whether the school enabled group chat; null while unknown, so the segment is not hidden by a slow answer. */
    val chatEnabled: Boolean? = null,
) {
    val total: Int? get() = inboxUnread?.plus(roomUnread)
}

/** Unread posts of the rooms the person may read; a muted room adds nothing (031 FR-005). */
internal fun roomUnread(rooms: List<ConversationSummary>): Int = rooms.filterNot { it.muted }.sumOf { it.unreadCount }

/** The segments the person may use, in order; one segment means no row (FR-015). */
/** Whether the suggestion box is offered to this person: the school opted in, or the person is the director (030). */
internal fun suggestionsOffered(access: SchoolAccess): Boolean =
    access.allows(SchoolPage.Suggestions) && (access.suggestionBox || access.role == "director")

/** Roles with a School tab reach the box there, so only the Simple layout keeps a segment row. */
internal fun messageSegments(access: SchoolAccess, summary: MessagesSummary = MessagesSummary()): List<SchoolPage> =
    if (layoutKind(access.role) == LayoutKind.Hub) emptyList() else
    // Announcements are a filter inside the chat list, not a segment of their own.
    listOf(SchoolPage.Conversations, SchoolPage.Suggestions).filter {
        access.allows(it) && when (it) {
            SchoolPage.Conversations -> summary.chatEnabled != false
            SchoolPage.Suggestions -> suggestionsOffered(access)
            else -> true
        }
    }

/** The Messages tab a page belongs to: the segments are one tab (the bar marks a root page only). */
internal fun barOwner(page: SchoolPage, access: SchoolAccess): SchoolPage =
    if (page == SchoolPage.Inbox || page == SchoolPage.Conversations || page == SchoolPage.Suggestions) messagesRoot(access) else page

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
    val state = remember(membershipId, session) { mutableStateOf(MessagesSummary()) }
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
        state.value = MessagesSummary(inbox, rooms?.let { roomUnread(it.items) } ?: 0, rooms?.settings?.groupChatEnabled)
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
    if (segments.size < 2) return
    val tabs = segments.map {
        when (it) {
            SchoolPage.Conversations -> MbTabItem(it.name, stringResource(R.string.conversations_title), summary.roomUnread.takeIf { n -> n > 0 })
            SchoolPage.Suggestions -> MbTabItem(it.name, stringResource(R.string.suggestions_title))
            else -> MbTabItem(it.name, stringResource(R.string.inbox_title), summary.inboxUnread?.takeIf { n -> n > 0 })
        }
    }
    MbTabs(tabs, selectedId = current.name, onSelect = { onSelect(SchoolPage.valueOf(it)) }, modifier = modifier)
}
