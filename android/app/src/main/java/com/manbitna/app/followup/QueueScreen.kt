package com.manbitna.app.followup

import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ProblemException
import com.manbitna.app.home.printPdf
import com.manbitna.app.schedule.rowChip
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbDataPhase
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataView
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.isolate
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONObject

/** The calls of a queue list (046): its page, its print and its bulk actions, all for one state. */
interface QueueSource {
    suspend fun page(path: String, query: List<Pair<String, String>>): JSONObject
    suspend fun print(path: String, body: JSONObject): ByteArray
    suspend fun act(path: String, body: JSONObject)
}

/** What the list's address would say, as query pairs. [view] is sent whenever the list names its views: it asks for the data view. */
internal fun queueQuery(state: MbDataViewState, firstView: String?, cursor: String? = null): List<Pair<String, String>> =
    buildList {
        (state.view ?: firstView)?.let { add("view" to it) }
        if (state.q.isNotEmpty()) add("q" to state.q)
        state.sort?.let { add("sort" to it) }
        state.filters.forEach { (name, value) -> add(name to value) }
        cursor?.let { add("cursor" to it) }
    }

internal fun queueSelection(state: MbDataViewState, firstView: String?): JSONObject = JSONObject()
    .put("view", state.view ?: firstView.orEmpty())
    .put("q", state.q)
    .put("filters", JSONObject(state.filters))
    .put("ids", org.json.JSONArray(state.ids.toList()))
    .put("all", state.all)
    .apply { state.sort?.let { put("sort", it) } }
    .apply { if (state.title.isNotEmpty()) put("title", state.title) }

private data class Loaded(
    val rows: List<JSONObject> = emptyList(),
    val tabs: List<MbViewTab> = emptyList(),
    val total: Int = 0,
    /** The list stopped at its row limit: the total reads «200+». */
    val cut: Boolean = false,
    val next: String? = null,
    val asked: List<MbDataFilter> = emptyList(),
    val search: String? = null,
    val totals: String? = null,
)

private fun parse(page: JSONObject): Loaded {
    val items = page.getJSONArray("items")
    val views = page.optJSONArray("views")
    val filters = page.optJSONArray("filters")
    val totals = page.optJSONArray("totals")
    return Loaded(
        rows = List(items.length()) { items.getJSONObject(it) },
        totals = List(totals?.length() ?: 0) { totals!!.getJSONObject(it) }
            .joinToString(" · ") { "${it.getString("label")} ${isolate(it.getString("text"))}" }.ifEmpty { null },
        tabs = List(views?.length() ?: 0) { views!!.getJSONObject(it) }
            .map { MbViewTab(it.getString("key"), it.optString("label"), if (it.isNull("count")) null else it.getInt("count")) },
        search = page.optString("search").takeIf { it.isNotEmpty() && !page.isNull("search") },
        total = page.optInt("total", items.length()),
        cut = page.optBoolean("truncated"),
        next = page.optString("next_cursor").takeIf { it.isNotEmpty() && !page.isNull("next_cursor") },
        asked = List(filters?.length() ?: 0) { filters!!.getJSONObject(it) }.map { filter ->
            val choices = filter.getJSONArray("choices")
            MbDataFilter(
                filter.getString("name"), filter.optString("label"),
                List(choices.length()) { choices.getJSONObject(it) }.map { MbOption(it.getString("value"), it.getString("label")) },
                date = filter.optBoolean("date"),
            )
        },
    )
}

/**
 * A queue as the one data view: it loads, filters, prints and runs the bulk actions; [row] turns an
 * item of the answer into its row, and calls `reload` after it changed something.
 */
