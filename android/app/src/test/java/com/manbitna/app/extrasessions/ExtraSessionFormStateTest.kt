package com.manbitna.app.extrasessions

import com.manbitna.app.api.FreeTeacher
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.CheckFinding
import com.manbitna.app.api.CheckResult
import com.manbitna.app.api.ExtraSession
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.SessionType
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The add and edit form's own rules (FR-001, FR-002, FR-012, FR-014, FR-025); the check itself is the server's. */
class ExtraSessionFormStateTest {
    private val clear = CheckResult(emptyList(), listOf(NamedRef("r3", "غرفة 3")))
    private val blocked = CheckResult(listOf(CheckFinding("room_taken", "block", "غرفة 5 محجوزة", "room")), emptyList())
    private val warned = CheckResult(listOf(CheckFinding("pupil_overlap", "warn", "طالبان")), emptyList())

    private fun filled(office: Boolean = false, group: String? = "g1") = ExtraSessionFormState(office, lockedGroupId = group, date = "2026-12-16").apply {
        start = "13:30"
        end = "14:30"
        typeId = "ty1"
    }

    @Test fun aGroupFromTheRouteIsLockedAndPrefilled() {
        val form = ExtraSessionFormState(false, lockedGroupId = "g1", date = "2026-12-16")
        assertTrue(form.groupLocked)
        assertEquals("g1", form.groupId)
        assertFalse(ExtraSessionFormState(false).groupLocked)
    }

    @Test fun theCheckWaitsForACompleteWhenAndAType() {
        val form = filled()
        assertEquals("g1", form.checkInput()?.groupId)
        form.end = "13:00"
        assertNull("end before start", form.checkInput())
        form.end = "25:00"
        assertNull("not a time", form.checkInput())
        form.end = "14:30"
        form.typeId = null
        assertNull("no type yet", form.checkInput())
        assertNull("no group", filled(group = null).checkInput())
    }

    @Test fun aTeacherNeverSendsATeacher() {
        val form = filled().apply { teacherId = "t9" }
        assertNull(form.checkInput()?.teacherId)
        assertEquals("t9", filled(office = true).apply { teacherId = "t9" }.checkInput()?.teacherId)
    }

    @Test fun aBlockStopsTheFirstStepAndAWarningDoesNot() {
        val form = filled()
        form.check = blocked
        form.next()
        assertEquals(ExtraStep.When, form.step)
        form.check = warned
        form.next()
        assertEquals(ExtraStep.Why, form.step)
    }

    @Test fun theFormWaitsForTheCheckOnItsWay() {
        val form = filled().apply { check = clear; checking = true }
        assertFalse(form.canLeaveWhen)
    }

    @Test fun theDirectionPicksATeacherBetweenTheSteps() {
        val form = filled(office = true).apply { check = clear }
        form.next()
        assertEquals(ExtraStep.Teacher, form.step)
        form.next()
        assertEquals("no teacher chosen", ExtraStep.Teacher, form.step)
        assertFalse(form.canSubmit)
        form.teacherId = "t2"
        form.next()
        assertEquals(ExtraStep.Why, form.step)
        assertTrue(form.canSubmit)
        assertTrue(form.previous())
        assertEquals(ExtraStep.Teacher, form.step)
        assertTrue(form.previous())
        assertFalse("Back on the first step leaves the form", form.previous())
    }

    @Test fun noteAndReasonAreOptionalButBounded() {
        val form = filled().apply { check = clear }
        assertTrue(form.canSubmit)
        assertNull(form.input()?.note)
        assertNull(form.input()?.reason)
        form.note = "x".repeat(NOTE_MAX + 1)
        assertFalse(form.canSubmit)
        form.note = " أحضروا كرّاسة الإملاء. "
        form.reason = "x".repeat(REASON_MAX + 1)
        assertFalse(form.canSubmit)
        form.reason = ""
        assertEquals("أحضروا كرّاسة الإملاء.", form.input()?.note)
    }

