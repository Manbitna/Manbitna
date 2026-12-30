package com.manbitna.app.schedule

import android.widget.Toast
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
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.parseSessionView
import com.manbitna.app.followup.QueueScreen
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.problemText
import kotlinx.coroutines.launch
import org.json.JSONObject

/** The chip of a `{prefix}_kind` / `{prefix}_label` pair of a row, when the row has one. */
internal fun rowChip(item: JSONObject, prefix: String): MbDataChip? {
    val label = item.optString("${prefix}_label").takeIf { it.isNotEmpty() && !item.isNull("${prefix}_label") } ?: return null
    val kind = MbStatusKind.entries.firstOrNull { it.name.equals(item.optString("${prefix}_kind"), ignoreCase = true) }
    return MbDataChip(kind ?: MbStatusKind.Neutral, label)
}

/** حصص اليوم (046 T030): the day's classes as the one data view, with the views of the web. */
@Composable
internal fun OfficeTodayList(
    source: QueueSource,
    onOpenSession: (SessionView) -> Unit,
    onCancelSession: (String) -> Unit,
    /** Reminds the teacher of a late register (027 FR-008). */
    onRemind: suspend (String) -> Unit,
    modifier: Modifier = Modifier,
    preview: JSONObject? = null,
) {
    val open: (JSONObject) -> Unit = { onOpenSession(parseSessionView(it.getJSONObject("session"))) }
    val openRegister = stringResource(R.string.outstanding_open)
    val cancel = stringResource(R.string.session_cancel_action)
    val remind = stringResource(R.string.home_remind)
    val reminded = stringResource(R.string.outstanding_reminded_toast)
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var refusal by remember { mutableStateOf<ApiProblem?>(null) }
    refusal?.let {
        val text = if (it.status == 429) stringResource(R.string.outstanding_reminded) else problemText(it)
        LaunchedEffect(it) { Toast.makeText(context, text, Toast.LENGTH_SHORT).show() }
    }
    val send: (String) -> Unit = { id ->
        scope.launch {
            refusal = try {
                onRemind(id)
                Toast.makeText(context, reminded, Toast.LENGTH_SHORT).show()
                null
            } catch (e: ProblemException) {
                e.problem
            }
        }
    }
    QueueScreen(
        source = source,
        path = "/today",
        views = listOf(
            "all" to stringResource(R.string.behaviour_filter_all),
            "late" to stringResource(R.string.sessions_view_late),
            "noteacher" to stringResource(R.string.sessions_view_no_teacher),
            "cancelled" to stringResource(R.string.sessions_view_cancelled),
        ),
        filters = listOf(
            "date" to stringResource(R.string.ui_col_date),
            "teacher" to stringResource(R.string.ui_col_teacher),
            "room" to stringResource(R.string.ui_col_room),
        ),
        searchLabel = stringResource(R.string.sessions_search_label),
        emptyText = stringResource(R.string.today_empty),
        printName = stringResource(R.string.today_title),
        modifier = modifier,
        onOpen = open,
        preview = preview,
        row = { item, _, _ ->
            val id = item.getJSONObject("session").getString("id")
            MbDataRow(
                id = id,
                title = item.getString("title"),
                second = item.getString("second"),
                chip = rowChip(item, "register") ?: rowChip(item, "change"),
                menu = buildList {
                    add(MbDataAction(openRegister, R.drawable.ic_clipboard_check) { open(item) })
                    // A daily register belongs to the group's first lesson of the day.
                    if (item.optBoolean("remindable")) add(MbDataAction(remind, R.drawable.ic_bell) { send(item.optString("register_session_id", id)) })
                    if (item.optBoolean("cancellable")) add(MbDataAction(cancel, R.drawable.ic_x, danger = true) { onCancelSession(id) })
                },
            )
        },
    )
}
