package com.manbitna.app.ui.components

import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

// 056: which details a person keeps on a list's rows, on this device.

/** The membership a choice belongs to (school, account and role); empty keeps nothing apart. */
val LocalColumnScope = compositionLocalOf { "" }

enum class MbColumnKind { Fixed, Recommended, Additional }

data class MbColumn(val key: String, val label: String, val kind: MbColumnKind = MbColumnKind.Recommended)

/** A saved choice is `key` (shown) or `-key` (hidden), comma separated; empty is the recommendation. */
internal fun MbColumn.shown(choice: String): Boolean {
    val saved = choice.split(',')
    return when {
        kind == MbColumnKind.Fixed -> true
        key in saved -> true
        "-$key" in saved -> false
        else -> kind == MbColumnKind.Recommended
    }
}

internal fun encodeChoice(fields: List<MbColumn>, on: Set<String>): String {
    val free = fields.filter { it.kind != MbColumnKind.Fixed }
    if (free.all { (it.key in on) == (it.kind == MbColumnKind.Recommended) }) return ""
    return free.joinToString(",") { if (it.key in on) it.key else "-${it.key}" }
}

/** The chosen details of a row, in the list's order. */
internal fun MbDataRow.joined(fields: List<MbColumn>, choice: String): String =
    fields.filter { it.kind != MbColumnKind.Fixed && it.shown(choice) }
        .mapNotNull { details[it.key]?.takeIf(String::isNotEmpty) }
        .joinToString(" · ")

/** The saved choice of one list and how to change it. */
@Composable
internal fun rememberColumnChoice(list: String): Pair<String, (String) -> Unit> {
    val prefs = LocalContext.current.getSharedPreferences("mb_columns", Context.MODE_PRIVATE)
    val key = "${LocalColumnScope.current}/$list"
    var saved by remember(key) { mutableStateOf(prefs.getString(key, "").orEmpty()) }
    return saved to { next ->
        saved = next
        prefs.edit().apply { if (next.isEmpty()) remove(key) else putString(key, next) }.apply()
    }
}

/** The picker: fixed details locked, a sample from the first result, save, restore or leave. */
@Composable
internal fun MbColumnsSheet(
    fields: List<MbColumn>,
    saved: String,
    sample: MbDataRow?,
    onSave: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val space = LocalMbSpacing.current
    var draft by rememberSaveable { mutableStateOf(saved) }
    val on = fields.filter { it.shown(draft) }.map { it.key }.toSet()
    MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.dv_columns)) {
        Column(Modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
            val suggested = stringResource(R.string.dv_columns_recommended)
            fields.forEach { field ->
                MbCheckbox(
                    checked = field.key in on,
                    onCheckedChange = { checked -> draft = encodeChoice(fields, if (checked) on + field.key else on - field.key) },
                    label = if (field.kind == MbColumnKind.Recommended) "${field.label} · $suggested" else field.label,
                    enabled = field.kind != MbColumnKind.Fixed,
                )
            }
            sample?.let { row ->
                val line = if (draft.isEmpty()) row.second else row.joined(fields, draft)
                BasicText(row.title, style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg))
                BasicText(line, style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg), maxLines = 1)
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) { MbButton(stringResource(R.string.dv_columns_reset), { draft = "" }, variant = MbButtonVariant.Quiet) }
                MbButton(stringResource(R.string.action_cancel), onDismiss, variant = MbButtonVariant.Secondary)
                MbButton(stringResource(R.string.dv_columns_save), { onSave(draft) })
            }
        }
    }
}
