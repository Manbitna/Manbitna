package com.manbitna.app.inbox

import com.manbitna.app.home.NoPull
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.AgeBand
import com.manbitna.api.inbox.generated.models.Role
import com.manbitna.api.inbox.generated.models.Settings
import com.manbitna.api.inbox.generated.models.StaffOption
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSwitch
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/** The default assignment (005 FR-021: the administrator, the director as backup) in a duty picker. */
private const val DEFAULT_DUTY = "default"

/**
 * The school's inbox settings (005 FR-017, FR-021; 028 FR-034): who answers family enquiries and who follows up
 * urgent announcements, which student ages may ask questions, and whether senders may correct their announcements.
 * Each section says what it is for; the pickers show who holds each duty now.
 */
@Composable
internal fun InboxSettingsScreen(membership: InboxApi.Membership, modifier: Modifier, back: () -> Unit) {
    val actions = rememberInboxActions()
    InboxPage(R.string.inbox_settings, modifier, back) {
        InboxLoad("settings", actions, { membership.settings() to officeStaff(membership) }) { (initial, staff), _ ->
            NoPull()
            InboxSettingsForm(membership, initial, staff, actions)
        }
    }
}

/** Every director and administrator: only they may hold an inbox duty. */
private suspend fun officeStaff(membership: InboxApi.Membership): List<StaffOption> {
    val all = mutableListOf<StaffOption>()
    var cursor: String? = null
    do {
        val page = membership.options("staff", cursor)
        all += page.staff
        cursor = page.nextCursor
    } while (cursor != null)
    return all.filter { it.role == Role.DIRECTOR || it.role == Role.ADMINISTRATOR }.distinctBy { it.membershipId }
}

@Composable
private fun InboxSettingsForm(membership: InboxApi.Membership, initial: Settings, staff: List<StaffOption>, actions: InboxActions) {
    val duties = remember(initial) {
        mutableStateListOf(initial.officePrimary, initial.officeBackup, initial.urgentPrimary, initial.urgentBackup)
    }
    var bands by remember(initial) { mutableStateOf(initial.studentQuestionAges.sortedBy { it.minimumYears }) }
    var from by remember { mutableStateOf("") }
    var to by remember { mutableStateOf("") }
    var corrections by remember(initial) { mutableStateOf(initial.senderCorrections) }
    var saved by remember { mutableStateOf(false) }

    @Composable
    fun Duty(index: Int, @StringRes label: Int, @StringRes default: Int) {
        val options = listOf(MbOption(DEFAULT_DUTY, stringResource(default))) + staff.map { MbOption(it.membershipId, it.label) }
        MbSelect(
            options, duties[index] ?: DEFAULT_DUTY,
            { id -> duties[index] = id.takeUnless { it == DEFAULT_DUTY }; saved = false },
            stringResource(label), enabled = !actions.busy,
        )
    }

    Section(R.string.inbox_settings_enquiries, R.string.inbox_settings_enquiries_help)
    Duty(0, R.string.inbox_settings_in_charge, R.string.inbox_settings_default_admin)
    Duty(1, R.string.inbox_settings_backup, R.string.inbox_settings_default_director)

    Section(R.string.inbox_settings_urgent, R.string.inbox_settings_urgent_help)
    Duty(2, R.string.inbox_settings_in_charge, R.string.inbox_settings_default_admin)
    Duty(3, R.string.inbox_settings_backup, R.string.inbox_settings_default_director)

    Section(R.string.inbox_settings_questions, R.string.inbox_settings_questions_help)
    if (bands.isEmpty()) {
        InboxText(stringResource(R.string.inbox_settings_questions_off))
    } else {
        MbListCard {
            bands.forEachIndexed { i, band ->
                MbListRow(
                    primary = stringResource(R.string.inbox_settings_age_band, band.minimumYears.toString(), band.maximumYears.toString()),
                    showDivider = i < bands.lastIndex,
                    trailing = {
                        MbIconButton(
                            R.drawable.ic_x, stringResource(R.string.inbox_settings_remove_ages),
                            onClick = { bands = bands - band; saved = false }, enabled = !actions.busy,
                        )
                    },
                )
            }
        }
    }
    val added = addAgeBand(bands, from, to)
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s2), verticalAlignment = Alignment.Bottom) {
        MbTextField(from, { from = it.take(2) }, stringResource(R.string.inbox_settings_age_from), Modifier.weight(1f), kind = MbFieldKind.Number, enabled = !actions.busy)
        MbTextField(to, { to = it.take(2) }, stringResource(R.string.inbox_settings_age_to), Modifier.weight(1f), kind = MbFieldKind.Number, enabled = !actions.busy)
    }
    if (from.isNotBlank() && to.isNotBlank() && added == null) InboxText(stringResource(R.string.problem_validation_failed))
    MbButton(
        stringResource(R.string.inbox_settings_add_ages), { added?.let { bands = it; from = ""; to = ""; saved = false } },
        Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary, enabled = added != null && !actions.busy,
    )

    Section(R.string.inbox_settings_corrections, R.string.inbox_settings_corrections_help)
    MbSwitch(corrections, { corrections = it; saved = false }, stringResource(R.string.inbox_author_corrections), enabled = !actions.busy)

    if (saved) InboxText(stringResource(R.string.inbox_settings_saved))
    MbButton(stringResource(R.string.action_save), {
        val input = Settings(duties[0], duties[1], duties[2], duties[3], bands, corrections)
        actions.write { key -> membership.setSettings(input, key); saved = true }
    }, Modifier.fillMaxWidth(), enabled = !actions.busy, loading = actions.busy)
}

/** A section heading with one line saying what it decides. */
@Composable
private fun Section(@StringRes title: Int, @StringRes help: Int) {
    InboxHeading(title)
    BasicText(stringResource(help), style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2))
}

/** [bands] with the group "[from] to [to]" added, sorted; null when it is not two ages in order or overlaps one already there. */
internal fun addAgeBand(bands: List<AgeBand>, from: String, to: String): List<AgeBand>? {
    val first = from.trim().map { if (it.isDigit()) it.digitToInt().digitToChar() else it }.joinToString("").toIntOrNull() ?: return null
    val last = to.trim().map { if (it.isDigit()) it.digitToInt().digitToChar() else it }.joinToString("").toIntOrNull() ?: return null
    if (first < 0 || last < first) return null
    val all = (bands + AgeBand(first, last)).sortedBy { it.minimumYears }
    return all.takeUnless { it.zipWithNext().any { (a, b) -> a.maximumYears >= b.minimumYears } }
}

internal fun parseStudentAges(input: String): List<AgeBand>? {
    if (input.isBlank()) return emptyList()
    val asciiDigits = input.map { c ->
        if (c.isDigit()) c.digitToInt().digitToChar() else c
    }.joinToString("")
    val ranges = asciiDigits.split(',', '،').map { range ->
        val parts = range.split('-')
        if (parts.size != 2) return null
        val first = parts[0].trim().toIntOrNull() ?: return null
        val last = parts[1].trim().toIntOrNull() ?: return null
        if (first < 0 || last < first || last == Int.MAX_VALUE) return null
        AgeBand(first, last)
    }.sortedBy { it.minimumYears }
    return ranges.takeUnless { it.zipWithNext().any { (first, next) -> first.maximumYears >= next.minimumYears } }
}
