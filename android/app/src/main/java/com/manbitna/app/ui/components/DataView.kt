package com.manbitna.app.ui.components

import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.geometry.Rect
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.activity.compose.BackHandler
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens
import java.io.Serializable
import java.time.LocalDate
import kotlinx.coroutines.launch

// 046: the one data view of every list. It draws; the screen loads, filters and prints.

/**
 * What one list is showing. Serializable so `rememberSaveable` keeps it across rotation and a visit
 * to a record; nothing is stored between launches. [all] means every result, loaded or not.
 */
data class MbDataViewState(
    val view: String? = null,
    val q: String = "",
    val filters: Map<String, String> = emptyMap(),
    val sort: String? = null,
    val ids: Set<String> = emptySet(),
    val all: Boolean = false,
    val selecting: Boolean = false,
    /** The title typed for one printout (056 FR-019); only the state handed to `onPrint` carries it. */
    val title: String = "",
    /** The extra columns a printout adds (056 FR-016); only the state handed to `onPrint` carries them. */
    val columns: List<String> = emptyList(),
) : Serializable {
    /** A new view, search or filter clears the selection (FR-022); the same value changes nothing. */
    fun withView(key: String?) = if (key == view) this else leaveSelection().copy(view = key)

    fun withQuery(text: String) = if (text == q) this else leaveSelection().copy(q = text)

    fun withFilters(next: Map<String, String>, order: String? = sort): MbDataViewState {
        val used = next.filterValues { it.isNotEmpty() }
        return (if (used == filters) this else leaveSelection()).copy(filters = used, sort = order)
    }

    fun without(name: String) = withFilters(filters - name)

    /** Search and filters off; the view and the order stay. */
    fun cleared() = withQuery("").withFilters(emptyMap())

    val narrowed get() = q.isNotEmpty() || filters.isNotEmpty()

    fun startSelecting(id: String? = null) = copy(selecting = true, ids = if (id == null) ids else ids + id)

    /** Unticking a row of "every result" keeps the other [loaded] rows: the API cannot exclude ids. */
    fun toggle(id: String, loaded: List<String>) = when {
        all -> copy(all = false, ids = loaded.toSet() - id, selecting = true)
        id in ids -> copy(ids = ids - id)
        else -> copy(ids = ids + id, selecting = true)
    }

    fun selectAll() = copy(all = true, ids = emptySet(), selecting = true)

    fun leaveSelection() = copy(ids = emptySet(), all = false, selecting = false)

    fun isSelected(id: String) = all || id in ids

    fun selectedCount(total: Int) = if (all) total else ids.size
}

/** A row button or ⋯ item. [done] shows that the row button did its job. */
data class MbDataAction(
    val label: String,
    @DrawableRes val icon: Int,
    val danger: Boolean = false,
    val done: Boolean = false,
    /** False keeps a bulk action in its place, greyed out. */
    val enabled: Boolean = true,
    val onClick: () -> Unit,
)

data class MbDataChip(val kind: MbStatusKind, val label: String)

data class MbDataRow(
    val id: String,
    val title: String,
    /** The second line; wrap phone numbers, ids and times in [mbLtr]. */
    val second: String = "",
    /** As `moneyText` gives it: already isolated, so it is not wrapped again. */
    val amount: String? = null,
    val amountDanger: Boolean = false,
    val chip: MbDataChip? = null,
    /** The column that carries [chip]: the chip goes when a person hides that column. */
    val chipColumn: String? = null,
    val button: MbDataAction? = null,
    val menu: List<MbDataAction> = emptyList(),
    /** The two answers of a row that waits for one, under its text: the usual one first. */
    val answers: List<MbDataAction> = emptyList(),
    /** Day heading of day lists; a heading is drawn where it changes. */
    val day: String? = null,
    /** 056: the parts of the second line a person can choose, by field key. */
    val details: Map<String, String> = emptyMap(),
)

/** An empty [key] is the default view wherever it stands; [count] is null when nobody counted it. */
data class MbViewTab(val key: String, val label: String, val count: Int?)

