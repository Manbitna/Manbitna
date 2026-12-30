package com.manbitna.app.guardians

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.ConflictMatch
import com.manbitna.api.students.GuardianCandidate
import com.manbitna.api.students.Relationship
import com.manbitna.app.R
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.theme.LocalMbSpacing

/** «الأبناء: ليلى، يوسف و2 غيرهم»: how the office recognises a parent, never by a number (002 FR-025). */
@Composable
fun childrenLine(names: List<String>, count: Int): String {
    if (names.isEmpty()) return stringResource(R.string.guardians_no_children)
    val line = stringResource(R.string.guardians_children_names, names.joinToString("، "))
    val more = count - names.size
    return if (more > 0) line + " " + LocalMbDigits.current.format(stringResource(R.string.guardians_children_more, more)) else line
}

/** A person of the school whose name matches what was typed, with «اختيار». */
@Composable
internal fun CandidateRow(candidate: GuardianCandidate, onPick: () -> Unit) {
    MbListRow(
        primary = candidate.displayName,
        secondary = if (candidate.guardianId != null) childrenLine(candidate.childrenNames, candidate.childrenCount) else stringResource(R.string.guardians_same_person),
        trailing = { MbButton(stringResource(R.string.guardians_pick), onPick, variant = MbButtonVariant.Tinted) },
        onClick = onPick,
    )
}

/** A guardian who already holds the typed number, with the button that links them in place of the new person. */
@Composable
internal fun GuardianMatchRow(match: ConflictMatch, relationship: Relationship?, loading: Boolean, onLink: () -> Unit) {
    val guardian = match.guardian ?: return
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s2)) {
        MbListRow(primary = guardian.displayName, secondary = childrenLine(guardian.childrenNames, guardian.childrenCount))
        if (match.guardianIndex != null) MbButton(
            stringResource(if (relationship in setOf(Relationship.Mother, Relationship.Grandmother, Relationship.Aunt)) R.string.students_link_same_person_female else R.string.students_link_same_person_male),
            onLink, Modifier.fillMaxWidth(), MbButtonVariant.Tinted, loading = loading,
        )
    }
}
