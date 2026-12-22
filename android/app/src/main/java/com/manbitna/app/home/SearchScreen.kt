package com.manbitna.app.home

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.OfficeApi
import com.manbitna.app.api.SearchResults
import com.manbitna.app.api.Target
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbSpacing
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.currentCoroutineContext

/** The characters a query needs before the server answers; the server says the same in `minChars`. */
private const val MIN_CHARS = 2
private const val DEBOUNCE_MS = 300L

private fun kindTitle(kind: String): Int = when (kind) {
    "students" -> R.string.students_directory_title
    "guardians" -> R.string.search_guardians
    "teachers" -> R.string.teachers_directory_title
    else -> R.string.employees_directory_title
}

/**
 * Global search (012 FR-016, 022 FR-004): one field, results by kind with at most five each and a "view all"
 * that opens the directory with the same query. The server applies the same access as the web rail search.
 */
@Composable
internal fun SearchScreen(
    office: OfficeApi,
    onOpen: (Target) -> Unit,
    modifier: Modifier = Modifier,
) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    var query by rememberSaveable { mutableStateOf("") }
    var results by rememberKept("search-results") { mutableStateOf<SearchResults?>(null) }
    var failure by rememberKept("search-failure") { mutableStateOf<Throwable?>(null) }
    var loading by remember { mutableStateOf(false) }
    val text = query.trim()

    LoadEffect("search", text, failed = { failure != null }) {
        if (text.length < MIN_CHARS) {
            results = null
            failure = null
            loading = false
            return@LoadEffect
        }
        delay(DEBOUNCE_MS)
        loading = true
        try {
            val found = office.search(text)
            currentCoroutineContext().ensureActive()
            results = found
            failure = null
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
        loading = false
    }

    Column(modifier.fillMaxSize()) {
        MbSearchField(
            query = query,
            onQueryChange = { query = it },
            label = stringResource(R.string.search_label),
            modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            loading = loading,
            clearLabel = stringResource(R.string.action_close),
        )
        val found = results
        when {
            failure != null -> MbEmptyState(failureText(failure!!), Modifier.padding(space.s4))
            text.length < MIN_CHARS -> MbEmptyState(stringResource(R.string.search_hint), Modifier.padding(space.s4))
            found == null -> MbSkeleton(rows = 3, modifier = Modifier.padding(space.s4))
            found.groups.all { it.items.isEmpty() } -> MbEmptyState(stringResource(R.string.search_none), Modifier.padding(space.s4))
            else -> LazyColumn(Modifier.fillMaxSize()) {
                found.groups.forEach { group ->
                    item(key = "h-${group.kind}") {
                        MbSectionHeader(
                            text = stringResource(kindTitle(group.kind)),
                            actionLabel = if (group.hasMore) stringResource(R.string.search_all) else null,
                            onAction = if (group.hasMore) ({ onOpen(group.allTarget) }) else null,
                        )
                    }
                    if (group.items.isEmpty()) {
                        item(key = "e-${group.kind}") {
                            MbListRow(primary = stringResource(R.string.search_none_kind), showDivider = false)
                        }
                    }
                    items(group.items.size, key = { "${group.kind}-${group.items[it].id}" }) { i ->
                        val hit = group.items[i]
                        MbListRow(
                            primary = hit.nameAr ?: hit.nameLatin.orEmpty(),
                            secondary = hit.detail?.takeIf { hit.detailKind != "none" }?.let { isolate(digits.format(it)) },
                            onClick = { onOpen(hit.target) },
                        )
                    }
                }
            }
        }
    }
}
