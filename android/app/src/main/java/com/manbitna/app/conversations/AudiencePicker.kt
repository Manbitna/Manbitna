package com.manbitna.app.conversations

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.ConversationOptionsResult
import com.manbitna.app.api.SegmentSpec
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.foldedContains
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/** The audiences chosen for a new group room (031 FR-004, FR-013): any mix of segments. */
internal data class RoomAudience(
    val allStaff: Boolean = false,
    val teachersOnly: Boolean = false,
    val groupTeachers: Set<String> = emptySet(),
    val groupGuardians: Set<String> = emptySet(),
    val committee: Set<String> = emptySet(),
) {
    /** One removable chip at the top of the picker. A fully chosen class section is one chip. */
    sealed interface Chip {
        data object AllStaff : Chip
        data object TeachersOnly : Chip
        data object AllGuardians : Chip
        data object AllTeachers : Chip
        data class Guardians(val id: String) : Chip
        data class Teachers(val id: String) : Chip
        data class Member(val id: String) : Chip
    }

    val count: Int get() =
        (if (allStaff) 1 else 0) + (if (teachersOnly) 1 else 0) + groupTeachers.size + groupGuardians.size + committee.size

    /** Segments in the order the server previews them (unchanged from the earlier sheet). */
    fun segments(): List<SegmentSpec> = buildList {
        if (allStaff) add(SegmentSpec("all_staff"))
        if (teachersOnly) add(SegmentSpec("teachers_only"))
        groupTeachers.sorted().forEach { add(SegmentSpec("group_teachers", groupId = it)) }
        groupGuardians.sorted().forEach { add(SegmentSpec("group_guardians", groupId = it)) }
        committee.sorted().forEach { add(SegmentSpec("committee_member", membershipId = it)) }
    }

    /** Chips in the picker's order: school, guardians, teachers, named staff. */
    fun chips(groupIds: List<String>, staffIds: List<String>): List<Chip> = buildList {
        if (allStaff) add(Chip.AllStaff)
        if (teachersOnly) add(Chip.TeachersOnly)
        val all = groupIds.toSet()
        if (all.isNotEmpty() && groupGuardians.containsAll(all)) add(Chip.AllGuardians)
        else groupIds.filter { it in groupGuardians }.forEach { add(Chip.Guardians(it)) }
        if (all.isNotEmpty() && groupTeachers.containsAll(all)) add(Chip.AllTeachers)
        else groupIds.filter { it in groupTeachers }.forEach { add(Chip.Teachers(it)) }
        staffIds.filter { it in committee }.forEach { add(Chip.Member(it)) }
    }

    fun remove(chip: Chip): RoomAudience = when (chip) {
        Chip.AllStaff -> copy(allStaff = false)
        Chip.TeachersOnly -> copy(teachersOnly = false)
        Chip.AllGuardians -> copy(groupGuardians = emptySet())
        Chip.AllTeachers -> copy(groupTeachers = emptySet())
        is Chip.Guardians -> copy(groupGuardians = groupGuardians - chip.id)
        is Chip.Teachers -> copy(groupTeachers = groupTeachers - chip.id)
        is Chip.Member -> copy(committee = committee - chip.id)
    }

    companion object {
        /** Select all when any visible item is missing, otherwise clear the visible ones. */
        fun toggleAll(set: Set<String>, visible: List<String>): Set<String> =
            if (set.containsAll(visible)) set - visible.toSet() else set + visible
    }
}