/** A filter of the sheet: a choice, or an ISO date when [date]. */
data class MbDataFilter(
    val name: String,
    val label: String,
    val choices: List<MbOption> = emptyList(),
    val date: Boolean = false,
    /** What the empty choice says when it does not mean everything. */
    val any: String? = null,
)

enum class MbDataPhase { Ready, Loading, Failed }

/** Keeps a phone number, id or time left to right inside Arabic text. */
fun mbLtr(text: String) = "\u2066$text\u2069"

/**
 * Views, bar, chips, rows, footer, selection bar and the empty, loading and failed states of a list.
 * It scrolls by itself. [total] counts every result of [state]; [rows] are those loaded.
 * [onPrint] gets the state to print (ids, or all, or neither, and a typed title); [printTitle] is the usual
 * title it offers to change. [views] start with the default.
 */
@Composable
fun MbDataView(
    state: MbDataViewState,
    onStateChange: (MbDataViewState) -> Unit,
    rows: List<MbDataRow>,
    total: Int,
    emptyText: String,
    printTitle: String,
    onPrint: (MbDataViewState) -> Unit,
    modifier: Modifier = Modifier,
    views: List<MbViewTab> = emptyList(),
    /** Null on lists without search. */
    searchLabel: String? = null,
    filters: List<MbDataFilter> = emptyList(),
    /** Orders offered in the filter sheet besides the usual one; the id is the `sort` value. */
    sorts: List<MbOption> = emptyList(),
    phase: MbDataPhase = MbDataPhase.Ready,
    onRetry: () -> Unit = {},
    loadingMore: Boolean = false,
    onLoadMore: () -> Unit = {},
    /** Null when rows do not open. */
    onOpen: ((MbDataRow) -> Unit)? = null,
    bulk: List<MbDataAction> = emptyList(),
    /** Results the sheet's pending choice would give; null hides the number. */
    /** [total] is a lower bound: the footer marks it with «+». */
    cut: Boolean = false,
    draftCount: Int? = null,
    onDraftChange: (MbDataViewState) -> Unit = {},
    /** Scrolls above the card: a money total line. */
    header: (@Composable () -> Unit)? = null,
    /** The one line of totals of a money list, above the footer (046 FR-003). */
    totals: String? = null,
    /** 056: the details a person can choose; empty leaves the list without a picker. */
    fields: List<MbColumn> = emptyList(),
    /** Which list the choice is kept for. */
    choiceList: String = "",
    /** The way out of an empty list: adding what it lacks (008 FR-012). */
    emptyAction: MbDataAction? = null,
) {
    val space = LocalMbSpacing.current
    val (choice, saveChoice) = rememberColumnChoice(choiceList)
    var choosing by rememberSaveable { mutableStateOf(false) }
    val shownRows = if (fields.isEmpty()) rows else rows.map { row ->
        val hidden = fields.any { it.key == row.chipColumn && !it.shown(choice) }
        row.copy(second = if (choice.isEmpty()) row.second else row.joined(fields, choice), chip = row.chip.takeUnless { hidden })
    }
    // What the printout adds, and `-key` for each recommended detail a person took off (056 FR-016).
    val added = fields.filter { it.kind == MbColumnKind.Additional && it.shown(choice) }.map { it.key } +
        fields.filter { it.kind == MbColumnKind.Recommended && !it.shown(choice) }.map { "-${it.key}" }
    var menuFor by rememberSaveable { mutableStateOf<String?>(null) }
    var sheetOpen by rememberSaveable { mutableStateOf(false) }
    // The title being typed before a print; null when nothing is asked.
    var naming by rememberSaveable { mutableStateOf<String?>(null) }
    val askTitle = { naming = printTitle }
    var barHeight by rememberSaveable { mutableStateOf(0) }
    BackHandler(enabled = state.selecting) { onStateChange(state.leaveSelection()) }
    val loaded = shownRows.map { it.id }

    // Rows sit on the card's ground with inset separators, as in MbListCard.
    CompositionLocalProvider(LocalMbInCard provides true) { // The card keeps off whatever sits above and below it (046 FR-001).
    LazyColumn(modifier.fillMaxWidth().padding(horizontal = space.s3), contentPadding = PaddingValues(vertical = space.s3)) {
        if (header != null) item("header") { header() }
        item("top") {
            Column(Modifier.cardSlice(top = true, bottom = false)) {
                if (views.isNotEmpty()) {
                    val home = (views.firstOrNull { it.key.isEmpty() } ?: views.first()).key
                    MbViewTabs(views, state.view ?: home) { key -> onStateChange(state.withView(key.takeIf { it != home })) }
                }
                // The two bars trade places at one height and the chips stay, so that no row moves under the finger.
                if (state.selecting) {
                    SelectionBar(state, total, bulk, onStateChange, askTitle, Modifier.heightIn(min = maxOf(64.dp, with(LocalDensity.current) { barHeight.toDp() })))
                } else {
                    Box(Modifier.onSizeChanged { barHeight = it.height }) {
                        DataBar(
                            state, onStateChange, searchLabel, filters.isNotEmpty() || sorts.isNotEmpty(), askTitle,
                            onColumns = if (fields.isEmpty()) null else ({ choosing = true }), chose = choice.isNotEmpty(),
                        ) { sheetOpen = true }
                    }
                }
                FilterChips(state, filters, onStateChange)
            }
        }
        when {
            phase == MbDataPhase.Loading -> item("loading") {
                Box(Modifier.cardSlice(top = false, bottom = true).padding(space.s4)) { MbSkeleton(rows = 5) }
            }
            phase == MbDataPhase.Failed -> item("failed") {
                StateBlock(stringResource(R.string.mobile_data_view_failed), R.drawable.ic_circle_alert, null) {
                    MbButton(stringResource(R.string.sync_retry), onRetry, variant = MbButtonVariant.Secondary, icon = R.drawable.ic_refresh_cw)
                }
            }
            rows.isEmpty() && state.narrowed -> item("none") {
                StateBlock(
                    stringResource(R.string.mobile_data_view_none), R.drawable.ic_search,
                    stringResource(R.string.mobile_data_view_none_hint),
                ) {
                    MbButton(
                        stringResource(R.string.audit_filter_clear), { onStateChange(state.cleared()) },
                        variant = MbButtonVariant.Secondary, icon = R.drawable.ic_x,
                    )
                }
            }
            rows.isEmpty() -> item("empty") {
                StateBlock(emptyText, null, null) {
                    emptyAction?.let { MbButton(it.label, it.onClick, variant = MbButtonVariant.Secondary, icon = it.icon) }
                }
            }
            else -> {
                var day: String? = null
                val entries = shownRows.map { row -> row to row.day.takeIf { it != day }.also { day = row.day } }
                items(entries, key = { it.first.id }) { (row, heading) ->
                    Column(Modifier.cardSlice(top = false, bottom = false)) {
                        if (heading != null) DayHeading(heading)
                        DataRow(
                            row = row,
                            selecting = state.selecting,
                            selected = state.isSelected(row.id),
                            onOpen = onOpen?.let { open -> { open(row) } },
                            onToggle = { onStateChange(state.toggle(row.id, loaded)) },
                            onSelect = { onStateChange(state.startSelecting(row.id)) },
                            onMenu = { menuFor = row.id },
                        )
                    }
                }
                if (totals != null) item("totals") {
                    val spacing = LocalMbSpacing.current
                    Box(Modifier.cardSlice(top = false, bottom = false).padding(horizontal = spacing.s4, vertical = spacing.s2)) {
                        BasicText(totals, style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg, fontFeatureSettings = "tnum"))
                    }
                }
                item("footer") { MbDataFooter(rows.size, total, loadingMore, onLoadMore, cut = cut) }
            }
        }
    } }

    if (choosing) {
        MbColumnsSheet(fields, choice, rows.firstOrNull(), onSave = { saveChoice(it); choosing = false }, onDismiss = { choosing = false })
    }
    naming?.let { typed ->
        val print = {
            naming = null
            onPrint(state.copy(title = typed.trim().takeIf { it != printTitle }.orEmpty(), columns = added))
        }
        MbBottomSheet(onDismiss = { naming = null }, title = stringResource(R.string.progress_print_action)) {
            Column(Modifier.padding(horizontal = space.s4, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                MbTextField(
                    value = typed,
                    onValueChange = { naming = it.take(120) },
                    label = stringResource(R.string.dv_print_title),
                    imeAction = ImeAction.Done,
                    keyboardActions = KeyboardActions(onDone = { print() }),
                )
                MbSheetButtons(stringResource(R.string.progress_print_action), print, { naming = null })
            }
        }
    }
    shownRows.firstOrNull { it.id == menuFor }?.let { row ->
        MbBottomSheet(onDismiss = { menuFor = null }, title = row.title) { MbRowMenu(row) { menuFor = null } }
    }
    if (sheetOpen) {
        MbFilterSheet(
            state = state,
            filters = filters,
            sorts = sorts,
            resultCount = draftCount,
            onDraftChange = onDraftChange,
            onApply = { sheetOpen = false; onStateChange(it) },
            onDismiss = { sheetOpen = false },
        )
    }
}

