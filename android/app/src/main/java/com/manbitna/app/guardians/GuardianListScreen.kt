package com.manbitna.app.guardians

import androidx.compose.runtime.LaunchedEffect
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.GuardianSummary
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.home.DataList
import com.manbitna.app.home.DataListView
import com.manbitna.app.home.DataPage
import com.manbitna.app.home.rememberKept
import com.manbitna.app.home.studentRequest
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.theme.LocalMbColors

/** Guardian search & directory screen on the data view (002 T066; 046; FR-009, FR-012). */
@Composable
fun GuardianListScreen(
    api: StudentsApi,
    membershipId: String,
    hasContactVisibility: Boolean,
    onOpenGuardian: (String) -> Unit,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray = { _, _ -> ByteArray(0) },
) {
    val context = LocalContext.current
    val data = rememberKept("guardians-list", api) {
        DataList<GuardianSummary> { query, cursor ->
            val asked = if (cursor == null) query else query + ("cursor" to cursor)
            when (val res = studentRequest { api.listGuardianDirectory(membershipId, asked) }) {
                is ApiResult.Ok -> DataPage(res.value.items, res.value.nextCursor, res.value.views, res.value.total)
                is ApiResult.Err -> throw IllegalStateException(res.problem.title)
            }
        }
    }
    val call = stringResource(R.string.students_action_call)
    val verify = stringResource(R.string.guardians_action_verify)
    val unverifiedNumber = stringResource(R.string.guardians_view_unverified)
    val unverifiedIdentity = stringResource(R.string.guardians_identity_unverified)
    val write = com.manbitna.app.conversations.rememberWrite(data.page.items.map { it.guardianId }, "guardian")
    val writeLabel = stringResource(R.string.conversations_write)
    val inviter = com.manbitna.app.ui.LocalInviter.current
    LaunchedEffect(inviter?.revision) { if ((inviter?.revision ?: 0) > 0) data.load() }
    val invites = com.manbitna.app.ui.rememberInviteParts()
    val rows = data.page.items.map { g ->
        val parts = invites(g.personId, g.displayName, g.invite, "guardian", null)
        val phone = g.phoneDisplay?.takeIf { hasContactVisibility && it.isNotEmpty() }
        val numberUnverified = phone != null && g.phoneVerified != true
        MbDataRow(
            id = g.guardianId,
            title = g.displayName,
            // The number first: a long line is cut at its end.
            second = listOfNotNull(
                phone?.let { "\u2066$it\u2069" },
                pluralStringResource(R.plurals.guardians_children_count, g.childrenCount, g.childrenCount),
            ).joinToString(" · "),
            chip = when {
                numberUnverified -> MbDataChip(MbStatusKind.Late, unverifiedNumber)
                !g.identityVerified -> MbDataChip(MbStatusKind.Neutral, unverifiedIdentity)
                else -> parts.chip
            },
            button = parts.button,
            menu = parts.menu + listOfNotNull(
                write[g.guardianId]?.let { MbDataAction(writeLabel, R.drawable.ic_message_circle, onClick = it) },
                phone?.let { number ->
                    MbDataAction(call, R.drawable.ic_phone) {
                        context.startActivity(Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", number, null)))
                    }
                },
                if (numberUnverified) MbDataAction(verify, R.drawable.ic_shield_check) { onOpenGuardian(g.guardianId) } else null,
            ),
        )
    }
    Column(modifier = modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(
            title = stringResource(R.string.guardians_directory_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        DataListView(
            name = "guardians-list",
            list = data,
            rows = rows,
            printTitle = stringResource(R.string.guardians_directory_title),
            emptyText = stringResource(R.string.guardians_directory_empty),
            print = { print("guardians/print", it) },
            modifier = Modifier.weight(1f),
            views = data.page.views.map { (key, count) ->
                MbViewTab(key, stringResource(if (key == "unverified") R.string.guardians_view_unverified else R.string.guardians_view_all), count)
            },
            searchLabel = stringResource(
                if (hasContactVisibility) R.string.guardians_directory_search_label_contact
                else R.string.guardians_directory_search_label,
            ),
            onOpen = { onOpenGuardian(it.id) },
        )
    }
}