@Composable
internal fun QueueScreen(
    source: QueueSource,
    path: String,
    /** `key to label`; the first is the default. Null takes the views, filters and search the server names. */
    views: List<Pair<String, String>>?,
    filters: List<Pair<String, String>>,
    searchLabel: String?,
    emptyText: String,
    printName: String,
    row: (item: JSONObject, reload: () -> Unit, run: (suspend () -> Unit) -> Unit) -> MbDataRow,
    modifier: Modifier = Modifier,
    printPath: String = "$path/print",
    bulk: List<Pair<String, MbDataAction>> = emptyList(),
    onOpen: ((JSONObject) -> Unit)? = null,
    /** A page to draw before the first answer: the snapshots. */
    preview: JSONObject? = null,
    /** Scrolls above the list: the record the list belongs to. */
    header: (@Composable () -> Unit)? = null,
    /** The filters the list opens with, from its route. */
    initialFilters: Map<String, String> = emptyMap(),
    /** Ask the list again when this changes. */
    refreshKey: Any? = null,
    /** Orders besides the usual one, `sort` value to label. */
    sorts: List<Pair<String, String>> = emptyList(),
    /** Bulk actions the screen runs itself, on the chosen items that are loaded; `leave` ends the selection. */
    chosen: List<Pair<MbDataAction, (items: List<JSONObject>, leave: () -> Unit) -> Unit>> = emptyList(),
    /** The view the list opens on, when it is not the default. */
    initialView: String? = null,
    /** Filters the page around the list chooses: sent and printed with it, never shown as its own. */
    fixed: Map<String, String> = emptyMap(),
    onState: (MbDataViewState) -> Unit = {},
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var state by rememberSaveable(path, initialFilters, initialView) { mutableStateOf(MbDataViewState(view = initialView, filters = initialFilters)) }
    var loaded by remember(path) { mutableStateOf(preview?.let(::parse)) }
    var failed by remember(path) { mutableStateOf(false) }
    var actionFailed by remember(path) { mutableStateOf(false) }
    var more by remember(path) { mutableStateOf(false) }
    var attempt by remember(path) { mutableIntStateOf(0) }
    val first = views?.let { it.firstOrNull()?.first.orEmpty() }
    val asking = state.copy(filters = state.filters + fixed)
    val query = queueQuery(asking, first)
    val reload = { attempt++; Unit }
    val run: (suspend () -> Unit) -> Unit = { block ->
        actionFailed = false
        scope.launch {
            try {
                block()
                reload()
            } catch (_: ProblemException) {
                actionFailed = true
            }
        }
    }

    LaunchedEffect(source, query, attempt, refreshKey) {
        // Typing settles before the list is asked again.
        if (state.q.isNotEmpty()) delay(250)
        failed = false
        try {
            loaded = parse(source.page(path, query))
        } catch (_: ProblemException) {
            failed = true
        }
    }

    LaunchedEffect(state) { onState(state) }

    val items = loaded?.rows.orEmpty()
    val rows = items.map { row(it, reload, run) }
    val actionError = stringResource(R.string.mobile_data_view_failed)
    androidx.compose.runtime.LaunchedEffect(actionFailed) {
        if (actionFailed) {
            android.widget.Toast.makeText(context, actionError, android.widget.Toast.LENGTH_LONG).show()
            actionFailed = false
        }
    }
    MbDataView(
        state = state,
        onStateChange = { state = it },
        rows = rows,
        total = loaded?.total ?: 0,
        cut = loaded?.cut == true,
        emptyText = emptyText,
        printTitle = printName,
        onPrint = { printing -> run { printPdf(context, printName, source.print(printPath, queueSelection(asking.copy(ids = printing.ids, all = printing.all, title = printing.title), first))) } },
        modifier = modifier,
        header = header,
        totals = loaded?.totals,
        sorts = sorts.map { (value, label) -> MbOption(value, label) },
        views = views?.map { (key, label) -> MbViewTab(key, label, loaded?.tabs?.firstOrNull { it.key == key }?.count) } ?: loaded?.tabs.orEmpty(),
        searchLabel = if (views == null) loaded?.search else searchLabel,
        filters = if (views == null) loaded?.asked.orEmpty() else filters.map { (name, label) ->
            MbDataFilter(
                name, label, loaded?.asked?.firstOrNull { it.name == name }?.choices.orEmpty(),
                date = name == "date" || name == "from" || name == "to",
            )
        },
        phase = when {
            failed -> MbDataPhase.Failed
            loaded == null -> MbDataPhase.Loading
            else -> MbDataPhase.Ready
        },
        onRetry = reload,
        loadingMore = more,
        onLoadMore = {
            val next = loaded?.next ?: return@MbDataView
            more = true
            scope.launch {
                try {
                    val page = parse(source.page(path, queueQuery(asking, first, next)))
                    loaded = page.copy(rows = items + page.rows)
                } catch (_: ProblemException) {
                    failed = true
                } finally {
                    more = false
                }
            }
        },
        onOpen = onOpen?.let { open -> { row -> items.getOrNull(rows.indexOfFirst { it.id == row.id })?.let(open); Unit } },
        bulk = bulk.map { (suffix, action) ->
            action.copy(onClick = { run { source.act("$path/$suffix", queueSelection(state, first)); state = state.leaveSelection() } })
        } + chosen.map { (action, block) ->
            action.copy(onClick = { block(items.filterIndexed { i, _ -> state.isSelected(rows[i].id) }) { state = state.leaveSelection() } })
        },
    )
}