/** The card of 046, drawn slice by slice so that rows stay lazy. */
@Composable
private fun Modifier.cardSlice(top: Boolean, bottom: Boolean): Modifier {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val radius = space.radiusCard
    val shape = RoundedCornerShape(
        topStart = if (top) radius else 0.dp, topEnd = if (top) radius else 0.dp,
        bottomStart = if (bottom) radius else 0.dp, bottomEnd = if (bottom) radius else 0.dp,
    )
    return fillMaxWidth().clip(shape).background(colors.raised).drawWithContent {
        drawContent()
        val line = space.hair.toPx()
        val r = radius.toPx()
        val over = r + line
        clipRect {
            drawRoundRect(
                color = colors.line,
                topLeft = Offset(line / 2, if (top) line / 2 else -over),
                size = Size(size.width - line, size.height + (if (top) -line / 2 else over) + (if (bottom) -line / 2 else over)),
                cornerRadius = CornerRadius(r),
                style = Stroke(line),
            )
        }
    }
}

/** The views, with a fade and a chevron on each side that has more (FR-004). */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun MbViewTabs(views: List<MbViewTab>, selected: String, onSelect: (String) -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val scroll = rememberScrollState()
    val scope = rememberCoroutineScope()
    val label = stringResource(R.string.mobile_data_view_views)
    var width by remember { mutableStateOf(0) }
    Box(Modifier.fillMaxWidth().padding(top = space.s2).semantics { contentDescription = label }) {
        Row(
            Modifier
                .fillMaxWidth()
                .onSizeChanged { width = it.width }
                .horizontalScroll(scroll)
                .padding(horizontal = space.s3),
            horizontalArrangement = Arrangement.spacedBy(space.s1),
        ) {
            views.forEach { view ->
                val on = view.key == selected
                // A view chosen from another page may start off screen.
                val shown = remember { BringIntoViewRequester() }
                var size by remember { mutableStateOf(IntSize.Zero) }
                // Clear of the fade and its chevron, which would cover the count.
                val edge = with(LocalDensity.current) { 48.dp.toPx() }
                LaunchedEffect(on, size) { if (on) shown.bringIntoView(Rect(-edge, 0f, size.width + edge, size.height.toFloat())) }
                val ink = if (on) colors.mainText else colors.fg2
                Row(
                    Modifier
                        .bringIntoViewRequester(shown)
                        .onSizeChanged { size = it }
                        .defaultMinSize(minHeight = space.touchTarget)
                        .clip(RoundedCornerShape(space.radiusControl))
                        .background(if (on) colors.mainTint else Color.Transparent)
                        .clickable(role = Role.Tab) { onSelect(view.key) }
                        .semantics { this.selected = on }
                        .padding(horizontal = space.s3),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    BasicText(view.label, style = type.bodyStrong.copy(color = ink))
                    view.count?.let { BasicText(digits.format(it), style = type.small.copy(color = ink, fontFeatureSettings = "tnum")) }
                }
            }
        }
        // ic_chevron_left and ic_chevron_right mirror themselves right to left.
        if (scroll.canScrollBackward) MoreViews(true, R.drawable.ic_chevron_left) { scope.launch { scroll.animateScrollBy(-width * 0.6f) } }
        if (scroll.canScrollForward) MoreViews(false, R.drawable.ic_chevron_right) { scope.launch { scroll.animateScrollBy(width * 0.6f) } }
    }
}

