package com.manbitna.app.ui.components

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.ui.text.intl.LocaleList
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.draw.rotate
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

/** Converts Arabic-Indic (٠-٩) and Extended Arabic-Indic (۰-۹) digits to ASCII 0-9 (FR-021). */
fun normalizeArabicDigits(input: String): String = buildString(input.length) {
    for (ch in input) {
        when (ch) {
            in '\u0660'..'\u0669' -> append(('0'.code + (ch.code - '\u0660'.code)).toChar())
            in '\u06F0'..'\u06F9' -> append(('0'.code + (ch.code - '\u06F0'.code)).toChar())
            else -> append(ch)
        }
    }
}

enum class MbFieldKind {
    Text,
    Ltr,
    Number,
    Amount,
}

/** #40 Field message · رسالة الحقل (help or error with cross shape). */
@Composable
fun MbFieldMessage(
    text: String,
    modifier: Modifier = Modifier,
    isError: Boolean = false,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Row(
        modifier = modifier
            .fillMaxWidth()
            .semantics {
                if (isError) liveRegion = LiveRegionMode.Polite
            },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (isError) {
            Icon(
                painter = painterResource(R.drawable.ic_x),
                contentDescription = null,
                tint = colors.absent,
                modifier = Modifier.size(14.dp),
            )
        }
        BasicText(
            text = text,
            style = type.small.copy(color = if (isError) colors.absent else colors.fg2),
        )
    }
}

/**
 * Brings a refused field into view and gives it the focus (002, a refused form): [attempt] counts the submits, so the
 * same field shows again after a second refusal.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun Modifier.revealOnError(active: Boolean, attempt: Int): Modifier {
    val view = remember { BringIntoViewRequester() }
    val focus = remember { FocusRequester() }
    LaunchedEffect(active, attempt) {
        if (!active) return@LaunchedEffect
        // A field without a keyboard (a choice, a date) cannot take the focus in touch mode; it is still shown.
        runCatching { focus.requestFocus() }
        view.bringIntoView()
    }
    return bringIntoViewRequester(view).focusRequester(focus).focusGroup()
}

/** Scrolls what a field just opened under itself (a calendar, the hours) into view: in a sheet it opens below the edge. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun Modifier.showWhenOpened(): Modifier {
    val view = remember { BringIntoViewRequester() }
    LaunchedEffect(Unit) { view.bringIntoView() }
    return bringIntoViewRequester(view)
}

/** #4 Text field · حقل نصي. */
@Composable
fun MbTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    kind: MbFieldKind = MbFieldKind.Text,
    help: String? = null,
    error: String? = null,
    currencySuffix: String? = null,
    enabled: Boolean = true,
    readOnly: Boolean = false,
    required: Boolean = false,
    imeAction: ImeAction = ImeAction.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
    /** Centres the label over the field, for centred pages such as sign-in. */
    labelCentered: Boolean = false,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)

    val isLtr = kind == MbFieldKind.Ltr || kind == MbFieldKind.Number || kind == MbFieldKind.Amount
    val hasError = !error.isNullOrEmpty()

    val borderWidth = if (hasError || focused) 2.dp else space.hair
    val borderColor = when {
        readOnly -> colors.surface
        hasError -> colors.absent
        focused -> colors.main
        else -> colors.stone
    }
    val bgColor = if (!enabled || readOnly) colors.surface else colors.raised

    val keyboardType = when (kind) {
        MbFieldKind.Number, MbFieldKind.Amount -> KeyboardType.Number
        MbFieldKind.Ltr -> KeyboardType.Email
        MbFieldKind.Text -> KeyboardType.Text
    }

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s1),
    ) {
        BasicText(
            text = if (required) "$label *" else label,
            style = type.small.copy(color = colors.fg, fontWeight = FontWeight(600), textAlign = if (labelCentered) TextAlign.Center else TextAlign.Unspecified),
            modifier = Modifier.fillMaxWidth(),
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = space.control)
                .clip(shape)
                .background(bgColor)
                .border(borderWidth, borderColor, shape)
                .padding(horizontal = space.s3, vertical = space.s2),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            val fieldDir = if (isLtr) LayoutDirection.Ltr else LocalLayoutDirection.current
            CompositionLocalProvider(LocalLayoutDirection provides fieldDir) {
                BasicTextField(
                    value = value,
                    onValueChange = { raw ->
                        val next = when (kind) {
                            MbFieldKind.Number, MbFieldKind.Amount -> normalizeArabicDigits(raw)
                            else -> raw
                        }
                        onValueChange(next)
                    },
                    enabled = enabled,
                    readOnly = readOnly,
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(
                        keyboardType = keyboardType, imeAction = imeAction,
                        // An address is typed in Latin letters, whatever the keyboard's language (001 FR-028).
                        hintLocales = LocaleList("en").takeIf { kind == MbFieldKind.Ltr },
                    ),
                    keyboardActions = keyboardActions,
                    textStyle = type.body.copy(
                        color = if (enabled) colors.fg else colors.stone,
                        fontFeatureSettings = if (kind == MbFieldKind.Amount) "tnum" else null,
                        textDirection = if (isLtr) TextDirection.Ltr else TextDirection.Content,
                    ),
                    cursorBrush = SolidColor(colors.main),
                    modifier = Modifier
                        .weight(1f)
                        .onFocusChanged { focused = it.isFocused }
                        .semantics {
                            contentDescription = label
                            if (hasError) this.error(error!!)
                        },
                )
            }
            if (kind == MbFieldKind.Amount && !currencySuffix.isNullOrEmpty()) {
                BasicText(
                    text = currencySuffix,
                    style = type.small.copy(color = colors.fg2),
                )
            }
        }
        if (hasError) {
            MbFieldMessage(text = error!!, isError = true)
        } else if (!help.isNullOrEmpty()) {
            MbFieldMessage(text = help, isError = false)
        }
    }
}