    @Test fun onlyTheDirectionAddingSavesADraft() {
        assertFalse(filled().input(draft = true)!!.draft)
        assertTrue(filled(office = true).input(draft = true)!!.draft)
        assertFalse(ExtraSessionFormState(true, editingId = "s1", lockedGroupId = "g1", date = "2026-12-16").apply {
            start = "13:30"; end = "14:30"; typeId = "ty1"
        }.input(draft = true)!!.draft)
    }

    @Test fun aRefusalWithFindingsGoesBackToWhenAndKeepsTheValues() {
        val form = filled().apply { check = clear; step = ExtraStep.Why; note = "ملاحظة" }
        form.refused(ApiProblem(409, "extra_room_taken", "تعذّر الحفظ", check = blocked))
        assertEquals(ExtraStep.When, form.step)
        assertEquals(blocked, form.check)
        assertEquals("ملاحظة", form.note)
        form.step = ExtraStep.Why
        form.refused(ApiProblem(409, "extra_type_inactive", "x"))
        assertEquals(ExtraStep.Why, form.step)
    }

    @Test fun editingPrefillsAndTheServerDecidesIfItMayChange() {
        val s = ExtraSession(
            "s1", GroupRef("g1", "الأولى أ"), "2026-12-16", "13:30:00", "14:30:00", null, NamedRef("t1", "أمينة بوزيد"),
            SessionType("ty1", "حصة تعويضية", "makeup", true), "ملاحظة", "scheduled", "teacher", "أمينة بوزيد", editable = false,
        )
        val form = ExtraSessionFormState(false, editingId = "s1", lockedGroupId = "g1")
        assertFalse(form.prefilled)
        form.prefill(s)
        assertTrue(form.prefilled)
        assertEquals("13:30", form.start)
        assertNull("a teacher never names herself", form.teacherId)
        assertFalse(form.editable)
        form.check = clear
        assertFalse(form.canSubmit)
    }

    @Test fun anEditsCheckLeavesTheSessionItselfOut() {
        val form = ExtraSessionFormState(false, editingId = "s1", lockedGroupId = "g1", date = "2026-12-16").apply {
            start = "13:30"; end = "14:30"; typeId = "ty1"
        }
        assertEquals("s1", form.checkInput()?.sessionId)
        assertNull("the save names the session in its path", form.input()?.sessionId)
        assertNull(filled().checkInput()?.sessionId)
    }

    @Test fun findingsAreReadPerField() {
        val form = filled().apply { check = blocked }
        assertEquals(1, form.findings("room").size)
        assertTrue(form.findings("time").isEmpty())
    }

    /** 039 FR-014: the group's teacher is proposed until the person chooses, and again for another group. */
    @Test fun theGroupsTeacherIsProposedUntilOneIsChosen() {
        fun answer(id: String) = CheckResult(emptyList(), emptyList(), listOf(FreeTeacher("t9", "رشيد", true, null), FreeTeacher(id, "أمينة", true, null, groupTeacher = true)))
        val form = filled(office = true)
        form.answered(answer("t1"))
        assertEquals("t1", form.teacherId)
        form.answered(answer("t2"))
        assertEquals("another group, another teacher", "t2", form.teacherId)
        form.pickTeacher("t9")
        form.answered(answer("t1"))
        assertEquals("t9", form.teacherId)
        val hers = filled().apply { answered(answer("t1")) }
        assertNull("a teacher never names herself", hers.teacherId)
    }

    @Test fun aStartProposesAnEndOneHourLaterUntilTheEndIsPicked() {
        val form = ExtraSessionFormState(false, lockedGroupId = "g1", date = "2026-12-16")
        form.pickStart("14:00")
        form.pickStart("14:30")
        assertEquals("15:30", form.end)
        form.pickEnd("15:00")
        form.pickStart("15:15")
        assertEquals("15:00", form.end)
        assertTrue("the form says why it waits", form.timeReversed)
        assertFalse(form.canLeaveWhen)
        assertEquals("no end past midnight", "", ExtraSessionFormState(false).apply { pickStart("23:30") }.end)
    }
}
