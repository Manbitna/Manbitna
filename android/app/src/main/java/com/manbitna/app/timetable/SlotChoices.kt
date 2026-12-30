package com.manbitna.app.timetable

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.NamedRef
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.grouped

/** Who and where a lesson can be: teachers first, the other employees apart (003 FR-026), and the rooms in use. */
data class SlotChoices(
    val teachers: List<NamedRef> = emptyList(),
    val others: List<NamedRef> = emptyList(),
    val rooms: List<NamedRef> = emptyList(),
) {
    /** With the lesson's own teacher even after they left, so that saving never clears them (FR-024). */
    @Composable
    fun teachers(current: NamedRef?): List<MbOption> =
        kept(teachers + others, current, R.string.choice_teacher_left) + options(teachers).grouped(stringResource(R.string.staff_other_employees), options(others))

    /** With the lesson's own room even when it is archived. */
    @Composable
    fun rooms(current: NamedRef?): List<MbOption> = kept(rooms, current, R.string.choice_room_archived) + options(rooms)

    private fun options(refs: List<NamedRef>) = refs.map { MbOption(it.id, it.name) }

    @Composable
    private fun kept(offered: List<NamedRef>, current: NamedRef?, label: Int): List<MbOption> =
        if (current == null || offered.any { it.id == current.id }) emptyList() else listOf(MbOption(current.id, stringResource(label, current.name)))
}