/** Hidden from TalkBack, which scrolls the row by itself. */
@Composable
private fun BoxScope.MoreViews(atStart: Boolean, @DrawableRes icon: Int, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val fromLeft = atStart == (LocalLayoutDirection.current == LayoutDirection.Ltr)
    val fade = listOf(colors.raised, colors.raised, Color.Transparent)
    Box(
        Modifier
            .matchParentSize()
            .wrapContentWidth(if (atStart) Alignment.Start else Alignment.End)
            .width(36.dp)
            .fillMaxHeight()
            .background(Brush.horizontalGradient(if (fromLeft) fade else fade.reversed()))
            .clickable(onClick = onClick)
            .clearAndSetSemantics {}
            .padding(horizontal = 2.dp),
        contentAlignment = if (atStart) Alignment.CenterStart else Alignment.CenterEnd,
    ) {
        Icon(painterResource(icon), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(MbTokens.Size.iconMd))
    }
}

@Composable
private fun DataBar(
    state: MbDataViewState,
    onStateChange: (MbDataViewState) -> Unit,
    searchLabel: String?,
    hasSheet: Boolean,
    onPrint: () -> Unit,
    onColumns: (() -> Unit)?,
    chose: Boolean,
    onFilter: () -> Unit,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val icons: @Composable RowScope.() -> Unit = {
        if (hasSheet) {
            val on = state.filters.size
            MbIconButton(
                icon = R.drawable.ic_funnel,
                contentDescription = stringResource(R.string.inbox_filter),
                onClick = onFilter,
                modifier = if (on > 0) Modifier.clip(RoundedCornerShape(space.radiusControl)).background(colors.mainTint) else Modifier,
                badgeCount = on,
            )
        }
        if (onColumns != null) {
            MbIconButton(
                icon = R.drawable.ic_columns,
                contentDescription = stringResource(R.string.dv_columns),
                onClick = onColumns,
                modifier = if (chose) Modifier.clip(RoundedCornerShape(space.radiusControl)).background(colors.mainTint) else Modifier,
            )
        }
        MbIconButton(R.drawable.ic_printer, stringResource(R.string.progress_print_action), onPrint)
        MbIconButton(
            R.drawable.ic_circle_check, stringResource(R.string.mobile_data_view_select),
            { onStateChange(state.startSelecting()) },
        )
    }
    val crowded = 2 + (if (hasSheet) 1 else 0) + (if (onColumns != null) 1 else 0) >= 3
    val shortLabel = stringResource(R.string.action_search)
    val search: @Composable (Modifier, Boolean) -> Unit = { modifier, useShort ->
        Box(modifier) {
            if (searchLabel != null) {
                MbSearchField(
                    query = state.q,
                    onQueryChange = { onStateChange(state.withQuery(it)) },
                    label = if (useShort) shortLabel else searchLabel,
                    clearLabel = stringResource(R.string.mobile_data_view_clear),
                    showsLabel = false,
                )
            }
        }
    }
    val padding = Modifier.fillMaxWidth().padding(horizontal = space.s3, vertical = space.s2)
    // Keep search and icons on one row at normal text sizes using the short placeholder when crowded (046 amendment 2026-12-30).
    if (LocalDensity.current.fontScale > 1.3f && searchLabel != null) {
        Column(padding) {
            search(Modifier.fillMaxWidth(), false)
            Row(Modifier.align(Alignment.End), content = icons)
        }
    } else {
        Row(padding, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s1)) {
            search(Modifier.weight(1f), crowded)
            icons()
        }
    }
}

