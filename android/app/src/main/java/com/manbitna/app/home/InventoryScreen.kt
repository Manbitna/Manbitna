package com.manbitna.app.home

import androidx.activity.compose.BackHandler
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.manbitna.app.R
import com.manbitna.app.api.InventoryApi
import com.manbitna.app.api.InventoryBulk
import com.manbitna.app.api.InventoryFields
import com.manbitna.app.api.InventoryItem
import com.manbitna.app.api.InventoryOptions
import com.manbitna.app.api.InventoryRoom
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.LocalInviter
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataFilter
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbViewTab
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.MbButtonRow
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
internal fun InventoryScreen(
    api: InventoryApi,
    modifier: Modifier = Modifier,
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray = { _, _ -> ByteArray(0) }, // 046
) {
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
            InventoryMode.List -> InventoryList(
                api, version, print, onAdd = { mode = InventoryMode.Add }, onOpen = { mode = InventoryMode.Item(it) },
                onEdit = { mode = InventoryMode.Edit(it) },
            )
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

/** The numbered list on the data view (046): the states as views, a number search, room and type filters. */
@Composable
private fun InventoryList(
    api: InventoryApi,
    version: Int,
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray,
    onAdd: () -> Unit,
    onOpen: (String) -> Unit,
    onEdit: (String) -> Unit,
) {
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val data = rememberKept("inventory-data", api) { DataList(api::browse) }
    var options by rememberKept("inventory-options", api) { mutableStateOf<InventoryOptions?>(null) }
    LaunchedEffect(version) {
        options = try {
            api.options()
        } catch (c: CancellationException) {
            throw c
        } catch (_: Exception) {
            options
        }
        if (version > 0) data.load()
    }
    val noRoom = stringResource(R.string.inventory_no_room)
    val repair = stringResource(R.string.inventory_condition_repair)
    val editLabel = stringResource(R.string.inventory_action_edit)
    var changing by remember { mutableStateOf<InventoryChangeKind?>(null) }
    val inviter = LocalInviter.current
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    // Retired items are left as they are, so their own view offers nothing (021 FR-013).
    val bulk = if (data.state.view == "retired") emptyList() else InventoryChangeKind.entries.map { kind ->
        MbDataAction(stringResource(kind.label), kind.icon, danger = kind == InventoryChangeKind.Retire) { changing = kind }
    }
    val retireLabel = stringResource(R.string.inventory_retire)
    val rows = data.page.items.map { item: InventoryItem ->
        MbDataRow(
            id = item.id,
            title = "${isolate(digits.format(item.number.toString()))} · ${item.type}",
            second = listOfNotNull(item.roomName ?: noRoom, item.note).joinToString(" · "),
            chip = if (item.condition == "repair") MbDataChip(MbStatusKind.Late, repair) else null,
            menu = listOfNotNull(
                MbDataAction(editLabel, R.drawable.ic_pencil) { if (item.retired) onOpen(item.id) else onEdit(item.id) },
                // Retiring asks for a reason, on the item's page.
                if (item.retired) null else MbDataAction(retireLabel, R.drawable.ic_circle_minus, danger = true) { onOpen(item.id) },
            ),
        )
    }
    val views = data.page.views.map { (key, count) ->
        val label = when (key) {
            "good" -> R.string.inventory_condition_good
            "repair" -> R.string.inventory_condition_repair
            "retired" -> R.string.inventory_state_retired
            else -> R.string.inventory_state_service
        }
        MbViewTab(key, stringResource(label), count)
    }
    val filters = options?.let { offered ->
        listOf(
            MbDataFilter(
                "room", stringResource(R.string.inventory_room),
                listOf(MbOption("none", noRoom)) + offered.rooms.map { MbOption(it.id, listOfNotNull(it.name, it.campus).joinToString(" · ")) },
            ),
            MbDataFilter("type", stringResource(R.string.inventory_type), offered.types.map { MbOption(it, it) }),
        )
    }.orEmpty()
    Column(Modifier.fillMaxSize()) {
        MbButton(stringResource(R.string.inventory_add), onAdd, Modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s2))
        DataListView(
            name = "inventory-list",
            list = data,
            rows = rows,
            printTitle = stringResource(R.string.inventory_title),
            emptyText = stringResource(R.string.inventory_empty),
            print = { print("inventory/print", it) },
            modifier = Modifier.weight(1f),
            views = views,
            searchLabel = stringResource(R.string.inventory_number),
            filters = filters,
            onOpen = { onOpen(it.id) },
            bulk = bulk,
        )
    }
    changing?.let { kind ->
        InventoryBulkSheet(kind, options?.rooms.orEmpty(), onDismiss = { changing = null }) { change ->
            val changed = api.changeMany(change, data.state.printBody())
            changing = null
            data.state = data.state.leaveSelection()
            inviter?.say(context.getString(R.string.inventory_notice_changed, digits.format(changed)))
            scope.launch { data.load() }
        }
    }
}

