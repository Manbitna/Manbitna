package com.manbitna.app.home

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
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbDataPhase
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbDataView
import com.manbitna.app.ui.components.MbDataViewState
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.failureText
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

/** One page of a list, with the count of each view in the server's order. */
data class DataPage<T>(
    val items: List<T>,
    val nextCursor: String? = null,
    val views: List<Pair<String, Int>> = emptyList(),
    val total: Int = items.size,
)

/** `items`, `next_cursor`, `views` and `total` of a list answer. */
fun <T> dataPage(body: JSONObject, item: (JSONObject) -> T): DataPage<T> {
    fun objects(key: String) = body.optJSONArray(key)?.let { array -> (0 until array.length()).map(array::getJSONObject) }.orEmpty()
    val items = objects("items").map(item)
    return DataPage(
        items,
        body.optString("next_cursor").takeIf { !body.isNull("next_cursor") && it.isNotEmpty() },
        objects("views").map { it.getString("key") to it.getInt("count") },
        body.optInt("total", items.size),
    )
}

/** The address parameters of a state (046 contracts). */
fun MbDataViewState.query(): Map<String, String> = buildMap {
    view?.let { put("view", it) }
    if (q.isNotBlank()) put("q", q.trim())
    putAll(filters)
    sort?.let { put("sort", it) }
}

/** The body of `POST …/print`: the selected ids, or `all`, or neither for every result. */
fun MbDataViewState.printBody(): JSONObject = JSONObject().apply {
    view?.let { put("view", it) }
    if (q.isNotBlank()) put("q", q.trim())
    sort?.let { put("sort", it) }
    put("filters", JSONObject(filters))
    put("ids", JSONArray(ids.toList()))
    put("all", all)
    if (title.isNotEmpty()) put("title", title)
    if (columns.isNotEmpty()) put("columns", JSONArray(columns))
}

/** What a list screen holds: its state and the loaded rows. Kept by the screen across a visit to a record. */
class DataList<T>(private val fetch: suspend (query: Map<String, String>, cursor: String?) -> DataPage<T>) {
    var state by mutableStateOf(MbDataViewState())
    var page by mutableStateOf(DataPage<T>(emptyList()))
        private set
    var phase by mutableStateOf(MbDataPhase.Loading)
        private set
    var loadingMore by mutableStateOf(false)
        private set
    private var shown: Map<String, String>? = null

    /** Loads the first page of the current state; an answer for an older state is dropped. */
    suspend fun load() {
        val asked = state.query()
        if (asked != shown) phase = MbDataPhase.Loading
        try {
            val next = fetch(asked, null)
            if (asked != state.query()) return
            page = next
            shown = asked
            phase = MbDataPhase.Ready
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // The rows already shown for this state stay.
            if (asked == state.query() && asked != shown) phase = MbDataPhase.Failed
        }
    }

    suspend fun more() {
        val cursor = page.nextCursor ?: return
        val asked = state.query()
        if (loadingMore || asked != shown) return
        loadingMore = true
        try {
            val next = fetch(asked, cursor)
            if (asked == shown) page = page.copy(items = page.items + next.items, nextCursor = next.nextCursor)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // The button stays for another try.
        } finally {
            loadingMore = false
        }
    }

    /** How many results [draft] would give, for the filter sheet. */
    suspend fun countOf(draft: MbDataViewState): Int? = try {
        fetch(draft.query(), null).total
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (_: Exception) {
        null
    }
}

/** A [DataList] drawn by [MbDataView]: loads on a state change, prints the selection or the results. */
@Composable
internal fun <T> DataListView(
    name: String,
    list: DataList<T>,
    rows: List<MbDataRow>,
    emptyText: String,
    printTitle: String,
    print: suspend (JSONObject) -> ByteArray,
    modifier: Modifier = Modifier,
    views: List<MbViewTab> = emptyList(),
    searchLabel: String? = null,
    filters: List<MbDataFilter> = emptyList(),
    onOpen: ((MbDataRow) -> Unit)? = null,
    bulk: List<MbDataAction> = emptyList(),
    fields: List<com.manbitna.app.ui.components.MbColumn> = emptyList(),
    choiceList: String = name,
    emptyAction: MbDataAction? = null,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val printLabel = stringResource(R.string.directory_print_action)
    var printFailure by remember { mutableStateOf<Throwable?>(null) }
    printFailure?.let { error ->
        val text = failureText(error)
        LaunchedEffect(error) {
            Toast.makeText(context, text, Toast.LENGTH_LONG).show()
            printFailure = null
        }
    }
    LoadEffect(name, list, list.state.query(), failed = { list.phase == MbDataPhase.Failed }) {
        if (list.state.q.isNotEmpty()) kotlinx.coroutines.delay(300)
        list.load()
    }
    var draft by remember { mutableStateOf<MbDataViewState?>(null) }
    var draftCount by remember { mutableStateOf<Int?>(null) }
    LaunchedEffect(draft) { draftCount = draft?.let { list.countOf(it) } }
    MbDataView(
        state = list.state,
        onStateChange = { list.state = it },
        rows = rows,
        total = list.page.total,
        emptyText = emptyText,
        printTitle = printTitle,
        onPrint = { printing ->
            val body = printing.printBody()
            scope.launch {
                try {
                    printPdf(context, printLabel, print(body))
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (error: Exception) {
                    printFailure = error
                }
            }
        },
        modifier = modifier,
        views = views,
        searchLabel = searchLabel,
        filters = filters,
        phase = list.phase,
        onRetry = { scope.launch { list.load() } },
        loadingMore = list.loadingMore,
        onLoadMore = { scope.launch { list.more() } },
        onOpen = onOpen,
        bulk = bulk,
        fields = fields,
        choiceList = choiceList,
        emptyAction = emptyAction,
        draftCount = draftCount,
        onDraftChange = { draft = it },
    )
}