@Composable
private fun SelectionBar(
    state: MbDataViewState,
    total: Int,
    bulk: List<MbDataAction>,
    onStateChange: (MbDataViewState) -> Unit,
    onPrint: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val count = state.selectedCount(total)
    var more by remember { mutableStateOf(false) }
    val everything = stringResource(R.string.mobile_data_view_select_all, digits.format(total))
    Row(
        // The gap keeps the tint off the selected view, which has the same one.
        modifier.fillMaxWidth().padding(top = space.s2).background(colors.mainTint).padding(end = space.s3),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(space.s1),
    ) {
        // The box sits over the rows' boxes and takes every result, as in the web's table header.
        Row(
            Modifier
                .weight(1f)
                .defaultMinSize(minHeight = 48.dp)
                .toggleable(state.all, role = Role.Checkbox) { onStateChange(if (it) state.selectAll() else state.copy(all = false, ids = emptySet())) }
                .semantics { contentDescription = everything }
                .padding(start = space.s4),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            CheckMark(state.all)
            BasicText(
                stringResource(R.string.mobile_data_view_selected, digits.format(count)),
                style = type.bodyStrong.copy(color = colors.mainText),
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        // More than three icons push the count out: the first stays, the others go behind «⋮».
        val shown = if (bulk.size > 3) bulk.take(1) else bulk
        shown.forEach { action ->
            // Icons only: labels push the count out of the one row, sooner in French.
            val variant = if (action.danger) MbIconButtonVariant.Danger else MbIconButtonVariant.Plain
            MbIconButton(action.icon, action.label, action.onClick, variant = variant, enabled = action.enabled && count > 0)
        }
        if (shown.size < bulk.size) MbIconButton(R.drawable.ic_ellipsis_vertical, stringResource(R.string.nav_more), { more = true }, enabled = count > 0)
        MbIconButton(R.drawable.ic_printer, stringResource(R.string.mobile_data_view_print_selected), onPrint, enabled = count > 0)
        MbIconButton(R.drawable.ic_x, stringResource(R.string.mobile_data_view_unselect), { onStateChange(state.leaveSelection()) })
    }
    if (more) MbBottomSheet(onDismiss = { more = false }, title = stringResource(R.string.nav_more)) {
        MbRowMenu(MbDataRow(id = "", title = "", menu = bulk.drop(1))) { more = false }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FilterChips(state: MbDataViewState, filters: List<MbDataFilter>, onStateChange: (MbDataViewState) -> Unit) {
    val on = filters.filter { it.name in state.filters }
    if (on.isEmpty()) return
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val dates = schoolDates()
    FlowRow(
        Modifier.fillMaxWidth().padding(start = space.s3, end = space.s3, bottom = space.s2),
        horizontalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        on.forEach { filter ->
            val value = state.filters.getValue(filter.name)
            val shown = if (filter.date) dates.date(value) else filter.choices.firstOrNull { it.id == value }?.label ?: value
            val text = "${filter.label}: $shown"
            val remove = stringResource(R.string.mobile_data_view_remove, text)
            Row(
                Modifier
                    .minimumInteractiveComponentSize()
                    .clip(RoundedCornerShape(MbTokens.Radius.pill))
                    .background(colors.mainTint)
                    .clickable(role = Role.Button) { onStateChange(state.without(filter.name)) }
                    .clearAndSetSemantics {
                        contentDescription = remove
                        onClick { onStateChange(state.without(filter.name)); true }
                    }
                    .defaultMinSize(minHeight = 36.dp)
                    .padding(horizontal = space.s3),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(space.s1),
            ) {
                BasicText(text, style = type.small.copy(color = colors.mainText, fontWeight = FontWeight.SemiBold))
                Icon(painterResource(R.drawable.ic_x), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(MbTokens.Size.iconSm))
            }
        }
        if (on.size > 1) {
            MbIconButton(R.drawable.ic_x, stringResource(R.string.audit_filter_clear), { onStateChange(state.withFilters(emptyMap())) })
        }
    }
}

@Composable
private fun DayHeading(text: String) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Box(
        Modifier.fillMaxWidth().background(colors.bg).defaultMinSize(minHeight = 40.dp).padding(horizontal = space.s4),
        contentAlignment = Alignment.CenterStart,
    ) {
        BasicText(text, style = type.small.copy(color = colors.fg, fontWeight = FontWeight.SemiBold), modifier = Modifier.semantics { heading() })
    }
}

@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun DataRow(
    row: MbDataRow,
    selecting: Boolean,
    selected: Boolean,
    onOpen: (() -> Unit)?,
    onToggle: () -> Unit,
    onSelect: () -> Unit,
    onMenu: () -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val select = stringResource(R.string.mobile_data_view_select)
    val more = stringResource(R.string.mobile_data_view_more, row.title)
    val actions = if (selecting) emptyList() else buildList {
        add(CustomAccessibilityAction(select) { onSelect(); true })
        row.menu.forEach { item -> add(CustomAccessibilityAction(item.label) { item.onClick(); true }) }
    }
    val button = row.button.takeUnless { selecting }
    // Beside a chip and a button, or at large sizes, the name is cut: they move under the text (009 FR-040).
    val stacked = LocalDensity.current.fontScale > 1.3f || (row.chip != null && button != null)
    val hasExtra = row.amount != null || row.chip != null || button != null
    val extra: @Composable () -> Unit = {
        // A long chip (who comes, and when) sends the button to the next line instead of squeezing it.
        FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalArrangement = Arrangement.spacedBy(space.s1)) {
            if (row.amount != null) {
                BasicText(
                    row.amount,
                    style = type.bodyStrong.copy(
                        color = if (row.amountDanger) colors.absent else colors.fg,
                        fontFeatureSettings = "tnum",
                    ),
                )
            }
            row.chip?.let { MbStatusChip(it.kind, it.label, Modifier.align(Alignment.CenterVertically)) }
            if (button != null) RowButton(button)
        }
    }
    MbListRow(
        primary = row.title,
        secondary = row.second,
        dataRow = true,
        selected = selecting && selected,
        onClick = if (selecting) onToggle else onOpen,
        onLongClick = if (selecting) null else onSelect,
        accessibilityActions = actions,
        leading = if (selecting) {
            { CheckMark(selected) }
        } else {
            null
        },
        below = when {
            row.answers.isNotEmpty() && !selecting -> ({ Answers(row.answers) })
            stacked && hasExtra -> extra
            else -> null
        },
        trailing = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if ((!stacked || row.answers.isNotEmpty()) && hasExtra) extra()
                if (!selecting && row.menu.isNotEmpty()) MbIconButton(R.drawable.ic_ellipsis_vertical, more, onMenu)
            }
        },
    )
}