/** #5 Text area · نص متعدد الأسطر. Grows 3..8 lines, counter shown from 80% of maxChars. */
@Composable
fun MbTextArea(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    maxChars: Int? = null,
    help: String? = null,
    error: String? = null,
    enabled: Boolean = true,
    required: Boolean = false,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
    val hasError = !error.isNullOrEmpty()

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s1),
    ) {
        BasicText(
            text = if (required) "$label *" else label,
            style = type.small.copy(color = colors.fg, fontWeight = FontWeight(600)),
        )
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 96.dp, max = 240.dp)
                .clip(shape)
                .background(if (enabled) colors.raised else colors.surface)
                .border(
                    width = if (hasError || focused) 2.dp else space.hair,
                    color = when {
                        hasError -> colors.absent
                        focused -> colors.main
                        else -> colors.stone
                    },
                    shape = shape,
                )
                .padding(space.s3),
        ) {
            BasicTextField(
                value = value,
                onValueChange = { next ->
                    if (maxChars == null || next.length <= maxChars) onValueChange(next)
                },
                enabled = enabled,
                minLines = 3,
                maxLines = 8,
                textStyle = type.body.copy(
                    color = if (enabled) colors.fg else colors.stone,
                    textDirection = TextDirection.Content,
                ),
                cursorBrush = SolidColor(colors.main),
                modifier = Modifier
                    .fillMaxWidth()
                    .onFocusChanged { focused = it.isFocused }
                    .semantics {
                        contentDescription = label
                        if (hasError) this.error(error!!)
                    },
            )
        }
        val showCounter = maxChars != null && value.length * 10 >= maxChars * 8
        if (showCounter) {
            BasicText(
                text = "\u2066${value.length} / $maxChars\u2069", // LTR isolate: reads 168 / 180 in Arabic too (FR-037)
                style = type.caption.copy(
                    color = if (value.length >= maxChars!!) colors.absent else colors.fg2,
                    fontFeatureSettings = "tnum",
                ),
            )
        }
        if (hasError) {
            MbFieldMessage(text = error!!, isError = true)
        } else if (!help.isNullOrEmpty()) {
            MbFieldMessage(text = help, isError = false)
        }
    }
}

/**
 * #6 One-time code input · رمز الدخول.
 * One logical field drawn as 6 LTR boxes (42×50 dp), converting Arabic-Indic digits to ASCII.
 */
