package com.manbitna.app.paper

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.PaperApi
import com.manbitna.app.api.PaperMemo
import com.manbitna.app.api.PaperMemoRow
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.util.UUID

/** A recitation or a start sheet typed one pupil at a time, then saved whole (061 T034). */
@Composable
internal fun PaperMemoScreen(api: PaperApi, sheetId: String, modifier: Modifier, onBack: () -> Unit) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val calls = rememberCalls()
    var memo by remember { mutableStateOf<PaperMemo?>(null) }
    var at by rememberSaveable { mutableIntStateOf(0) }
    var keep by rememberSaveable { mutableStateOf(false) }
    var saved by rememberSaveable { mutableStateOf(false) }
    val rows = remember { mutableStateMapOf<String, PaperMemoRow>() }
    // The same id on a second send, so a lost answer cannot record the sheet twice.
    val batch = rememberSaveable { UUID.randomUUID().toString() }
    LaunchedEffect(api, sheetId) {
        calls.run {
            val loaded = api.memo(sheetId)
            if (loaded.sheet.kind == "start") {
                loaded.pupils.forEach { p -> rows[p.id] = PaperMemoRow(unit = p.unit.orEmpty(), size = p.size?.toString().orEmpty()) }
            }
            memo = loaded
        }
    }

    val loaded = memo
    val start = loaded?.sheet?.kind == "start"
    val open = loaded != null && !saved && loaded.note == null && loaded.sheet.state != "entered"
    Page(
        loaded?.sheet?.name ?: stringResource(R.string.paper_title), onBack, modifier,
        foot = if (!open) null else {
            {
                MbButton(
                    stringResource(R.string.paper_save),
                    { calls.run { api.saveMemo(sheetId, batch, keep, start, rows.toMap()); saved = true } },
                    Modifier.fillMaxWidth(), size = MbButtonSize.Wide, icon = R.drawable.ic_check, loading = calls.busy,
                )
            }
        },
    ) {
        calls.problem?.let { MbBanner(MbBannerKind.Error, it) }
        if (loaded == null) return@Page
        BasicText(
            stringResource(R.string.paper_sheet) + " ${sheetNumber(loaded.sheet.number)} · ${loaded.sheet.teacher}",
            style = type.caption.copy(color = colors.fg2),
        )
        if (saved) MbBanner(MbBannerKind.Success, stringResource(R.string.paper_notice_saved))
        loaded.note?.let { MbBanner(MbBannerKind.Info, it) }
        if (!open || loaded.pupils.isEmpty()) return@Page
        val index = at.coerceIn(0, loaded.pupils.lastIndex)
        val pupil = loaded.pupils[index]
        val digits = LocalMbDigits.current
        BasicText(
            stringResource(R.string.paper_pupil_of, digits.format("${index + 1}"), digits.format("${loaded.pupils.size}")),
            style = type.caption.copy(color = colors.fg2),
        )
        val row = rows[pupil.id] ?: PaperMemoRow()
        fun set(next: PaperMemoRow) { rows[pupil.id] = next }
        val none = MbOption("", stringResource(R.string.action_choose))
        MbListCard {
            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                BasicText(pupil.name, style = type.bodyStrong.copy(color = colors.fg))
                pupil.note?.let { MbBanner(MbBannerKind.Info, it) }
                if (!pupil.open) return@Column
                if (start) {
                    MbSelect(listOf(none) + loaded.units.map { MbOption(it.value, it.label) }, row.unit, { set(row.copy(unit = it)) }, stringResource(R.string.progress_unit))
                    if (row.unit == "verses") MbTextField(row.size, { set(row.copy(size = it)) }, stringResource(R.string.progress_unit_size), kind = com.manbitna.app.ui.components.MbFieldKind.Number)
                    MbSelect(listOf(none) + loaded.surahs.map { MbOption(it.value, it.label) }, row.surah, { set(row.copy(surah = it)) }, stringResource(R.string.progress_surah))
                    MbTextField(row.verse, { set(row.copy(verse = it)) }, stringResource(R.string.paper_col_verse), kind = com.manbitna.app.ui.components.MbFieldKind.Number)
                } else {
                    val words = listOf(none) + loaded.words.map { MbOption(it.value, it.label) }
                    pupil.owed?.let { MbTextField(row.done, { set(row.copy(done = it)) }, stringResource(R.string.paper_done_count), kind = com.manbitna.app.ui.components.MbFieldKind.Number, help = digits.format("/ $it")) }
                    pupil.new?.let { MbSelect(words, row.new, { w -> set(row.copy(new = w)) }, stringResource(R.string.progress_kind_new) + ": " + it) }
                    pupil.review?.let { MbSelect(words, row.review, { w -> set(row.copy(review = w)) }, stringResource(R.string.paper_col_review) + ": " + it) }
                    MbTextField(row.repeat, { set(row.copy(repeat = it)) }, stringResource(R.string.paper_col_next), kind = com.manbitna.app.ui.components.MbFieldKind.Number)
                }
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
            MbButton(stringResource(R.string.paper_previous_pupil), { at = index - 1 }, Modifier.weight(1f), MbButtonVariant.Secondary, enabled = index > 0)
            MbButton(stringResource(R.string.paper_next_pupil), { at = index + 1 }, Modifier.weight(2f), MbButtonVariant.Secondary, enabled = index < loaded.pupils.lastIndex)
        }
        if (!start) MbCheckbox(keep, { keep = it }, stringResource(R.string.paper_keep_open))
    }
}