internal enum class InventoryChangeKind(@StringRes val label: Int, @DrawableRes val icon: Int) {
    Move(R.string.inventory_bulk_move, R.drawable.ic_arrow_right),
    Condition(R.string.inventory_bulk_condition, R.drawable.ic_pencil),
    Retire(R.string.inventory_bulk_retire, R.drawable.ic_circle_minus),
}

/** The one question a change of the selection asks: which room, which condition, or why (021 FR-013). */
@Composable
internal fun InventoryBulkSheet(
    kind: InventoryChangeKind,
    rooms: List<InventoryRoom>,
    onDismiss: () -> Unit,
    change: suspend (InventoryBulk) -> Unit,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var roomId by rememberSaveable { mutableStateOf("") }
    var condition by rememberSaveable { mutableStateOf("good") }
    var reason by rememberSaveable { mutableStateOf("") }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    var saving by remember { mutableStateOf(false) }
    MbBottomSheet(onDismiss = onDismiss, title = stringResource(kind.label)) {
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            when (kind) {
                InventoryChangeKind.Move -> MbSelect(
                    options = listOf(MbOption("", stringResource(R.string.inventory_no_room))) +
                        rooms.map { MbOption(it.id, listOfNotNull(it.name, it.campus).joinToString(" · ")) },
                    selectedId = roomId, onSelect = { roomId = it }, label = stringResource(R.string.inventory_room),
                )
                InventoryChangeKind.Condition -> MbSegmented(
                    options = listOf(MbOption("good", stringResource(R.string.inventory_condition_good)), MbOption("repair", stringResource(R.string.inventory_condition_repair))),
                    selectedId = condition, onSelect = { condition = it },
                )
                InventoryChangeKind.Retire -> MbTextField(reason, { reason = it.take(200) }, stringResource(R.string.inventory_reason), required = true)
            }
            failure?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
            MbButton(
                stringResource(kind.label),
                {
                    scope.launch {
                        saving = true
                        failure = null
                        try {
                            change(
                                when (kind) {
                                    InventoryChangeKind.Move -> InventoryBulk.Move(roomId.ifEmpty { null })
                                    InventoryChangeKind.Condition -> InventoryBulk.Condition(condition)
                                    InventoryChangeKind.Retire -> InventoryBulk.Retire(reason.trim())
                                },
                            )
                        } catch (cancelled: CancellationException) {
                            throw cancelled
                        } catch (error: Exception) {
                            failure = error
                        } finally {
                            saving = false
                        }
                    }
                },
                Modifier.fillMaxWidth(), if (kind == InventoryChangeKind.Retire) MbButtonVariant.Danger else MbButtonVariant.Primary,
                loading = saving, enabled = !saving && (kind != InventoryChangeKind.Retire || reason.trim().length >= 3),
            )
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
            item {
                Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    if (!item.retired) BasicText(stringResource(R.string.inventory_retire_effect), style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2))
                    MbTextField(reason, { reason = it.take(200) }, stringResource(R.string.inventory_reason))
                    failure?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
                    MbButtonRow { button ->
                        if (!item.retired) {
                            MbButton(stringResource(R.string.action_edit), onEdit, button, variant = MbButtonVariant.Secondary, enabled = !saving)
                        }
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
                            enabled = reason.trim().length >= 3 && !saving, loading = saving, modifier = button,
                        )
                    }
                }
            }
            item { MbSectionHeader(stringResource(R.string.inventory_history), horizontalPadding = 0.dp) }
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