@Composable
private fun Answers(answers: List<MbDataAction>) {
    MbButtonRow { button ->
        answers.forEachIndexed { i, it ->
            val variant = when {
                it.danger -> MbButtonVariant.Danger
                i == 0 -> MbButtonVariant.Tinted
                else -> MbButtonVariant.Secondary
            }
            MbButton(it.label, it.onClick, button, variant, icon = it.icon)
        }
    }
}

/** The school-tinted row button; once done it is a word with a tick. */
@Composable
private fun RowButton(action: MbDataAction) {
    if (!action.done) {
        MbButton(action.label, action.onClick, variant = MbButtonVariant.Tinted, icon = action.icon)
        return
    }
    val colors = LocalMbColors.current
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        Icon(painterResource(R.drawable.ic_check), contentDescription = null, tint = colors.fg2, modifier = Modifier.size(MbTokens.Size.iconSm))
        BasicText(action.label, style = LocalMbType.current.small.copy(color = colors.fg2))
    }
}

/** The box of #10 without its label: the whole row is the target. */
@Composable
private fun CheckMark(checked: Boolean) {
    val colors = LocalMbColors.current
    val shape = RoundedCornerShape(4.dp)
    Box(
        Modifier
            .size(20.dp)
            .clip(shape)
            .background(if (checked) colors.main else colors.bg)
            .border(LocalMbSpacing.current.hair, if (checked) colors.main else colors.stone, shape),
        contentAlignment = Alignment.Center,
    ) {
        if (checked) Icon(painterResource(R.drawable.ic_check), contentDescription = null, tint = colors.onMain, modifier = Modifier.size(14.dp))
    }
}

