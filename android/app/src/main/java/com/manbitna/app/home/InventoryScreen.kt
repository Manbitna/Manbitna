package com.manbitna.app.home

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.manbitna.app.R
import com.manbitna.app.api.InventoryApi
import com.manbitna.app.api.InventoryFields
import com.manbitna.app.api.InventoryItem
import com.manbitna.app.api.InventoryOptions
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

private sealed interface InventoryMode {
    data object List : InventoryMode
    data object Add : InventoryMode
    data class Item(val id: String) : InventoryMode
    data class Edit(val id: String) : InventoryMode
}

/**
 * The school inventory (021 FR-010 to FR-012, 022 FR-008): the numbered list, add 1 to 50 identical items,
 * one item with its history, change or move it, retire or restore it with a reason. One page of the app; the
 * list, the form and the item are states of it, and Back steps out of them before it leaves the page.
 */
@Composable
internal fun InventoryScreen(api: InventoryApi, modifier: Modifier = Modifier) {
    var mode by remember { mutableStateOf<InventoryMode>(InventoryMode.List) }
    var version by rememberKept("inventory-version") { mutableIntStateOf(0) }
    var notice by remember { mutableStateOf<Int?>(null) }
    BackHandler(mode != InventoryMode.List) {
        mode = when (val m = mode) {
            is InventoryMode.Edit -> InventoryMode.Item(m.id)
            else -> InventoryMode.List
        }
    }
    Column(modifier.fillMaxSize()) {
        notice?.let { MbBanner(MbBannerKind.Success, stringResource(it), Modifier.padding(LocalMbSpacing.current.s4), onClose = { notice = null }) }
        when (val m = mode) {
            InventoryMode.List -> InventoryList(api, version, onAdd = { mode = InventoryMode.Add }, onOpen = { mode = InventoryMode.Item(it) })
            InventoryMode.Add -> Loaded("options", { api.options() }) { options, _ ->
                NoPull()
                InventoryForm(options, null, onSubmit = { api.add(it) }) {
                    version++; notice = R.string.inventory_notice_added; mode = InventoryMode.List
                }
            }
            is InventoryMode.Item -> InventoryItemView(api, m.id, version, onEdit = { mode = InventoryMode.Edit(m.id) }) { msg ->
                version++; notice = msg
            }
            is InventoryMode.Edit -> Loaded(m.id to "edit", { api.options() to api.detail(m.id).item }) { (options, item), _ ->
                NoPull()
                InventoryForm(options, item, onSubmit = { api.update(m.id, it) }) {
                    version++; notice = R.string.inventory_notice_saved; mode = InventoryMode.Item(m.id)
                }
            }
        }
    }
}

@Composable
private fun conditionLabel(condition: String): String =
    stringResource(if (condition == "repair") R.string.inventory_condition_repair else R.string.inventory_condition_good)

@Composable
private fun InventoryList(api: InventoryApi, version: Int, onAdd: () -> Unit, onOpen: (String) -> Unit) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    var retired by rememberSaveable { mutableStateOf(false) }
    var numberText by rememberSaveable { mutableStateOf("") }
    val rows = rememberKept("inventory-rows") { androidx.compose.runtime.mutableStateListOf<InventoryItem>() }
    var total by rememberKept("inventory-total") { mutableIntStateOf(0) }
    var next by rememberKept("inventory-next") { mutableStateOf<String?>(null) }
    var failure by rememberKept("inventory-failure") { mutableStateOf<Throwable?>(null) }
    var loaded by rememberKept("inventory-loaded") { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val number = numberText.trim().toIntOrNull()

    LoadEffect("inventory", retired, number, version, failed = { failure != null }) {
        loaded = false
        failure = null
        try {
            val page = api.list(retired, number, null)
            rows.clear(); rows.addAll(page.items); total = page.total; next = page.nextCursor
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            failure = e
        }
        loaded = true
    }
    InventoryListView(
        rows, total, loaded, failure, retired, { retired = it }, numberText, { numberText = it }, next != null, onAdd, onOpen,
        onMore = {
            scope.launch {
                try {
                    val page = api.list(retired, number, next)
                    rows.addAll(page.items.filter { n -> rows.none { it.id == n.id } }); next = page.nextCursor
                } catch (c: CancellationException) {
                    throw c
                } catch (e: Exception) {
                    failure = e
                }
            }
        },
    )
}