@Composable
fun MbCodeInput(
    value: String,
    onValueChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    label: String = "رمز الدخول المكوّن من 6 أرقام",
    error: String? = null,
    locked: Boolean = false,
    resendLabel: String? = null,
    onResend: (() -> Unit)? = null,
    /** The page asks for nothing else, so the keyboard opens on it. */
    autoFocus: Boolean = false,
) {
    val focus = remember { FocusRequester() }
    if (autoFocus) LaunchedEffect(Unit) { focus.requestFocus() }
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    var focused by remember { mutableStateOf(false) }
    val digits = normalizeArabicDigits(value).filter { it.isDigit() }.take(6)
    val hasError = !error.isNullOrEmpty()

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        // Centred over the six boxes, which sit centred on every page that uses them.
        BasicText(text = label, style = type.caption.copy(color = colors.fg, textAlign = TextAlign.Center), modifier = Modifier.fillMaxWidth())
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
            Box(modifier = Modifier.fillMaxWidth()) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    repeat(6) { index ->
                        val ch = digits.getOrNull(index)?.toString() ?: ""
                        val isCurrent = focused && !locked && index == digits.length.coerceAtMost(5)
                        val boxShape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
                        val borderColor = when {
                            locked -> colors.line
                            hasError -> colors.absent
                            isCurrent -> colors.main
                            else -> colors.stone
                        }
                        val borderW = if (isCurrent || hasError) 2.dp else space.hair
                        Box(
                            modifier = Modifier
                                .size(width = 42.dp, height = 50.dp)
                                .clip(boxShape)
                                .background(if (locked) colors.surface else colors.raised)
                                .border(borderW, borderColor, boxShape),
                            contentAlignment = Alignment.Center,
                        ) {
                            BasicText(
                                text = ch,
                                style = type.title.copy(
                                    color = if (locked) colors.stone else colors.fg,
                                    fontFeatureSettings = "tnum",
                                ),
                            )
                        }
                    }
                }
                // Single invisible input overlay keeps natural typing, paste and autofill.
                BasicTextField(
                    value = digits,
                    onValueChange = { raw ->
                        val cleaned = normalizeArabicDigits(raw).filter { it.isDigit() }.take(6)
                        onValueChange(cleaned)
                    },
                    enabled = !locked,
                    singleLine = true,
                    // Ask for a Western-digit pad (0–9), whatever the keyboard's language; typed ١٢٣ still converts.
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, hintLocales = LocaleList("en")),
                    modifier = Modifier
                        .matchParentSize()
                        .alpha(0.01f)
                        .focusRequester(focus)
                        .onFocusChanged { focused = it.isFocused }
                        .semantics {
                            contentDescription = label
                            if (hasError) this.error(error!!)
                        },
                )
            }
        }
        if (hasError) {
            MbFieldMessage(text = error!!, isError = true)
        }
        if (!resendLabel.isNullOrEmpty() && onResend != null) {
            MbLink(text = resendLabel, onClick = onResend, enabled = !locked)
        }
    }
}

/** #7 Search field · بحث. */
@Composable
fun MbSearchField(
    query: String,
    onQueryChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    loading: Boolean = false,
    clearLabel: String = "مسح البحث",
    /** False shows [label] inside the box instead of above it (028 المزيد). */
    showsLabel: Boolean = true,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s1),
    ) {
        if (showsLabel) BasicText(text = label, style = type.caption.copy(color = colors.fg))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = space.control)
                .clip(shape)
                .background(colors.raised)
                .border(if (focused) 2.dp else space.hair, if (focused) colors.main else colors.stone, shape)
                .padding(start = space.s3, end = space.s1),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            if (loading) {
                MbSpinner(size = MbTokens.Size.iconMd, color = colors.main)
            } else {
                Icon(
                    painter = painterResource(R.drawable.ic_search),
                    contentDescription = null,
                    tint = colors.fg2,
                    modifier = Modifier.size(MbTokens.Size.iconMd),
                )
            }
            BasicTextField(
                value = query,
                onValueChange = onQueryChange,
                singleLine = true,
                textStyle = type.body.copy(color = colors.fg),
                cursorBrush = SolidColor(colors.main),
                modifier = Modifier
                    .weight(1f)
                    // The whole box takes the tap, not only the line of text.
                    .defaultMinSize(minHeight = space.control)
                    .onFocusChanged { focused = it.isFocused }
                    .semantics { contentDescription = label },
                decorationBox = { field ->
                    Box(contentAlignment = Alignment.CenterStart) {
                        if (!showsLabel && query.isEmpty()) BasicText(label, style = type.body.copy(color = colors.fg2), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        field()
                    }
                },
            )
            if (query.isNotEmpty()) {
                MbIconButton(
                    icon = R.drawable.ic_x,
                    contentDescription = clearLabel,
                    onClick = { onQueryChange("") },
                )
            }
        }
    }
}

