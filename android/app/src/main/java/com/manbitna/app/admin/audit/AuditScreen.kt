package com.manbitna.app.admin.audit

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.api.AuditEvent
import com.manbitna.api.ManbitnaApi
import com.manbitna.api.ProblemException
import com.manbitna.app.R
import com.manbitna.app.ui.theme.MbTokens
import kotlinx.coroutines.launch

/** Audit trail screen with filters and cursor pagination (feature 001 T074; FR-020, FR-025). */
@Composable
fun AuditTrailScreen(
    api: ManbitnaApi,
    membershipId: String,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var actionFilter by remember { mutableStateOf("") }
    var fromFilter by remember { mutableStateOf("") }
    var toFilter by remember { mutableStateOf("") }
    var items by remember { mutableStateOf<List<AuditEvent>>(emptyList()) }
    var nextCursor by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }

    fun load(cursor: String? = null, append: Boolean = false) {
        scope.launch {
            loading = true
            error = null
            runCatching {
                api.audit(
                    membershipId = membershipId,
                    action = actionFilter.trim().ifBlank { null },
                    from = fromFilter.trim().ifBlank { null },
                    to = toFilter.trim().ifBlank { null },
                    cursor = cursor,
                )
            }
                .onSuccess { page ->
                    items = if (append) items + page.items else page.items
                    nextCursor = page.nextCursor
                }
                .onFailure { err -> error = (err as? ProblemException)?.problem?.title ?: err.message }
            loading = false
        }
    }

    LaunchedEffect(membershipId) { load() }

    LazyColumn(
        modifier = modifier
            .fillMaxSize()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        item(key = "filters") {
            Column(verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                    OutlinedTextField(
                        value = actionFilter,
                        onValueChange = { actionFilter = it },
                        label = { Text(stringResource(R.string.audit_filter_action)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(MbTokens.Space.s2)) {
                        OutlinedTextField(
                            value = fromFilter,
                            onValueChange = { fromFilter = it },
                            label = { Text(stringResource(R.string.audit_filter_from)) },
                            placeholder = { Text("YYYY-MM-DD") },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                        )
                        OutlinedTextField(
                            value = toFilter,
                            onValueChange = { toFilter = it },
                            label = { Text(stringResource(R.string.audit_filter_to)) },
                            placeholder = { Text("YYYY-MM-DD") },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
                Button(onClick = { load() }, enabled = !loading, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(R.string.action_search))
                }
            }
        }

        error?.let { msg -> item(key = "error") { Text(msg, color = MaterialTheme.colorScheme.error) } }
        if (loading && items.isEmpty()) {
            item(key = "loading") { CircularProgressIndicator() }
        }
        if (!loading && items.isEmpty()) {
            item(key = "empty") { Text(stringResource(R.string.audit_empty)) }
        }
        items(items) { ev ->
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(MbTokens.Space.s3), verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s1)) {
                    val who = when (ev.actorKind) {
                        "operator" -> stringResource(R.string.audit_actor_operator)
                        "system" -> stringResource(R.string.audit_actor_system)
                        else -> ev.actorName.orEmpty()
                    }
                    Text(text = ev.action, style = MaterialTheme.typography.titleMedium)
                    Text(text = "$who · ${ev.occurredAt}", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    ev.reason?.takeIf { it.isNotBlank() }?.let { r ->
                        Text(text = r, style = MaterialTheme.typography.bodyMedium)
                    }
                }
            }
        }
        nextCursor?.let { cursor ->
            item(key = "more") {
                OutlinedButton(
                    onClick = { load(cursor = cursor, append = true) },
                    enabled = !loading,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(stringResource(R.string.nav_more))
                }
            }
        }
    }
}
