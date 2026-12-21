package com.manbitna.app.behaviour

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import com.manbitna.app.R
import com.manbitna.app.api.BehaviourFamilyCopy
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException

/** The 005 item type of a behaviour note (FR-013). */
const val BEHAVIOUR_ITEM_TYPE = "behaviour_note"

/**
 * The guardian's copy behind a 005 child-specific item, or null when the item is not a behaviour note (404)
 * or cannot be read now: the caller then shows the generic notice. [noticeId] is the item's notice id.
 */
suspend fun loadFamilyNote(api: BehaviourNotesApi, noticeId: String): BehaviourFamilyCopy? = try {
    api.familyNote(noticeId)
} catch (e: CancellationException) {
    throw e
} catch (_: ProblemException) {
    null
}

/**
 * The family's view of a note (FR-016, FR-028, FR-029), drawn inside the 005 notice page, which keeps
 * opening, «أؤكّد الاطّلاع» and «ردّ خاص». Only this child; never other pupils, recipients or counts.
 * A correction shows «تصحيح مهم» with the first version under a disclosure; a withdrawn note is one line
 * with its reason.
 */
@Composable
fun FamilyNoteContent(copy: BehaviourFamilyCopy, timezone: String?, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(space.s2)) {
        copy.withdrawnReason?.let { reason ->
            Column(Modifier.fillMaxWidth().mbCard().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                BasicText(
                    stringResource(if (feminine(copy.authorGender)) R.string.behaviour_family_withdrawn_female else R.string.behaviour_family_withdrawn_male),
                    style = type.bodyStrong.copy(color = colors.fg2),
                )
                BasicText(reason, style = type.body.copy(color = colors.fg2))
            }
            return@Column
        }
        FamilyCopyCard(copy, timezone)
        val first = copy.versions.minByOrNull { it.version }
        if (copy.corrected && first != null && copy.versions.size > 1) {
            var open by rememberSaveable { mutableStateOf(false) }
            BasicText(
                stringResource(R.string.behaviour_family_history),
                Modifier.clickable(role = Role.Button) { open = !open }.padding(vertical = space.s2),
                style = type.bodyStrong.copy(color = colors.mainText),
            )
            if (open) {
                FamilyCopyCard(
                    copy.copy(
                        kind = first.kind,
                        kindLabel = stringResource(kindWord(first.kind)),
                        motiveLabels = first.motiveLabels,
                        text = first.text,
                        directionWord = null,
                        sentAt = first.at,
                        corrected = false,
                    ),
                    timezone,
                )
            }
        }
    }
}