/** اختيار المستلمين: chosen chips on top, one search, sections by audience type (031 FR-013). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun RoomAudiencePicker(
    audience: RoomAudience,
    options: ConversationOptionsResult,
    onChange: (RoomAudience) -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    var query by remember { mutableStateOf("") }
    var expanded by remember { mutableStateOf(setOf<String>()) }
    val searching = query.isNotBlank()
    fun matches(label: String) = !searching || foldedContains(label, query.trim())

    val allStaffLabel = stringResource(R.string.conversations_seg_all_staff)
    val teachersOnlyLabel = stringResource(R.string.conversations_seg_teachers_only)
    val schoolRows = buildList {
        if (options.canTargetAllStaff) add("all_staff" to allStaffLabel)
        if (options.canTargetTeachersOnly) add("teachers_only" to teachersOnlyLabel)
    }.filter { matches(it.second) }
    val groups = options.groups.filter { matches(it.second) }
    val staff = options.staff.map { it.first to it.second }.filter { matches(it.second) }

    Column(verticalArrangement = Arrangement.spacedBy(sp.s3)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(sp.s2)) {
            BasicText(
                stringResource(R.string.conversations_room_segments),
                style = type.small.copy(color = colors.fg2, fontWeight = FontWeight.SemiBold),
                modifier = Modifier.weight(1f),
            )
            if (audience.count > 0) {
                BasicText(
                    stringResource(R.string.conversations_audience_chosen, digits.format(audience.count)),
                    style = type.caption.copy(color = colors.mainText, fontWeight = FontWeight.SemiBold),
                )
                BasicText(
                    stringResource(R.string.conversations_audience_clear_all),
                    style = type.caption.copy(color = colors.mainText),
                    modifier = Modifier
                        .clip(CircleShape)
                        .clickable(role = Role.Button) { onChange(RoomAudience()) }
                        .padding(horizontal = 6.dp, vertical = 6.dp),
                )
            }
        }

        val chips = audience.chips(options.groups.map { it.first }, options.staff.map { it.first })
        if (chips.isEmpty()) {
            BasicText(stringResource(R.string.conversations_audience_none), style = type.caption.copy(color = colors.fg2))
        } else {
            val guardiansOf = stringResource(R.string.conversations_seg_group_guardians)
            val teachersOf = stringResource(R.string.conversations_seg_group_teachers)
            val allClasses = stringResource(R.string.conversations_audience_all_classes)
            fun groupLabel(id: String) = options.groups.firstOrNull { it.first == id }?.second ?: id
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                chips.forEach { chip ->
                    val label = when (chip) {
                        RoomAudience.Chip.AllStaff -> allStaffLabel
                        RoomAudience.Chip.TeachersOnly -> teachersOnlyLabel
                        RoomAudience.Chip.AllGuardians -> "$guardiansOf · $allClasses"
                        RoomAudience.Chip.AllTeachers -> "$teachersOf · $allClasses"
                        is RoomAudience.Chip.Guardians -> "$guardiansOf · ${groupLabel(chip.id)}"
                        is RoomAudience.Chip.Teachers -> "$teachersOf · ${groupLabel(chip.id)}"
                        is RoomAudience.Chip.Member -> options.staff.firstOrNull { it.first == chip.id }?.second ?: chip.id
                    }
                    val removeLabel = stringResource(R.string.conversations_audience_remove, label)
                    Row(
                        modifier = Modifier
                            .heightIn(min = 30.dp)
                            .clip(CircleShape)
                            .background(colors.mainTint)
                            .border(sp.hair, colors.main.copy(alpha = 0.3f), CircleShape)
                            .clickable(role = Role.Button) { onChange(audience.remove(chip)) }
                            .semantics { contentDescription = removeLabel }
                            .padding(horizontal = 10.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        BasicText(label, style = type.caption.copy(color = colors.mainText, fontWeight = FontWeight.SemiBold), maxLines = 1)
                        Icon(painterResource(R.drawable.ic_x), null, tint = colors.mainText, modifier = Modifier.size(12.dp))
                    }
                }
            }
        }

        MbSearchField(
            query = query, onQueryChange = { query = it },
            label = stringResource(R.string.conversations_audience_search),
            clearLabel = stringResource(R.string.action_close), showsLabel = false,
        )

        if (schoolRows.isNotEmpty()) {
            PickerCard {
                BasicText(
                    stringResource(R.string.conversations_audience_school),
                    style = type.bodyStrong.copy(color = colors.fg),
                    modifier = Modifier.fillMaxWidth().padding(horizontal = sp.s3, vertical = 12.dp).semantics { heading() },
                )
                schoolRows.forEach { (id, label) ->
                    PickerHairline()
                    val on = if (id == "all_staff") audience.allStaff else audience.teachersOnly
                    PickerCheckRow(label, on) {
                        onChange(
                            when {
                                id == "all_staff" -> audience.copy(allStaff = !on, teachersOnly = false, committee = emptySet())
                                audience.allStaff -> audience
                                else -> audience.copy(teachersOnly = !on)
                            },
                        )
                    }
                }
            }
        }

        @Composable
        fun section(key: String, title: String, items: List<Pair<String, String>>, set: Set<String>, total: Int, selectAll: Boolean, update: (Set<String>) -> Unit) {
            val open = searching || key in expanded
            val visible = items.map { it.first }
            val allOn = set.containsAll(visible)
            PickerCard {
                Row(
                    modifier = Modifier.padding(horizontal = sp.s3, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(sp.s2),
                ) {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clickable(role = Role.Button) { expanded = if (key in expanded) expanded - key else expanded + key }
                            .semantics { heading() },
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(sp.s2),
                    ) {
                        Icon(
                            painterResource(if (open) R.drawable.ic_chevron_up else R.drawable.ic_chevron_down),
                            null, tint = colors.fg2, modifier = Modifier.size(15.dp),
                        )
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            BasicText(title, style = type.bodyStrong.copy(color = colors.fg))
                            BasicText(
                                stringResource(R.string.conversations_audience_of, digits.format(set.size), digits.format(total)),
                                style = type.caption.copy(color = if (set.isEmpty()) colors.fg2 else colors.mainText),
                            )
                        }
                        Spacer(Modifier.weight(1f))
                    }
                    if (selectAll) {
                        BasicText(
                            stringResource(if (allOn) R.string.conversations_audience_clear_all else R.string.conversations_audience_select_all),
                            style = type.caption.copy(color = colors.mainText, fontWeight = FontWeight.SemiBold),
                            modifier = Modifier
                                .heightIn(min = 30.dp)
                                .clip(CircleShape)
                                .background(colors.surface)
                                .border(sp.hair, colors.line, CircleShape)
                                .clickable(role = Role.Button) { update(RoomAudience.toggleAll(set, visible)) }
                                .padding(horizontal = 10.dp, vertical = 6.dp),
                        )
                    }
                }
                if (open) {
                    items.forEach { (id, label) ->
                        PickerHairline()
                        PickerCheckRow(label, id in set) { update(if (id in set) set - id else set + id) }
                    }
                }
            }
        }

        // Under «all staff», its parent: chosen with it, and not separately (054 FR-024).
        if (staff.isNotEmpty()) {
            val chosen = if (audience.allStaff) options.staff.map { it.first }.toSet() else audience.committee
            section("staff", stringResource(R.string.conversations_seg_committee), staff, chosen, options.staff.size, false) {
                if (!audience.allStaff) onChange(audience.copy(committee = it))
            }
        }
        if (groups.isNotEmpty()) {
            section("guardians", stringResource(R.string.conversations_audience_guardians), groups, audience.groupGuardians, options.groups.size, true) {
                onChange(audience.copy(groupGuardians = it))
            }
            section("teachers", stringResource(R.string.conversations_audience_teachers), groups, audience.groupTeachers, options.groups.size, true) {
                onChange(audience.copy(groupTeachers = it))
            }
        }
        if (searching && schoolRows.isEmpty() && groups.isEmpty() && staff.isEmpty()) {
            MbEmptyState(text = stringResource(R.string.conversations_search_empty), icon = R.drawable.ic_search)
        }
    }
}

@Composable
private fun PickerCard(content: @Composable ColumnScope.() -> Unit) {
    val colors = LocalMbColors.current
    val sp = LocalMbSpacing.current
    val shape = RoundedCornerShape(sp.radiusCard)
    Column(
        modifier = Modifier.fillMaxWidth().clip(shape).background(colors.raised).border(sp.hair, colors.line, shape),
        content = content,
    )
}

@Composable
private fun PickerHairline() {
    val sp = LocalMbSpacing.current
    Box(Modifier.padding(start = sp.s3).fillMaxWidth().height(sp.hair).background(LocalMbColors.current.line))
}

@Composable
private fun PickerCheckRow(label: String, selected: Boolean, onClick: () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val sp = LocalMbSpacing.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            // Inset tile so the selected fill reads as a deliberate shape inside the card, not a clipped band.
            .padding(horizontal = 6.dp, vertical = 2.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(if (selected) colors.mainTint.copy(alpha = 0.45f) else Color.Transparent)
            .clickable(role = Role.Checkbox, onClick = onClick)
            .semantics { this.selected = selected }
            .padding(horizontal = sp.s3 - 6.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(sp.s3),
    ) {
        if (selected) {
            Icon(painterResource(R.drawable.ic_circle_check), null, tint = colors.main, modifier = Modifier.size(18.dp))
        } else {
            Box(modifier = Modifier.size(17.dp).border(1.5.dp, colors.stone, CircleShape))
        }
        BasicText(label, style = (if (selected) type.bodyStrong else type.body).copy(color = colors.fg), modifier = Modifier.weight(1f))
    }
}