/** The list with its filters; apart from the load so a snapshot can draw it from fixed data. */
@Composable
internal fun InventoryListView(
    rows: List<InventoryItem>, total: Int, loaded: Boolean, failure: Throwable?,
    retired: Boolean, onRetired: (Boolean) -> Unit, numberText: String, onNumber: (String) -> Unit,
    hasMore: Boolean, onAdd: () -> Unit, onOpen: (String) -> Unit, onMore: () -> Unit,
) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    LazyColumn(Modifier.fillMaxSize()) {
        item(key = "top") {
            Column(Modifier.padding(horizontal = space.s4, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                MbButton(stringResource(R.string.inventory_add), onAdd, Modifier.fillMaxWidth())
                MbSegmented(
                    options = listOf(MbOption("in", stringResource(R.string.inventory_state_service)), MbOption("out", stringResource(R.string.inventory_state_retired))),
                    selectedId = if (retired) "out" else "in", onSelect = { onRetired(it == "out") },
                )
                MbTextField(numberText, { onNumber(it.filter(Char::isDigit).take(6)) }, stringResource(R.string.inventory_number), kind = MbFieldKind.Number)
                if (loaded && failure == null) BasicText(digits.format(stringResource(R.string.inventory_count, total)), style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2))
            }
        }
        failure?.let { item(key = "failure") { MbBanner(MbBannerKind.Error, failureText(it), Modifier.padding(space.s4)) } }
        if (loaded && failure == null && rows.isEmpty()) item(key = "empty") { MbEmptyState(stringResource(R.string.inventory_empty), Modifier.padding(space.s4)) }
        items(rows, key = { it.id }) { item ->
            MbListRow(
                primary = "${isolate(digits.format(item.number))} · ${item.type}",
                secondary = listOfNotNull(item.roomName ?: stringResource(R.string.inventory_no_room), item.note).joinToString(" · "),
                trailing = {
                    if (item.condition == "repair") MbStatusChip(MbStatusKind.Late, conditionLabel(item.condition))
                },
                onClick = { onOpen(item.id) },
            )
        }
        if (hasMore) {
            item(key = "more") {
                MbButton(stringResource(R.string.tuition_next_page), onMore, Modifier.padding(space.s4), variant = MbButtonVariant.Secondary)
            }
        }
    }
}

@Composable
private fun InventoryItemView(api: InventoryApi, id: String, version: Int, onEdit: () -> Unit, onChanged: (Int) -> Unit) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    var local by remember { mutableIntStateOf(0) }
    Loaded(Triple(id, version, local), { api.detail(id) }) { detail, _ ->
        InventoryItemBody(api, id, detail, onEdit, onChanged) { local++ }
    }
}

/** One item with its history and the retire or restore action; apart from the load so a snapshot can draw it. */
@Composable
internal fun InventoryItemBody(
    api: InventoryApi, id: String, detail: com.manbitna.app.api.InventoryDetail,
    onEdit: () -> Unit, onChanged: (Int) -> Unit, onReload: () -> Unit,
) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    run {
        val item = detail.item
        var reason by rememberSaveable { mutableStateOf("") }
        var failure by remember { mutableStateOf<Throwable?>(null) }
        var saving by remember { mutableStateOf(false) }
        val scope = rememberCoroutineScope()
        LazyColumn(Modifier.fillMaxSize(), contentPadding = androidx.compose.foundation.layout.PaddingValues(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            item {
                Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                    BasicText("${isolate(digits.format(item.number))} · ${item.type}", Modifier.semantics { heading() }, style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg))
                    BasicText(item.roomName ?: stringResource(R.string.inventory_no_room), style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2))
                    BasicText(conditionLabel(item.condition), style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg2))
                    item.note?.let { BasicText(it, style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg)) }
                    if (item.retired) MbStatusChip(MbStatusKind.Neutral, stringResource(R.string.inventory_retired_note))
                }
            }
            if (!item.retired) item { MbButton(stringResource(R.string.action_edit), onEdit, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary) }
            item {
                Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    if (!item.retired) BasicText(stringResource(R.string.inventory_retire_effect), style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2))
                    MbTextField(reason, { reason = it.take(200) }, stringResource(R.string.inventory_reason))
                    failure?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
                    MbButton(
                        text = stringResource(if (item.retired) R.string.inventory_restore else R.string.inventory_retire),
                        onClick = {
                            saving = true; failure = null
                            scope.launch {
                                try {
                                    if (item.retired) api.restore(id, reason.trim()) else api.retire(id, reason.trim())
                                    onChanged(if (item.retired) R.string.inventory_notice_restored else R.string.inventory_notice_retired)
                                    onReload()
                                } catch (c: CancellationException) {
                                    throw c
                                } catch (e: Exception) {
                                    failure = e
                                }
                                saving = false
                            }
                        },
                        variant = if (item.retired) MbButtonVariant.Secondary else MbButtonVariant.Danger,
                        enabled = reason.trim().length >= 3 && !saving, loading = saving, modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
            item { MbSectionHeader(stringResource(R.string.inventory_history)) }
            items(detail.history.size, key = { "h$it" }) { i ->
                val h = detail.history[i]
                MbListRow(
                    primary = h.changes.joinToString(" · ") { c -> "${c.field}: ${c.from.orEmpty()} → ${c.to.orEmpty()}".trim() }.ifEmpty { h.action },
                    secondary = listOfNotNull(h.at.take(10), h.actorName, h.reason).joinToString(" · "),
                )
            }
        }
    }
}

