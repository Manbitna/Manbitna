package com.manbitna.app.admin.audit

import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.api.AuditEvent
import com.manbitna.api.ManbitnaApi
import com.manbitna.app.R
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.monthStyleOf
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatMoment
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.uiLanguage
import kotlinx.coroutines.launch
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.ZoneId

/** Audit trail screen with filters and cursor pagination (feature 001 T074; FR-020, FR-025). */
@Composable
fun AuditTrailScreen(
    api: ManbitnaApi,
    membershipId: String,
    modifier: Modifier = Modifier,
    timeZone: String? = null,
    monthNames: String? = null,
    weekendDays: List<Int> = emptyList(),
) {
    val scope = rememberCoroutineScope()
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    val zone = timeZone ?: ZoneId.systemDefault().id
    var actionFilter by rememberSaveable { mutableStateOf("") }
    // The period is chosen on a calendar in the school's language and digits; none means no limit.
    var fromFilter by rememberSaveable { mutableStateOf<String?>(null) }
    var toFilter by rememberSaveable { mutableStateOf<String?>(null) }
    var items by rememberKept("audit-items") { mutableStateOf<List<AuditEvent>>(emptyList()) }
    var nextCursor by rememberKept("audit-next") { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }
    var failure by rememberKept("audit-failure") { mutableStateOf<Throwable?>(null) }
    var searchJob by remember { mutableStateOf<kotlinx.coroutines.Job?>(null) }
    val from = fromFilter?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    val to = toFilter?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    val pickerWeekend = remember(weekendDays) {
        weekendDays.mapNotNull { runCatching { DayOfWeek.of(it) }.getOrNull() }.toSet()
            .ifEmpty { setOf(DayOfWeek.FRIDAY, DayOfWeek.SATURDAY) }
    }

    fun load(cursor: String? = null, append: Boolean = false) {
        val requestedAction = actionFilter
        val requestedFrom = fromFilter
        val requestedTo = toFilter
        searchJob?.cancel()
        searchJob = scope.launch {
            loading = true
            failure = null
            runCatching {
                api.audit(
                    membershipId = membershipId,
                    action = requestedAction.trim().ifBlank { null },
                    from = requestedFrom,
                    to = requestedTo,
                    cursor = cursor,
                )
            }
                .onSuccess { page ->
                    if (requestedAction != actionFilter || requestedFrom != fromFilter || requestedTo != toFilter) return@onSuccess
                    items = if (append) items + page.items else page.items
                    nextCursor = page.nextCursor
                }
                .onFailure { err -> if (err is kotlinx.coroutines.CancellationException) throw err else if (requestedAction == actionFilter && requestedFrom == fromFilter && requestedTo == toFilter) failure = err }
            loading = false
        }
    }

    LoadEffect("audit", membershipId, actionFilter, fromFilter, toFilter, failed = { failure != null }) {
        if (actionFilter.isNotEmpty()) kotlinx.coroutines.delay(300)
        if (from == null || to == null || !to.isBefore(from)) {
            load()
            searchJob?.join()
        }
    }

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
                }
                MbDatePicker(
                    label = stringResource(R.string.audit_filter_from),
                    value = from,
                    onChange = { fromFilter = it.toString() },
                    weekendDays = pickerWeekend,
                    monthStyle = monthStyleOf(monthNames),
                )
                if (from != null) {
                    TextButton(onClick = { fromFilter = null }) { Text(stringResource(R.string.android_date_clear)) }
                }
                MbDatePicker(
                    label = stringResource(R.string.audit_filter_to),
                    value = to,
                    onChange = { toFilter = it.toString() },
                    weekendDays = pickerWeekend,
                    monthStyle = monthStyleOf(monthNames),
                    error = stringResource(R.string.android_absence_error_order).takeIf { from != null && to != null && to.isBefore(from) },
                )
                if (to != null) {
                    TextButton(onClick = { toFilter = null }) { Text(stringResource(R.string.android_date_clear)) }
                }
                Button(
                    onClick = { load() },
                    enabled = !loading && !(from != null && to != null && to.isBefore(from)),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(stringResource(R.string.action_search))
                }
            }
        }

        failure?.let { err -> item(key = "error") { Text(failureText(err), color = MaterialTheme.colorScheme.error) } }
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
                    Text(text = auditActionLabel(ev.action), style = MaterialTheme.typography.titleMedium)
                    Text(
                        text = "$who · ${formatMoment(ev.occurredAt, zone, language, monthNames, digits)}",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    ev.reason?.takeIf { it.isNotBlank() }?.let { r ->
                        Text(text = r, style = MaterialTheme.typography.bodyMedium)
                    }
                }
            }
        }
        nextCursor?.let { cursor ->
            item(key = "more") {
                MbButton(
                    stringResource(R.string.nav_more),
                    onClick = { load(cursor = cursor, append = true) },
                    enabled = !loading,
                    modifier = Modifier.fillMaxWidth(),
                    variant = MbButtonVariant.Secondary,
                )
            }
        }
    }
}

/**
 * An audit action in words: `membership.ended` reads as its Fluent label. An action this version
 * has no label for (a later feature's) is shown as the school wrote it, like the web page does.
 */
@Composable
private fun auditActionLabel(action: String): String {
    val context = LocalContext.current
    val id = remember(action) {
        context.resources.getIdentifier("audit_action_" + action.replace('.', '_').replace('-', '_'), "string", context.packageName)
    }
    return if (id != 0) stringResource(id) else action
}
