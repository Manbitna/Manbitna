package com.manbitna.app.inbox

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.Call
import com.manbitna.api.inbox.generated.models.RecipientStatus
import com.manbitna.api.inbox.generated.models.StatusPage
import com.manbitna.app.R
import com.manbitna.app.api.printBody
import com.manbitna.app.home.rememberListPrint
import com.manbitna.app.ui.LocalInviter
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbDataPhase
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataView
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.theme.LocalMbSpacing

@Composable
internal fun NoticeStatusScreen(membership: InboxApi.Membership, id: String, modifier: Modifier, back: () -> Unit) {
    val actions = rememberInboxActions()
    var state by rememberSaveable { mutableStateOf(MbDataViewState()) }
    var next by rememberKept("status-next/$id") { mutableStateOf<String?>(null) }
    var extra by rememberKept("status-extra/$id") { mutableStateOf<List<RecipientStatus>>(emptyList()) }
    var reminded by remember { mutableStateOf(false) }
    val inviter = LocalInviter.current
    val resources = LocalContext.current.resources
    val digits = LocalMbDigits.current
    var printing by remember { mutableStateOf(MbDataViewState()) }
    val printer = rememberListPrint(stringResource(R.string.inbox_recipient_status)) {
        membership.printList("notices/$id/recipients", printing.printBody().toString())
    }
    val view = state.view ?: "unopened"
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxSize()) {
        MbTopBar(title = stringResource(R.string.inbox_recipient_status), onBack = back)
        InboxLoad("status/$id", rememberInboxActions(), { membership.notice(id) }) { notice, _ ->
            var page by rememberKept("status-page/$id") { mutableStateOf<StatusPage?>(null) }
            // The rows stay while another view or a search is read.
            LoadEffect("status-rows/$id", view, state.q) {
                val read = actions.load {
                    page = membership.recipients(id, view = view, q = state.q).also { next = it.nextCursor; extra = emptyList() }
                }
                if (!read) markFailed()
            }
            val recipients = (page?.items.orEmpty() + extra).distinctBy { it.id }
            val counts = page?.views.orEmpty().associate { it.key to it.count }
            val labels = recipients.associate { row ->
                row.id to stringResource(
                    when (row.state) {
                        RecipientStatus.State.NOT_OPENED -> R.string.inbox_not_opened
                        RecipientStatus.State.OPENED -> R.string.inbox_opened
                        RecipientStatus.State.ACKNOWLEDGED -> R.string.inbox_acknowledged
                    },
                )
            }
            MbDataView(
                state = state,
                onStateChange = { state = it },
                rows = recipients.map { MbDataRow(it.id, it.label, second = (listOf(labels.getValue(it.id)) + it.pupils.orEmpty().joinToString("، ")).filter(String::isNotEmpty).joinToString(" · ")) },
                phase = if (page == null) MbDataPhase.Loading else MbDataPhase.Ready,
                total = page?.total ?: recipients.size,
                emptyText = stringResource(R.string.inbox_no_recipients),
                searchLabel = stringResource(R.string.inbox_search_recipients),
                printTitle = stringResource(R.string.inbox_recipient_status),
                onPrint = { printing = it.copy(view = view); printer.print() },
                views = listOf(
                    MbViewTab("unopened", stringResource(R.string.inbox_not_opened), counts["unopened"] ?: 0),
                    MbViewTab("opened", stringResource(R.string.inbox_opened), counts["opened"] ?: 0),
                    MbViewTab("all", stringResource(R.string.dv_all), counts["all"] ?: 0),
                ),
                onLoadMore = {
                    next?.let { cursor ->
                        actions.run {
                            val more = membership.recipients(id, cursor, view, state.q)
                            extra = extra + more.items
                            next = more.nextCursor
                        }
                    }
                },
                header = {
                    Column(Modifier.padding(vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                        InboxFeedback(actions)
                        printer.failure?.let { MbBanner(MbBannerKind.Error, it) }
                        recipients.filter { it.canCall }.forEach { row -> key(row.id) { UrgentContact(membership, id, row) } }
                        // FR-019: who has not acknowledged or, when that was not asked, who has not opened it.
                        val asks = notice.item.flags.requestAcknowledgement
                        val waiting = asks || (counts["unopened"] ?: 1) > 0
                        if (!notice.item.archived && waiting) {
                            InboxButton(if (asks) R.string.inbox_remind else R.string.inbox_remind_unopened, !actions.busy && !reminded) {
                                actions.write { command ->
                                    val sent = membership.remind(id, notice.item.sequence, command).targetCount
                                    reminded = true
                                    inviter?.say(digits.format(resources.getQuantityString(R.plurals.inbox_reminder_sent, sent, sent)))
                                }
                            }
                        }
                    }
                },
            )
        }
    }
}

@Composable
private fun UrgentContact(membership: InboxApi.Membership, notice: String, recipient: RecipientStatus) {
    val context = LocalContext.current
    val actions = rememberInboxActions()
    var child by remember(recipient.callChildren) { mutableStateOf(recipient.callChildren.singleOrNull()?.id) }
    var unavailable by remember { mutableStateOf(false) }
    if (recipient.callChildren.size > 1) {
        InboxHeading(R.string.inbox_filter_child)
        recipient.callChildren.forEach { option ->
            InboxChoice(option.label, child == option.id) { if (!actions.busy) child = option.id }
        }
    }
    InboxFeedback(actions)
    if (unavailable) InboxText(stringResource(R.string.inbox_dialer_unavailable))
    InboxButton(R.string.inbox_log_call, child != null && !actions.busy) {
        val selected = requireNotNull(child)
        unavailable = false
        actions.write { command ->
            val response = membership.call(notice, recipient.id, Call(selected), command)
            if (!dialerUri.matches(response.telUri)) unavailable = true
            else try {
                context.startActivity(Intent(Intent.ACTION_DIAL, Uri.parse(response.telUri)))
            } catch (_: ActivityNotFoundException) { unavailable = true }
        }
    }
}

private val dialerUri = Regex("tel:\\+[1-9][0-9]{1,14}")
