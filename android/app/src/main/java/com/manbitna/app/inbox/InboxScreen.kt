package com.manbitna.app.inbox

import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.home.MessagesFilter
import com.manbitna.app.home.MessagesFilterRow
import com.manbitna.app.ui.components.MbBottomSheet
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.Column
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
import com.manbitna.api.inbox.generated.models.Selection
import com.manbitna.app.R
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen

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

/** The folders; what was archived is a view of the received ones (046). */
enum class NoticeView(val label: Int) {
    Received(R.string.inbox_received),
    Sent(R.string.inbox_sent),
    Drafts(R.string.inbox_drafts),
}

/** Marks a route id as "open this notice's read status" rather than the notice itself. */
const val STATUS_PREFIX = "status:"

/** Marks a route id as "open the composer" (Home's announcement action). */
const val COMPOSE_ID = "compose"

/**
 * 044 FR-017: the composer audience a Spotlight target names: groups with their recipients, or one pupil's guardians.
 * Null when it names none, so the composer starts as from the inbox.
 */
/** 054 FR-025: the composer opened as an official discussion. A route's `relatedId`, which is saved with the stack. */
const val COMPOSE_DISCUSSION = "discussion"

fun composeSelection(query: Map<String, String>): Selection? {
    val groups = query["groups"]?.split(',')?.map(String::trim)?.filter(String::isNotEmpty).orEmpty()
    val recipients = Selection.GroupRecipients.entries.firstOrNull { it.value == query["recipients"] }
    val student = query["student"]
    return when {
        groups.isNotEmpty() -> Selection(Selection.Mode.GROUPS, groupIds = groups.toSet(), groupRecipients = recipients)
        student != null -> Selection(Selection.Mode.PUPILS, studentIds = setOf(student))
        else -> null
    }
}

/** The private threads chip of the announcements row: it opens the threads, it is not a folder. */
private const val THREADS_FILTER = "threads"

@Composable
fun InboxScreen(
    api: KtorManbitnaApi,
    context: MembershipContext,
    token: String,
    initialNotice: String?,
    onExit: () -> Unit,
    modifier: Modifier = Modifier,
    /** The data view calls of the drafts list (046). */
    queue: QueueSource,
    suggestions: Boolean = false,
    onSuggestions: () -> Unit = {},
    initialDestination: String? = null,
    /** 044: the audience Spotlight read, for the composer opened by [COMPOSE_ID]; nothing is saved until the person saves. */
    initialSelection: Selection? = null,
) {
    val membership = remember(api, context.membershipId, token) {
        api.inbox.withSession(token).forMembership(context.membershipId)
    }
    val androidContext = LocalContext.current.applicationContext
    val recovery = remember(token, context.membershipId) {
        DraftRecovery(androidContext, token, context.membershipId).also { it.keeps = context.support == null }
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
    var threadView by rememberSaveable(initialDestination) {
        mutableStateOf(HANDOVER.takeIf { initialDestination == HANDOVER })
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
                    membership, view, { view = it }, canCompose,
                    onCompose = { route = InboxRoute.Compose(null) },
                    onOpen = { route = InboxRoute.Notice(it) },
                    onOpenDraft = { route = InboxRoute.Compose(it) },
                    onThreads = { route = InboxRoute.Threads },
                    onPreferences = { route = InboxRoute.Preferences },
                    onSettings = { route = InboxRoute.Settings }.takeIf { office && (context.role == "director" || "manage_roles" in context.permissions) },
                    // As a bottom-bar root the list hands the header the navigator's own back, which it hides (028 M01).
                    back = if (onExit === LocalMbShell.current.rootBack) onExit else back,
                    modifier = modifier,
                    queue = queue,
                    open = (route as? InboxRoute.Notice)?.id,
                    composing = route is InboxRoute.Compose,
                )
                key(route) {
                    when (val sheet = route) {
                        is InboxRoute.Compose -> ComposeNoticeScreen(
                            membership, recovery, sheet.id, office, back,
                            initialDiscussion = initialDestination == COMPOSE_DISCUSSION && sheet.id == null,
                            initialSelection = initialSelection.takeIf { sheet.id == null && initialNotice == COMPOSE_ID },
                        ) { route = InboxRoute.Notice(it) }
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
                membership, context, queue, threadView, { threadView = it }, modifier, back,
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
    membership: InboxApi.Membership,
    view: NoticeView,
    onView: (NoticeView) -> Unit,
    canCompose: Boolean,
    onCompose: () -> Unit,
    onOpen: (String) -> Unit,
    onOpenDraft: (String) -> Unit,
    onThreads: () -> Unit,
    onPreferences: () -> Unit,
    onSettings: (() -> Unit)?,
    back: () -> Unit,
    modifier: Modifier,
    queue: QueueSource,
    /** The notice in the sheet: closing it asks the list again, for what is still unread. */
    open: String?,
    composing: Boolean,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxSize().background(colors.bg)) {
        // 028 FR-033: the Messages segments are the header; the folders, settings and compose share one row, as in التواصل.
        val folders = NoticeView.entries.filter { canCompose || it == NoticeView.Received }
        MessagesFilterRow(
            filters = folders.map { MessagesFilter(it.name, stringResource(it.label)) } +
                MessagesFilter(THREADS_FILTER, stringResource(R.string.inbox_threads)),
            selected = view.name,
            onSelect = { id -> if (id == THREADS_FILTER) onThreads() else onView(NoticeView.valueOf(id)) },
            modifier = Modifier.padding(horizontal = space.s4, vertical = space.s3),
            // Alert preferences live in حسابي; the button opens the school's inbox settings, for those who may edit them.
            settingsLabel = stringResource(R.string.inbox_settings),
            onSettings = onSettings,
            createLabel = stringResource(R.string.inbox_new_notice),
            onCreate = onCompose.takeIf { canCompose },
        )
        // The drafts' data view scrolls by itself.
        if (view == NoticeView.Drafts) DraftsList(membership, queue, onOpenDraft, Modifier.weight(1f), refreshKey = composing)
        else key(view) {
            RowsScreen(
                queue, "notices", "/inbox/notices/print", stringResource(R.string.inbox_title), stringResource(R.string.inbox_no_notices),
                Modifier.weight(1f),
                initialView = "sent".takeIf { view == NoticeView.Sent },
                refreshKey = open to composing,
                onOpen = onOpen,
            )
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
