package com.manbitna.app.inbox

import com.manbitna.app.home.rememberKept
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.Version
import com.manbitna.app.R

@Composable
internal fun NoticeHistoryScreen(
    membership: InboxApi.Membership,
    id: String,
    timezone: String,
    modifier: Modifier,
    back: () -> Unit,
) {
    InboxPage(R.string.inbox_history, modifier, back) {
        val actions = rememberInboxActions()
        var next by rememberKept("history-next/$id") { mutableStateOf<String?>(null) }
        var extra by rememberKept("history-extra/$id") { mutableStateOf<List<Version>>(emptyList()) }
        InboxLoad("history/$id", actions, { membership.history(id).also { next = it.nextCursor } }) { history, _ ->
            (history.items + extra).distinctBy { it.sequence }.forEach { version ->
                val label = when (version.kind) {
                    Version.Kind.PUBLISHED -> R.string.inbox_published
                    Version.Kind.MINOR_CORRECTION -> R.string.inbox_minor_correction
                    Version.Kind.SIGNIFICANT_CORRECTION -> R.string.inbox_significant_correction
                    Version.Kind.ARCHIVED -> R.string.inbox_archived
                }
                InboxHeading(label)
                InboxText(inboxDate(version.at, timezone))
                version.body?.let { InboxText(it) }
            }
            next?.let { cursor ->
                InboxButton(R.string.inbox_more, !actions.busy) {
                    actions.run {
                        val page = membership.history(id, cursor)
                        extra = extra + page.items
                        next = page.nextCursor
                    }
                }
            }
        }
    }
}
