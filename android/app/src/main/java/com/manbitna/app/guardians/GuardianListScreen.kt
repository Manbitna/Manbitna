package com.manbitna.app.guardians

import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.home.query
import com.manbitna.api.InviteMany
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
    /** The view the list opens on (FR-032). */
    startView: String? = null,
    /** With the guardians after it when the list is the queue of unverified identities, null otherwise. */
    onOpenGuardian: (id: String, next: List<String>?) -> Unit,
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
        }.apply { state = state.copy(view = startView) }
    }
    fun open(id: String) = onOpenGuardian(
        id,
        if (data.state.view != "identity") null else data.page.items.map { it.guardianId }.let { all -> all.drop(all.indexOf(id) + 1) },
    )
    // Everyone the choice names, page by page for «every result»: the invitation takes persons, the list guardians.
    suspend fun persons(state: com.manbitna.app.ui.components.MbDataViewState, only: (GuardianSummary) -> Boolean = { true }): List<String> {
        val query = state.query()
        val found = mutableListOf<GuardianSummary>()
        var cursor: String? = null
        do {
            val page = when (val r = studentRequest { api.listGuardianDirectory(membershipId, if (cursor == null) query else query + ("cursor" to cursor!!)) }) {
                is ApiResult.Ok -> r.value
                is ApiResult.Err -> throw com.manbitna.app.api.ProblemException(com.manbitna.app.api.ApiProblem(r.problem.status, r.problem.code, r.problem.title))
            }
            found += page.items
            cursor = page.nextCursor
        } while (cursor != null)
        return found.filter(only).map { it.personId }
    }
    val call = stringResource(R.string.students_action_call)
    val verify = stringResource(R.string.guardians_action_verify)
    val unverifiedNumber = stringResource(R.string.number_unverified)
    val unverifiedIdentity = stringResource(R.string.guardians_identity_unverified)
    val write = com.manbitna.app.conversations.rememberWrite(data.page.items.map { it.guardianId }, "guardian")
    val writeLabel = stringResource(R.string.conversations_write)
    val inviter = com.manbitna.app.ui.LocalInviter.current
    LaunchedEffect(inviter?.revision) { if ((inviter?.revision ?: 0) > 0) data.load() }
    val invites = com.manbitna.app.ui.rememberInviteParts()
    // The server sends the account only to someone who may invite.
    val mayInvite = inviter != null && data.page.items.any { it.invite != null }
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
                if (numberUnverified) MbDataAction(verify, R.drawable.ic_shield_check) { open(g.guardianId) } else null,
            ),
        )
    }
    Column(modifier = modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        MbTopBar(
            title = stringResource(R.string.guardians_directory_title),
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
            // 057 FR-003: everyone of the list without an account.
            actions = if (!mayInvite) null else {
                {
                    MbIconButton(R.drawable.ic_mail, stringResource(R.string.invite_missing_action), {
                        val state = data.state.leaveSelection()
                        inviter?.inviteMany { InviteMany(personIds = persons(state) { it.invite?.state == "none" || it.invite?.state == "no_email" }) }
                    })
                }
            },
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
                MbViewTab(key, stringResource(
                    when (key) {
                        "unverified" -> R.string.number_unverified
                        "identity" -> R.string.guardians_view_identity
                        else -> R.string.guardians_view_all
                    },
                ), count)
            },
            searchLabel = stringResource(
                if (hasContactVisibility) R.string.guardians_directory_search_label_contact
                else R.string.guardians_directory_search_label,
            ),
            onOpen = { open(it.id) },
            bulk = if (!mayInvite) emptyList() else listOf(
                MbDataAction(stringResource(R.string.invite_action), R.drawable.ic_mail) {
                    val state = data.state
                    val ticked = data.page.items.filter { it.guardianId in state.ids }.map { it.personId }
                    inviter?.inviteMany { InviteMany(personIds = if (state.all) persons(state) else ticked) }
                },
            ),
        )
    }
}