/** #8 Select · قائمة اختيار. Its options open under the field, as the date picker's month does, with search when options > 10. */
@Composable
fun MbSelect(
    options: List<MbOption>,
    selectedId: String?,
    onSelect: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    placeholder: String = stringResource(R.string.action_choose),
    error: String? = null,
    enabled: Boolean = true,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    var open by remember { mutableStateOf(false) }
    var search by remember { mutableStateOf("") }
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
    val selectedOption = options.firstOrNull { it.id == selectedId }
    val hasError = !error.isNullOrEmpty()

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s1),
    ) {
        BasicText(text = label, style = type.caption.copy(color = colors.fg))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = space.control)
                .clip(shape)
                .background(if (enabled) colors.raised else colors.surface)
                .border(
                    width = if (hasError || open) 2.dp else space.hair,
                    color = when {
                        hasError -> colors.absent
                        open -> colors.main
                        else -> colors.stone
                    },
                    shape = shape,
                )
                .clickable(enabled = enabled, role = Role.DropdownList) { open = !open; search = "" }
                .semantics {
                    contentDescription = "$label: ${selectedOption?.label ?: placeholder}"
                    if (hasError) this.error(error!!)
                }
                .padding(horizontal = space.s3, vertical = space.s2),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            BasicText(
                text = selectedOption?.label ?: placeholder,
                style = type.body.copy(
                    color = when {
                        !enabled -> colors.stone
                        selectedOption == null -> colors.fg2
                        else -> colors.fg
                    },
                ),
                modifier = Modifier.weight(1f),
            )
            Icon(
                painter = painterResource(R.drawable.ic_chevron_down),
                contentDescription = null,
                tint = if (enabled) colors.fg2 else colors.stone,
                modifier = Modifier.size(MbTokens.Size.iconMd).rotate(if (open) 180f else 0f),
            )
        }
        if (open && enabled) {
            MbListCard {
                if (options.size > 10) {
                    MbSearchField(
                        query = search,
                        onQueryChange = { search = it },
                        label = stringResource(R.string.action_search),
                        modifier = Modifier.padding(space.s2),
                        showsLabel = false,
                    )
                }
                val found = options.filter {
                    it.label.contains(search.trim(), ignoreCase = true) || it.detail?.contains(search.trim(), ignoreCase = true) == true
                }
                // Above six the list scrolls in its own box, cut mid-row so that it shows there is more.
                val box = if (options.size > 6) Modifier.height(256.dp).verticalScroll(rememberScrollState()) else Modifier
                Column(box) {
                    found.forEach { option ->
                        val selected = option.id == selectedId
                        MbListRow(
                            primary = option.label,
                            secondary = option.detail,
                            selected = selected,
                            enabled = option.enabled,
                            showDivider = option !== found.last(),
                            trailing = if (!selected) null else {
                                {
                                    Icon(
                                        painter = painterResource(R.drawable.ic_check),
                                        contentDescription = stringResource(R.string.android_selected),
                                        tint = colors.mainText,
                                        modifier = Modifier.size(MbTokens.Size.iconMd),
                                    )
                                }
                            },
                            onClick = {
                                onSelect(option.id)
                                open = false
                            },
                        )
                    }
                }
            }
        }
        if (hasError) {
            MbFieldMessage(text = error!!, isError = true)
        }
    }
}

data class MbPickedFile(
    val name: String,
    val sizeLabel: String,
)

/**
 * #41 File picker · اختيار ملف (009 T086).
 * Caller wires `onPick` to ActivityResultContracts.OpenDocument or PickVisualMedia.
 */
@Composable
fun MbFilePicker(
    label: String,
    onPick: () -> Unit,
    modifier: Modifier = Modifier,
    pickedFile: MbPickedFile? = null,
    buttonLabel: String = "اختيار ملف",
    help: String? = null,
    error: String? = null,
    enabled: Boolean = true,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val hasError = !error.isNullOrEmpty()

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        BasicText(text = label, style = type.caption.copy(color = colors.fg))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbButton(
                text = buttonLabel,
                onClick = onPick,
                variant = MbButtonVariant.Secondary,
                icon = R.drawable.ic_upload,
                enabled = enabled,
            )
            if (pickedFile != null) {
                Column(modifier = Modifier.weight(1f)) {
                    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                        BasicText(
                            text = pickedFile.name,
                            style = type.bodyStrong.copy(color = colors.fg),
                        )
                    }
                    BasicText(
                        text = pickedFile.sizeLabel,
                        style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
                    )
                }
            }
        }
        if (hasError) {
            MbFieldMessage(text = error!!, isError = true)
        } else if (!help.isNullOrEmpty()) {
            MbFieldMessage(text = help, isError = false)
        }
    }
}