@Composable
internal fun MbDataFooter(
    shown: Int,
    total: Int,
    loadingMore: Boolean,
    onLoadMore: () -> Unit,
    /** The data view's card closes here; a screen with its own rows passes a plain one. */
    modifier: Modifier = Modifier.cardSlice(top = false, bottom = true),
    cut: Boolean = false,
    more: Boolean = shown < total,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    Row(
        modifier.fillMaxWidth().defaultMinSize(minHeight = 56.dp).padding(horizontal = space.s4, vertical = space.s1),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        BasicText(
            stringResource(R.string.mobile_data_view_count, digits.format(shown), digits.format(total) + if (cut) "+" else ""),
            style = type.small.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
        )
        if (more) {
            MbButton(
                stringResource(R.string.directory_more), onLoadMore,
                variant = MbButtonVariant.Secondary, icon = R.drawable.ic_chevron_down, loading = loadingMore,
            )
        }
    }
}

@Composable
private fun StateBlock(text: String, @DrawableRes icon: Int?, detail: String?, action: @Composable () -> Unit) {
    val space = LocalMbSpacing.current
    Column(
        Modifier.cardSlice(top = false, bottom = true).padding(bottom = space.s4),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        MbEmptyState(text = text, detail = detail, icon = icon)
        action()
    }
}

