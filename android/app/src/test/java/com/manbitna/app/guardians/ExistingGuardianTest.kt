package com.manbitna.app.guardians

import com.manbitna.api.students.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ConflictMatch
import com.manbitna.api.students.GuardianAttach
import com.manbitna.api.students.GuardianBrief
import com.manbitna.api.students.GuardianCandidate
import com.manbitna.api.students.GuardianDetail
import com.manbitna.api.students.GuardianLinkView
import com.manbitna.api.students.GuardianMerge
import com.manbitna.api.students.GuardianMergeReview
import com.manbitna.api.students.GuardianSummary
import com.manbitna.api.students.LinkFlags
import com.manbitna.api.students.MergeChild
import com.manbitna.api.students.Relationship
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentStatus
import com.manbitna.app.students.FakeStudentsApi
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** One record per parent (002 FR-025, FR-026): linking the one who exists, and merging a copy, once. */
class ExistingGuardianTest {
    private val offline = ApiResult.Err(ApiProblem(title = "لا اتصال", status = 0, code = "network_error"))
    private fun pupil(vararg guardians: GuardianLinkView) =
        StudentDetail("s-1", "p-1", "S1", status = StudentStatus.Enrolled, guardians = guardians.toList())

    @Test
    fun theHolderOfTheNumberIsLinkedInsteadOfASecondPerson() {
        val sent = mutableListOf<GuardianAttach>()
        val api = object : FakeStudentsApi() {
            override fun addStudentGuardian(membershipId: String, studentId: String, request: GuardianAttach): ApiResult<StudentDetail> {
                sent += request
                return if (request.guardianId != null) ApiResult.Ok(pupil()) else ApiResult.Err(
                    ApiProblem(
                        title = "الرقم مسجّل", status = 409, code = "phone_shared", needs = listOf("shared_phone"),
                        matches = listOf(ConflictMatch("guardian", "phone", guardian = GuardianSummary("g-1", "gp-1", "سامية"), guardianIndex = 0)),
                    ),
                )
            }
        }
        val state = AddGuardianState(api, "m-1", "s-1", canEnterPhone = true)
        assertNull(state.draft.relationship)
        state.edit { it.copy(nameAr = "ساميه", phone = "0555", relationship = Relationship.Mother) }
        state.submit()
        assertTrue(state.needsSharedPhone)
        state.link(state.problem!!.matches.single())
        assertEquals("g-1", sent.last().guardianId)
        assertNull(sent.last().newGuardian)
        assertNotNull(state.added)
        state.submit()
        assertEquals("nothing is sent after success", 2, sent.size)
    }

    @Test
    fun aLostAnswerIsLookedUpBeforeAddingAgain() {
        var posts = 0
        val api = object : FakeStudentsApi() {
            override fun addStudentGuardian(membershipId: String, studentId: String, request: GuardianAttach): ApiResult<StudentDetail> = offline.also { posts++ }
            override fun getStudent(membershipId: String, studentId: String): ApiResult<StudentDetail> =
                ApiResult.Ok(pupil(GuardianLinkView("l", "g-7", "gp-7", "سامية", null, Relationship.Mother, 1, "2026-12-01")))
        }
        val state = AddGuardianState(api, "m-1", "s-1", canEnterPhone = true)
        state.edit { it.copy(nameAr = "سامية", relationship = Relationship.Mother) }
        state.submit()
        assertEquals("لا اتصال", state.problem?.title)
        assertEquals("سامية", state.draft.nameAr)
        state.submit()
        assertEquals(1, posts)
        assertNotNull(state.added)
    }

    /** A school where the copy g-2 can be merged once. */
    private inner class Merging(val lose: Boolean = false, val differ: Boolean = false) : FakeStudentsApi() {
        val sent = mutableListOf<GuardianMerge>()
        var into: String? = null
        override fun listGuardianCandidates(membershipId: String, q: String?) =
            ApiResult.Ok(listOf(GuardianCandidate("gp-2", "g-2", "سامية"), GuardianCandidate("gp-1", "g-1", "سامية"), GuardianCandidate("p-9", null, "سامية")))
        override fun reviewGuardianMerge(membershipId: String, guardianId: String, into: String) = ApiResult.Ok(
            GuardianMergeReview(
                GuardianBrief("g-2", "سامية"), GuardianBrief("g-1", "سامية"),
                listOf(MergeChild("s-1", "ليلى", Relationship.Mother, LinkFlags(isPayer = true), shared = differ, flagsDiffer = differ)),
            ),
        )
        override fun mergeGuardian(membershipId: String, guardianId: String, request: GuardianMerge): ApiResult<GuardianDetail> {
            sent += request
            if (into != null) return ApiResult.Err(ApiProblem(title = "مدموج", status = 409, code = "guardian_merged"))
            into = request.intoGuardianId
            return if (lose) offline else ApiResult.Ok(GuardianDetail("g-1", "gp-1"))
        }
        override fun getGuardian(membershipId: String, guardianId: String): ApiResult<GuardianDetail> =
            ApiResult.Ok(GuardianDetail(guardianId, "gp-2", mergedInto = into?.let { GuardianBrief(it, "سامية") }))
    }

    @Test
    fun aMergeIsReviewedThenSentOnce() {
        val api = Merging(differ = true)
        val state = MergeGuardianState(api, "m-1", "g-2")
        state.search("سامية")
        assertEquals("never the copy itself, nor someone who is no guardian", listOf("g-1"), state.candidates.map { it.guardianId })
        state.choose(state.candidates.single())
        state.reason = "نسخة مكررة"
        assertFalse("the flags of a shared child are asked", state.ready)
        state.merge()
        assertTrue(api.sent.isEmpty())
        state.uniteFlags = true
        state.verified = true
        assertFalse("a checked document has a kind", state.ready)
        state.verified = false
        state.merge()
        state.merge()
        assertEquals(1, api.sent.size)
        assertEquals(true, api.sent.single().uniteFlags)
        assertNull(api.sent.single().verificationDocument)
        assertEquals("g-1", state.merged)
    }

    @Test
    fun aMergeWhoseAnswerIsLostIsDoneAndNotRepeated() {
        val api = Merging(lose = true)
        val state = MergeGuardianState(api, "m-1", "g-2")
        state.search("سامية")
        state.choose(state.candidates.single())
        state.reason = "نسخة مكررة"
        state.merge()
        assertEquals("g-1", state.merged)
        assertEquals(1, api.sent.size)
    }

    @Test
    fun aCopySomebodyMergedElsewhereIsRefused() {
        val api = Merging()
        val state = MergeGuardianState(api, "m-1", "g-2")
        state.search("سامية")
        state.choose(state.candidates.single())
        state.reason = "نسخة مكررة"
        api.into = "g-5"
        state.merge()
        assertNull(state.merged)
        assertEquals("guardian_merged", state.problem?.code)
    }
}
