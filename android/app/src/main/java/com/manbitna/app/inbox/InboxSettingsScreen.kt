package com.manbitna.app.inbox

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.AgeBand
import com.manbitna.api.inbox.generated.models.Role
import com.manbitna.api.inbox.generated.models.Settings
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbTextField

@Composable
internal fun InboxSettingsScreen(membership: InboxApi.Membership, modifier: Modifier, back: () -> Unit) {
    val actions = rememberInboxActions()
    InboxPage(R.string.inbox_settings, modifier, back) {
        InboxLoad(actions, { membership.settings() }) { initial, _ ->
            InboxSettingsForm(membership, initial, actions)
        }
    }
}

@Composable
private fun InboxSettingsForm(membership: InboxApi.Membership, initial: Settings, actions: InboxActions) {
    val duties = remember(initial) {
        mutableStateListOf(initial.officePrimary, initial.officeBackup, initial.urgentPrimary, initial.urgentBackup)
    }
    var selectedDuty by remember { mutableStateOf<Int?>(null) }
    var ages by remember(initial) { mutableStateOf(initial.studentQuestionAges.joinToString(", ") { "${it.minimumYears}-${it.maximumYears}" }) }
    var corrections by remember(initial) { mutableStateOf(initial.senderCorrections) }
    var saved by remember { mutableStateOf(false) }
    val labels = listOf(R.string.inbox_office_primary, R.string.inbox_office_backup,
        R.string.inbox_urgent_primary, R.string.inbox_urgent_backup)
    labels.forEachIndexed { index, label ->
        InboxChoice(stringResource(label), selected = selectedDuty == index) { selectedDuty = index }
    }
    selectedDuty?.let { duty ->
        InboxHeading(labels[duty])
        InboxChoice(stringResource(R.string.inbox_default_assignment), duties[duty] == null) {
            if (!actions.busy) { duties[duty] = null; saved = false }
        }
        InboxOptions(membership, "staff") { page ->
            page.staff.filter { it.role == Role.DIRECTOR || it.role == Role.ADMINISTRATOR }.forEach { option ->
                InboxChoice(option.label, duties[duty] == option.membershipId) {
                    if (!actions.busy) { duties[duty] = option.membershipId; saved = false }
                }
            }
        }
    }
    MbTextField(
        ages, { ages = it; saved = false }, stringResource(R.string.inbox_student_ages),
        kind = MbFieldKind.Ltr, help = stringResource(R.string.inbox_student_ages_hint), enabled = !actions.busy,
    )
    MbCheckbox(corrections, { corrections = it; saved = false }, stringResource(R.string.inbox_author_corrections), enabled = !actions.busy)
    val ranges = parseStudentAges(ages)
    if (ranges == null) InboxText(stringResource(R.string.problem_validation_failed))
    if (saved) InboxText(stringResource(R.string.inbox_settings_saved))
    InboxButton(R.string.action_save, ranges != null && !actions.busy) {
        val input = Settings(duties[0], duties[1], duties[2], duties[3], requireNotNull(ranges), corrections)
        actions.write { key -> membership.setSettings(input, key); saved = true }
    }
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