/** A list the server words whole (046, openapi `ListRows`): its rows, views, filters and search come with the answer. */
@Composable
internal fun RowsScreen(
    source: QueueSource,
    path: String,
    printPath: String,
    title: String,
    emptyText: String,
    modifier: Modifier = Modifier,
    initialView: String? = null,
    fixed: Map<String, String> = emptyMap(),
    refreshKey: Any? = null,
    header: (@Composable () -> Unit)? = null,
    preview: JSONObject? = null,
    onState: (MbDataViewState) -> Unit = {},
    /** Null when rows do not open. */
    onOpen: ((id: String) -> Unit)? = null,
) = QueueScreen(
    source = source,
    path = "/lists/$path",
    views = null,
    filters = emptyList(),
    searchLabel = null,
    emptyText = emptyText,
    printName = title,
    row = { item, _, _ ->
        MbDataRow(
            id = item.getString("id"),
            title = item.getString("title"),
            second = item.optString("second"),
            chip = rowChip(item, "chip"),
            day = item.optString("day").takeIf { it.isNotEmpty() && !item.isNull("day") },
        )
    },
    modifier = modifier,
    printPath = printPath,
    onOpen = onOpen?.let { open -> { open(it.getString("id")) } },
    preview = preview,
    header = header,
    refreshKey = refreshKey,
    initialView = initialView,
    fixed = fixed,
    onState = onState,
)

/**
 * A list the app already holds whole (046): a settings list, or one that works offline. [printPath] prints the
 * chosen rows, or all; the header, with the page's own actions, scrolls above.
 */
@Composable
internal fun LocalRows(
    source: QueueSource,
    printPath: String,
    title: String,
    emptyText: String,
    rows: List<MbDataRow>,
    modifier: Modifier = Modifier,
    phase: MbDataPhase = MbDataPhase.Ready,
    onRetry: () -> Unit = {},
    views: List<MbViewTab> = emptyList(),
    state: MbDataViewState,
    onState: (MbDataViewState) -> Unit,
    header: (@Composable () -> Unit)? = null,
    onOpen: ((id: String) -> Unit)? = null,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var printFailed by remember { mutableStateOf(false) }
    MbDataView(
        state = state,
        onStateChange = onState,
        rows = rows,
        total = rows.size,
        emptyText = emptyText,
        printTitle = title,
        onPrint = { printing ->
            printFailed = false
            scope.launch {
                try {
                    printPdf(context, title, source.print(printPath, queueSelection(printing, views.firstOrNull()?.key)))
                } catch (_: ProblemException) {
                    printFailed = true
                }
            }
        },
        modifier = modifier,
        views = views,
        phase = phase,
        onRetry = onRetry,
        header = if (header == null && !printFailed) null else {
            {
                Column {
                    header?.invoke()
                    if (printFailed) MbBanner(MbBannerKind.Error, stringResource(R.string.mobile_data_view_failed), onClose = { printFailed = false })
                }
            }
        },
        onOpen = onOpen?.let { open -> { open(it.id) } },
    )
}
