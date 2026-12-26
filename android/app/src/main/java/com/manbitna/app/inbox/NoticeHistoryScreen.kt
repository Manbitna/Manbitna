package com.manbitna.app.inbox

import com.manbitna.app.home.rememberKept
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.Archive
import com.manbitna.api.inbox.generated.models.Correction
import com.manbitna.api.inbox.generated.models.NoticeDetail
import com.manbitna.api.inbox.generated.models.Version
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbTextArea

@Composable
internal fun NoticeHistoryScreen(
    membership: InboxApi.Membership,
    id: String,
    timezone: String,
    modifier: Modifier,
    back: () -> Unit,
) {
    var generation by remember { mutableStateOf(0) }
    InboxPage(R.string.inbox_history, modifier, back) {
        key(generation) {
            val actions = rememberInboxActions()
            var next by rememberKept("history-next/$id") { mutableStateOf<String?>(null) }
            var extra by rememberKept("history-extra/$id") { mutableStateOf<List<Version>>(emptyList()) }
            InboxLoad("history/$id", actions, {
                val detail = membership.notice(id)
                detail to membership.history(id).also { next = it.nextCursor }
            }) { (detail, history), _ ->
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
                CorrectionForm(detail, actions) { input, command ->
                    membership.correct(id, input, command)
                    generation++
                }
                if (detail.canArchive == true) {
                    var reason by remember { mutableStateOf("") }
                    InboxHeading(R.string.inbox_archive_notice)
                    MbTextArea(reason, { reason = it }, stringResource(R.string.inbox_change_reason),
                        maxChars = 500, enabled = !actions.busy)
                    InboxButton(R.string.inbox_archive_notice, reason.isNotBlank() && !actions.busy) {
                        val input = Archive(detail.item.sequence, reason)
                        actions.write { command -> membership.archive(id, input, command); generation++ }
                    }
                }
            }
        }
    }
}

@Composable
private fun CorrectionForm(
    notice: NoticeDetail,
    actions: InboxActions,
    correct: suspend (Correction, String) -> Unit,
) {
    if (notice.canCorrect != true) return
    var body by remember { mutableStateOf(notice.body) }
    var subject by remember { mutableStateOf(notice.item.title.orEmpty()) }
    var reason by remember { mutableStateOf("") }
    var significant by remember { mutableStateOf(false) }
    var freshAck by remember { mutableStateOf(false) }
    InboxHeading(R.string.inbox_correct)
    InboxTitleField(subject, !actions.busy) { subject = it }
    MbTextArea(body, { body = it }, stringResource(R.string.inbox_body), maxChars = 4000, enabled = !actions.busy)
    MbCheckbox(significant, { significant = it }, stringResource(R.string.inbox_significant_correction), enabled = !actions.busy)
    if (significant && notice.item.flags.requestAcknowledgement) {
        MbCheckbox(freshAck, { freshAck = it }, stringResource(R.string.inbox_fresh_ack), enabled = !actions.busy)
    }
    MbTextArea(reason, { reason = it }, stringResource(R.string.inbox_change_reason), maxChars = 500, enabled = !actions.busy)
    InboxButton(R.string.inbox_correct, body.isNotBlank() && reason.isNotBlank() && !actions.busy) {
        val kind = if (significant) Correction.Kind.SIGNIFICANT_CORRECTION else Correction.Kind.MINOR_CORRECTION
        val input = Correction(notice.item.sequence, kind, body, reason, significant && freshAck, title = subject)
        actions.write { command -> correct(input, command) }
    }
}