/** The add form (item null) and the change form, with the server's per-field messages shown under each field. */
@Composable
internal fun InventoryForm(options: InventoryOptions, item: InventoryItem?, onSubmit: suspend (InventoryFields) -> Any, onDone: () -> Unit) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    var number by rememberSaveable { mutableStateOf(item?.number?.toString().orEmpty()) }
    var quantity by rememberSaveable { mutableStateOf("1") }
    var type by rememberSaveable { mutableStateOf(item?.type.orEmpty()) }
    var roomId by rememberSaveable { mutableStateOf(item?.roomId) }
    var condition by rememberSaveable { mutableStateOf(item?.condition ?: "good") }
    var note by rememberSaveable { mutableStateOf(item?.note.orEmpty()) }
    var errors by remember { mutableStateOf<Map<String, String>>(emptyMap()) }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    var saving by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val noRoom = stringResource(R.string.inventory_no_room)
    LazyColumn(Modifier.fillMaxSize(), contentPadding = androidx.compose.foundation.layout.PaddingValues(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        item {
            MbTextField(
                number, { number = it.filter(Char::isDigit).take(6) }, stringResource(R.string.inventory_number), kind = MbFieldKind.Number,
                help = if (item == null) stringResource(R.string.inventory_number_help, isolate(digits.format(options.nextNumber))) else null,
                error = errors["number"], required = item != null,
            )
        }
        if (item == null) item {
            MbTextField(
                quantity, { quantity = it.filter(Char::isDigit).take(2) }, stringResource(R.string.inventory_quantity), kind = MbFieldKind.Number,
                help = stringResource(R.string.inventory_quantity_help, digits.format(1), digits.format(50)), error = errors["quantity"],
            )
        }
        item { MbTextField(type, { type = it.take(60) }, stringResource(R.string.inventory_type), error = errors["type"], required = true) }
        item {
            MbSelect(
                options = listOf(MbOption("", noRoom)) + options.rooms.map { MbOption(it.id, listOfNotNull(it.name, it.campus).joinToString(" · ")) },
                selectedId = roomId ?: "", onSelect = { roomId = it.ifEmpty { null } }, label = stringResource(R.string.inventory_room), error = errors["room"],
            )
        }
        item {
            MbSegmented(
                options = listOf(MbOption("good", stringResource(R.string.inventory_condition_good)), MbOption("repair", stringResource(R.string.inventory_condition_repair))),
                selectedId = condition, onSelect = { condition = it },
            )
        }
        item { MbTextField(note, { note = it.take(200) }, stringResource(R.string.inventory_note), error = errors["note"]) }
        failure?.let { item { MbBanner(MbBannerKind.Error, failureText(it)) } }
        item {
            MbButton(
                text = stringResource(R.string.inventory_save),
                onClick = {
                    saving = true; failure = null; errors = emptyMap()
                    scope.launch {
                        try {
                            onSubmit(InventoryFields(number.toIntOrNull(), type.trim(), roomId, condition, note.trim().ifEmpty { null }, quantity.toIntOrNull() ?: 1))
                            onDone()
                        } catch (c: CancellationException) {
                            throw c
                        } catch (e: ProblemException) {
                            if (e.problem.errors.isNotEmpty()) errors = e.problem.errors else failure = e
                        } catch (e: Exception) {
                            failure = e
                        }
                        saving = false
                    }
                },
                enabled = type.isNotBlank() && !saving, loading = saving, modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
