package com.manbitna.app.behaviour

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.inbox.inboxDate
import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/** The kind's icon (FR-005): thumbs-up, circle-alert, triangle-alert; always shown with its word. */
@DrawableRes
internal fun kindIcon(kind: String): Int = when (kind) {
    "praise" -> R.drawable.ic_thumbs_up
    "incident" -> R.drawable.ic_triangle_alert
    else -> R.drawable.ic_circle_alert
}

/** The kind's word where the API sends only the kind (lists); the sheet and the family copy use the school's label. */
@StringRes
internal fun kindWord(kind: String): Int = when (kind) {
    "praise" -> R.string.behaviour_kind_praise
    "incident" -> R.string.behaviour_kind_incident
    else -> R.string.behaviour_kind_concern
}

/** Whether a gendered phrase takes its feminine form: the API's `female`; null or `male` is masculine. */
internal fun feminine(gender: String?): Boolean = gender == "female"

/**
 * The note's state for its author and the direction (FR-024). [directorGender] words «اطّلعت المديرة» / «اطّلع
 * المدير»; lists do not carry it, so they read the masculine form.
 */
@StringRes
internal fun statusWord(status: String, directorGender: String? = null): Int = when (status) {
    "read_by_direction" -> R.string.behaviour_state_read_direction
    "acknowledged_by_direction" ->
        if (feminine(directorGender)) R.string.behaviour_state_acknowledged_direction_female else R.string.behaviour_state_acknowledged_direction_male
    "forwarded" -> R.string.behaviour_state_forwarded
    "opened" -> R.string.behaviour_state_opened
    "acknowledged" -> R.string.behaviour_state_acknowledged
    "replied" -> R.string.behaviour_state_replied
    "corrected" -> R.string.behaviour_state_corrected
    "withdrawn" -> R.string.behaviour_state_withdrawn
    else -> R.string.behaviour_state_sent
}

@StringRes
internal fun audienceWord(audience: String): Int = when (audience) {
    "direction" -> R.string.behaviour_audience_direction
    "guardians" -> R.string.behaviour_audience_guardians
    else -> R.string.behaviour_audience_both
}

/** The school's name, for the lock-screen line of a preview (FR-046). */
val LocalSchoolName = androidx.compose.runtime.staticCompositionLocalOf { "" }

/** «من المعلّمة …», or «من المديرة …» for a note its author wrote as director (FR-046). */
@Composable
internal fun signedBy(role: String?, gender: String?, name: String): String = stringResource(
    when {
        role == "director" -> if (feminine(gender)) R.string.behaviour_family_from_director_female else R.string.behaviour_family_from_director_male
        feminine(gender) -> R.string.behaviour_family_from_female
        else -> R.string.behaviour_family_from_male
    },
    // The strings take the name as their second argument.
    "", name,
)

/** Who withdrew the note, by role: the direction can withdraw a teacher's note (FR-046). */
@StringRes
internal fun withdrawnWord(role: String?, gender: String?): Int = when {
    role == "director" -> if (feminine(gender)) R.string.behaviour_family_withdrawn_director_female else R.string.behaviour_family_withdrawn_director_male
    feminine(gender) -> R.string.behaviour_family_withdrawn_female
    else -> R.string.behaviour_family_withdrawn_male
}

/** A server timestamp in the school's zone (the phone's when unknown), with the school's digits. */
@Composable
internal fun behaviourDate(at: String, timezone: String?): String = inboxDate(at, timezone ?: LocalMbDateSettings.current.zoneId.id)

/** A refusal in words: a lost assignment has its own line, anything else the school's own sentence. */
@Composable
internal fun behaviourProblemText(problem: ApiProblem): String =
    if (problem.status == 403) stringResource(R.string.behaviour_error_reach) else problemText(problem)

/**
 * A kind as a chip: icon and word, never colour alone (FR-005). Praise takes the school tint, concern a
 * neutral chip, incident the danger tint; never the attendance green or red for anything else.
 */
@Composable
internal fun KindChip(kind: String, label: String, modifier: Modifier = Modifier) {
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val (bg, fg) = kindTones(kind)
    Row(
        modifier
            .clip(RoundedCornerShape(space.radiusPill))
            .background(bg)
            .padding(horizontal = 10.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Icon(painterResource(kindIcon(kind)), contentDescription = null, tint = fg, modifier = Modifier.size(14.dp))
        BasicText(label, style = type.small.copy(color = fg), maxLines = 1)
    }
}

@Composable
private fun kindTones(kind: String): Pair<Color, Color> {
    val colors = LocalMbColors.current
    return when (kind) {
        "praise" -> colors.mainTint to colors.mainText
        "incident" -> colors.absent.copy(alpha = 0.12f) to colors.absent
        else -> colors.neutrals.sunken to colors.fg
    }
}

/** A motive as a small neutral tag (lists, family copy). */
@Composable
internal fun MotiveTag(label: String, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    BasicText(
        label,
        modifier
            .clip(RoundedCornerShape(space.radiusPill))
            .border(space.hair, colors.line, RoundedCornerShape(space.radiusPill))
            .padding(horizontal = 10.dp, vertical = 3.dp),
        style = LocalMbType.current.small.copy(color = colors.fg2),
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

/**
 * A selectable chip (kind, motive, filter): selected uses the school tint with main-colour text and outline,
 * never black (mockup notes); [danger] only for the incident kind.
 */
@Composable
internal fun SelectChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    @DrawableRes icon: Int? = null,
    danger: Boolean = false,
    role: Role = Role.Checkbox,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusControl)
    val accent = if (danger) colors.absent else colors.mainText
    val bg = when {
        !selected -> colors.raised
        danger -> colors.absent.copy(alpha = 0.12f)
        else -> colors.mainTint
    }
    Row(
        modifier
            .defaultMinSize(minHeight = space.touchTarget)
            .clip(shape)
            .background(bg)
            .border(space.hair, if (selected) accent else colors.neutrals.lineStrong, shape)
            .clickable(role = role, onClick = onClick)
            .semantics(mergeDescendants = true) { this.selected = selected }
            .padding(horizontal = space.s3, vertical = space.s1),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (icon != null) {
            Icon(painterResource(icon), contentDescription = null, tint = if (selected || danger) accent else colors.fg2, modifier = Modifier.size(17.dp))
        } else if (selected) {
            Icon(painterResource(R.drawable.ic_check), contentDescription = null, tint = accent, modifier = Modifier.size(15.dp))
        }
        BasicText(label, style = LocalMbType.current.body.copy(color = if (selected) accent else colors.fg))
    }
}

/** A tick box for picking pupils (group page, FR-004); [label] is the pupil's name for screen readers. */
@Composable
internal fun PupilTick(checked: Boolean, label: String, onToggle: () -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(4.dp)
    androidx.compose.foundation.layout.Box(
        Modifier
            .size(space.touchTarget)
            .clickable(role = Role.Checkbox, onClick = onToggle)
            .semantics {
                this.selected = checked
                contentDescription = label
            },
        contentAlignment = Alignment.Center,
    ) {
        androidx.compose.foundation.layout.Box(
            Modifier
                .size(22.dp)
                .clip(shape)
                .background(if (checked) colors.main else colors.raised)
                .border(space.hair, if (checked) colors.main else colors.neutrals.lineStrong, shape),
            contentAlignment = Alignment.Center,
        ) {
            if (checked) Icon(painterResource(R.drawable.ic_check), contentDescription = null, tint = colors.onMain, modifier = Modifier.size(16.dp))
        }
    }
}
