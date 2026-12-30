package com.manbitna.app.conversations

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.DirectReport
import com.manbitna.app.api.MessageRecipient
import com.manbitna.app.context.roleLabel
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** A person to write to, or to call while they have not joined. */
@Composable
internal fun RecipientRow(person: MessageRecipient, onPick: () -> Unit) {
    val context = LocalContext.current
    MbListRow(
        primary = person.name,
        secondary = if (person.joined) {
            if (person.pupils.isEmpty()) person.role?.takeIf { person.audience == "staff" }?.let { roleLabel(it, person.form) }
            // Teachers know pupils, not parents (054 FR-022).
            else stringResource(
                R.string.inbox_thread_guardian_of,
                person.pupils.joinToString("، ") { (name, group) -> listOfNotNull(name, group).joinToString(" · ") },
            )
        } else {
            stringResource(R.string.conversations_direct_not_joined)
        },
        trailing = person.phone?.let { number ->
            {
                MbButton(
                    text = stringResource(R.string.conversations_direct_call),
                    variant = MbButtonVariant.Secondary,
                    onClick = { context.startActivity(Intent(Intent.ACTION_DIAL, Uri.parse("tel:$number"))) },
                )
            }
        },
        onClick = if (person.joined) onPick else null,
    )
}

/** 054: everyone the person may write to; someone who has not joined is listed with their number. */
@Composable
internal fun RecipientSheet(vm: ConversationsViewModel, onDismiss: () -> Unit, onOpen: (String) -> Unit, create: @Composable () -> Unit = {}) {
    val sp = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var query by remember { mutableStateOf("") }
    var notJoined by remember { mutableStateOf(false) }

    LaunchedEffect(query) {
        if (query.isNotEmpty()) delay(250)
        vm.loadRecipients(query.trim())
    }

    fun pick(recipient: MessageRecipient) {
        scope.launch {
            val id = vm.openDirect(recipient)
            if (id != null) onOpen(id) else notJoined = true
        }
    }

    MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.conversations_new_title)) {
        Column {
            MbTextField(
                value = query,
                onValueChange = { query = it },
                label = stringResource(R.string.conversations_direct_search),
                modifier = Modifier.padding(start = sp.s4, end = sp.s4, bottom = sp.s3),
            )
            if (notJoined) {
                MbBanner(
                    MbBannerKind.Info,
                    stringResource(R.string.conversations_direct_not_joined_error),
                    Modifier.padding(horizontal = sp.s4, vertical = sp.s2),
                )
            }
            val list = vm.recipients
            LazyColumn(Modifier.fillMaxWidth().heightIn(max = 480.dp)) {
                // 054 FR-022: what can be made, then people; typing leaves only people.
                if (query.isBlank()) item(key = "create") { create() }
                if (list != null && list.items.isEmpty()) {
                    item { MbEmptyState(text = stringResource(R.string.conversations_direct_none), icon = R.drawable.ic_search) }
                }
                listOf(
                    "staff" to R.string.conversations_direct_staff,
                    "guardian" to R.string.conversations_direct_guardians,
                ).forEach { (audience, header) ->
                    val people = list?.items.orEmpty().filter { it.audience == audience }
                    if (people.isNotEmpty()) {
                        item(key = audience) { MbSectionHeader(stringResource(header)) }
                        items(people, key = { "$audience-${it.personId}" }) { person ->
                            RecipientRow(person) { pick(person) }
                        }
                    }
                }
                if (list?.hasMore == true) {
                    item {
                        BasicText(
                            stringResource(R.string.conversations_direct_more),
                            Modifier.padding(sp.s4),
                            style = LocalMbType.current.caption.copy(color = LocalMbColors.current.fg2),
                        )
                    }
                }
            }
        }
    }
}

/** 054: the director's and administrators' list of reported private conversations. Reading one needs a reason. */
@Composable
internal fun DirectReportsSheet(vm: ConversationsViewModel, onDismiss: () -> Unit) {
    val sp = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val scope = rememberCoroutineScope()
    var open by remember { mutableStateOf<DirectReport?>(null) }
    var reason by remember { mutableStateOf("") }
    var closed by remember { mutableStateOf(false) }

    MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.conversations_direct_reports)) {
        LazyColumn(Modifier.fillMaxWidth().heightIn(max = 560.dp)) {
            if (closed) {
                item {
                    MbBanner(
                        MbBannerKind.Info,
                        stringResource(R.string.conversations_direct_report_closed),
                        Modifier.padding(horizontal = sp.s4),
                    )
                }
            }
            vm.lastError?.let { error ->
                item { MbBanner(MbBannerKind.Error, error, Modifier.padding(horizontal = sp.s4)) }
            }
            val report = open
            if (report == null) {
                if (vm.reports.isEmpty()) {
                    item { MbEmptyState(text = stringResource(R.string.conversations_direct_reports_empty), icon = R.drawable.ic_lock) }
                }
                items(vm.reports, key = { it.id }) { r ->
                    MbListRow(
                        primary = r.participants,
                        secondary = "${r.reason} · ${schoolDates().moment(r.createdAt)}",
                        chevron = true,
                        onClick = { open = r; reason = ""; closed = false; vm.endReview() },
                    )
                }
            } else {
                item { MbListRow(primary = report.participants, secondary = report.reason) }
                val reviewed = vm.reviewed
                if (reviewed == null) {
                    item {
                        Column(Modifier.padding(sp.s4), verticalArrangement = Arrangement.spacedBy(sp.s3)) {
                            BasicText(
                                stringResource(R.string.conversations_direct_review_warning),
                                style = type.caption.copy(color = colors.fg2),
                            )
                            MbTextField(
                                value = reason,
                                onValueChange = { reason = it },
                                label = stringResource(R.string.conversations_direct_review_reason),
                            )
                            MbButton(
                                text = stringResource(R.string.conversations_direct_review),
                                enabled = reason.isNotBlank(),
                                onClick = { scope.launch { vm.review(report.conversationId, reason.trim()) } },
                            )
                        }
                    }
                } else {
                    item { MbSectionHeader(stringResource(R.string.conversations_direct_review_upto)) }
                    items(reviewed.posts, key = { it.id }) { post ->
                        MbListRow(primary = post.authorLabel, below = {
                            BasicText(post.body, style = type.body.copy(color = colors.fg, textDirection = TextDirection.Content))
                        })
                    }
                }
                item {
                    com.manbitna.app.ui.components.MbButtonRow(modifier = Modifier.padding(sp.s4)) { button ->
                        fun close(status: String) {
                            scope.launch {
                                if (vm.closeReport(report.id, status)) {
                                    open = null
                                    closed = true
                                }
                            }
                        }
                        MbButton(
                            text = stringResource(R.string.conversations_direct_report_dismissed),
                            variant = MbButtonVariant.Secondary,
                            modifier = button,
                            onClick = { close("dismissed") },
                        )
                        MbButton(
                            text = stringResource(R.string.conversations_direct_report_reviewed),
                            modifier = button,
                            onClick = { close("reviewed") },
                        )
                    }
                }
            }
        }
    }
}
