package com.manbitna.app.conversations

import com.manbitna.app.api.SegmentSpec
import org.junit.Assert.assertEquals
import org.junit.Test

/** 031 FR-013: chips, chip removal and select all of the group audience picker. */
class AudienceSelectionTest {
    private val groups = listOf("g1", "g2", "g3")
    private val staff = listOf("m1", "m2")

    @Test
    fun aFullyChosenClassSectionIsOneChip() {
        val audience = RoomAudience(groupGuardians = setOf("g1", "g2", "g3"), groupTeachers = setOf("g2"), committee = setOf("m2"))
        assertEquals(
            listOf(RoomAudience.Chip.AllGuardians, RoomAudience.Chip.Teachers("g2"), RoomAudience.Chip.Member("m2")),
            audience.chips(groups, staff),
        )
        assertEquals(5, audience.count)
    }

    @Test
    fun removingAChipClearsOnlyItsAudiences() {
        val audience = RoomAudience(allStaff = true, groupGuardians = setOf("g1", "g2", "g3"), groupTeachers = setOf("g1"))
        assertEquals(RoomAudience(allStaff = true, groupTeachers = setOf("g1")), audience.remove(RoomAudience.Chip.AllGuardians))
        assertEquals(RoomAudience(groupGuardians = setOf("g1", "g2", "g3"), groupTeachers = setOf("g1")), audience.remove(RoomAudience.Chip.AllStaff))
    }

    @Test
    fun selectAllAddsTheVisibleItemsThenClearsThem() {
        val some = RoomAudience.toggleAll(setOf("g1"), listOf("g1", "g2"))
        assertEquals(setOf("g1", "g2"), some)
        assertEquals(emptySet<String>(), RoomAudience.toggleAll(some, listOf("g1", "g2")))
        // A filtered list only touches what it shows.
        assertEquals(setOf("g3"), RoomAudience.toggleAll(setOf("g1", "g3"), listOf("g1")))
    }

    @Test
    fun segmentsKeepTheServerOrder() {
        val audience = RoomAudience(teachersOnly = true, groupGuardians = setOf("g2"), groupTeachers = setOf("g1"), committee = setOf("m1"))
        assertEquals(
            listOf(
                SegmentSpec("teachers_only"), SegmentSpec("group_teachers", groupId = "g1"),
                SegmentSpec("group_guardians", groupId = "g2"), SegmentSpec("committee_member", membershipId = "m1"),
            ),
            audience.segments(),
        )
    }
}