/** The ⋯ items of one row, inside the bottom sheet: a card of icon rows, as in حسابي. Danger items are tinted, in a card of their own. */
@Composable
internal fun MbRowMenu(row: MbDataRow, onDone: () -> Unit) {
    val space = LocalMbSpacing.current
    val (danger, usual) = row.menu.partition { it.danger }
    Column(
        Modifier.fillMaxWidth().padding(start = space.s4, end = space.s4, top = space.s2, bottom = space.s4),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        listOf(usual, danger).filter { it.isNotEmpty() }.forEach { items ->
            MbListCard {
                items.forEachIndexed { index, item ->
                    MbListRow(
                        primary = item.label, icon = item.icon, chevron = true, danger = item.danger, enabled = item.enabled,
                        showDivider = index < items.lastIndex, onClick = { onDone(); item.onClick() },
                    )
                }
            }
        }
    }
}

/** The filters and the order; nothing applies until «عرض النتائج». */
@Composable
fun MbFilterSheet(
    state: MbDataViewState,
    filters: List<MbDataFilter>,
    sorts: List<MbOption>,
    resultCount: Int?,
    onDraftChange: (MbDataViewState) -> Unit,
    onApply: (MbDataViewState) -> Unit,
    onDismiss: () -> Unit,
) {
    var draft by rememberSaveable { mutableStateOf(state) }
    val change = { next: MbDataViewState -> draft = next; onDraftChange(next) }
    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.mobile_data_view_sheet),
        footer = { FilterFooter(resultCount, { onApply(draft) }) { change(draft.withFilters(emptyMap(), null)) } },
    ) {
        FilterFields(draft, filters, sorts, change)
    }
}

@Composable
internal fun FilterFields(
    draft: MbDataViewState,
    filters: List<MbDataFilter>,
    sorts: List<MbOption>,
    onChange: (MbDataViewState) -> Unit,
) {
    val space = LocalMbSpacing.current
    val all = stringResource(R.string.behaviour_filter_all)
    Column(Modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        filters.forEach { filter ->
            val value = draft.filters[filter.name].orEmpty()
            val set = { next: String -> onChange(draft.withFilters(draft.filters + (filter.name to next))) }
            if (filter.date) {
                MbDatePicker(filter.label, value.takeIf { it.isNotEmpty() }?.let { runCatching { LocalDate.parse(it) }.getOrNull() }, { set(it.toString()) })
            } else {
                MbSelect(listOf(MbOption("", filter.any ?: all)) + filter.choices, value, set, filter.label)
            }
        }
        if (sorts.isNotEmpty()) {
            MbSelect(
                listOf(MbOption("", stringResource(R.string.mobile_data_view_sort_default))) + sorts,
                draft.sort.orEmpty(),
                { onChange(draft.copy(sort = it.ifEmpty { null })) },
                stringResource(R.string.mobile_data_view_sort),
            )
        }
    }
}

@Composable
internal fun FilterFooter(resultCount: Int?, onApply: () -> Unit, onClear: () -> Unit) {
    val digits = LocalMbDigits.current
    MbButtonRow { button ->
        MbButton(stringResource(R.string.mobile_data_view_clear), onClear, button, variant = MbButtonVariant.Secondary)
        MbButton(
            if (resultCount == null) {
                stringResource(R.string.mobile_data_view_results_plain)
            } else {
                stringResource(R.string.mobile_data_view_results, digits.format(resultCount))
            },
            onApply,
            modifier = button,
        )
    }
}
