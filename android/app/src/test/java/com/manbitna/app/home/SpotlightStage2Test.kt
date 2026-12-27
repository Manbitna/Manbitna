package com.manbitna.app.home

import com.manbitna.api.inbox.generated.models.Selection
import com.manbitna.app.api.SpotlightAnswer
import com.manbitna.app.api.parseSpotlight
import com.manbitna.app.attendance.registerRowIndex
import com.manbitna.app.inbox.COMPOSE_ID
import com.manbitna.app.inbox.composeSelection
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File
import java.time.Instant

/** 044 stage 2 on Android, read from the shared contract fixtures (FR-009, FR-013, FR-014, FR-016, FR-017). Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class SpotlightStage2Test {
    private fun fixture(name: String): SpotlightAnswer {
        val dir = listOf(File("../../specs/044-spotlight/contracts/fixtures"), File("../specs/044-spotlight/contracts/fixtures")).first { it.isDirectory }
        return parseSpotlight(JSONObject(File(dir, name).readText()))
    }

    private fun first(name: String) = requireNotNull(spotlightRoute(requireNotNull(fixture(name).rows.first().target)))

    @Test fun partsChoicesAndValidUntilAreReadAsTheServerWroteThem() {
        val answer = fixture("spotlight-date-year.json")
        assertTrue(answer.rows.isEmpty())
        val part = answer.parts.single()
        assertEquals("date", part.kind)
        assertEquals("جدول أحمد", part.without)
        assertEquals("أيّ سنة تقصد؟", part.problem)
        assertEquals(listOf("جدول أحمد 2026-01-02", "جدول أحمد 2027-01-02"), part.choices.map { it.q })
        assertEquals("2026-12-22T23:00:00+00:00", answer.validUntil)

        val plain = fixture("spotlight-payment-amount.json")
        assertNull(plain.parts.single().problem)
        assertNull(plain.validUntil)
        assertTrue(fixture("spotlight-pupil-message.json").parts.isEmpty())
    }

    @Test fun everyStage2TargetOpensItsPageWithItsValues() {
        assertEquals(
            SchoolRoute(
                SchoolPage.Register, "5e550000-0000-4000-8000-000000000001",
                prefill = mapOf("date" to "2026-12-21", "student" to "5a1c0000-0000-4000-8000-000000000001", "mark" to "absent"),
            ),
            first("spotlight-dated-attendance.json"),
        )
        assertEquals(
            SchoolRoute(SchoolPage.SubjectWeek, "5a1c0000-0000-4000-8000-000000000002", "student", "2026-12-23"),
            first("spotlight-dated-timetable.json"),
        )
        assertEquals(SchoolRoute(SchoolPage.SessionCancellation, "5e550000-0000-4000-8000-000000000003", date = "2026-12-23"), first("spotlight-lesson-change.json"))
        val cover = fixture("spotlight-cover-and-absence.json").rows.map { requireNotNull(spotlightRoute(requireNotNull(it.target))) }
        assertEquals(
            listOf(
                SchoolRoute(SchoolPage.CoverOptions, "5e550000-0000-4000-8000-000000000003", "ab5e0000-0000-4000-8000-000000000001", "2026-12-23"),
                SchoolRoute(
                    SchoolPage.ReportTeacherAbsence, "57af0000-0000-4000-8000-000000000001", date = "2026-12-23",
                    prefill = mapOf("date" to "2026-12-23", "staff" to "57af0000-0000-4000-8000-000000000001", "staffName" to "أمينة سعدي"),
                ),
            ),
            cover,
        )
        val payment = first("spotlight-payment-amount.json")
        assertEquals(SchoolPage.RecordPayment, payment.page)
        assertEquals("9a7e0000-0000-4000-8000-000000000001", payment.id)
        assertEquals("5000", payment.prefill["amount"])
        val notice = first("spotlight-group-notice.json")
        assertEquals(SchoolPage.Inbox, notice.page)
        assertEquals(COMPOSE_ID, notice.id)
        assertTrue(notice.hasRequiredArguments())
    }

    @Test fun aTeachersTimetableWithADateOpensHerWeekAndWithoutOneHerRecord() {
        val record = com.manbitna.app.api.Target("staff_member", "s1", emptyMap(), "/x")
        assertEquals(SchoolRoute(SchoolPage.StaffDetail, "s1"), spotlightRoute(record))
        assertEquals(SchoolRoute(SchoolPage.SubjectWeek, "s1", "teacher", "2026-12-23"), spotlightRoute(record.copy(query = mapOf("date" to "2026-12-23"))))
    }

    @Test fun theCoverCoordinatorReportsAColleaguesAbsenceAsTheServerOffersIt() {
        val coordinator = SchoolAccess(role = "teacher", permissions = emptySet(), verifiedCoverCoordinator = true)
        assertTrue(coordinator.allows(SchoolPage.ReportTeacherAbsence))
        assertFalse(coordinator.copy(verifiedCoverCoordinator = false).allows(SchoolPage.ReportTeacherAbsence))
        assertTrue(SchoolAccess(role = "administrator", permissions = emptySet()).allows(SchoolPage.ReportTeacherAbsence))
        assertFalse(SchoolAccess(role = "finance_officer", permissions = setOf("tuition")).allows(SchoolPage.ReportTeacherAbsence))
    }

    @Test fun theComposerStartsWithTheGroupsAndRecipientsOrThePupilTheTargetNames() {
        val all = composeSelection(requireNotNull(fixture("spotlight-group-notice.json").rows.first().target).query)!!
        assertEquals(Selection.Mode.GROUPS, all.mode)
        assertEquals(setOf("6a0b0000-0000-4000-8000-000000000001", "6a0b0000-0000-4000-8000-000000000002"), all.groupIds)
        assertEquals(Selection.GroupRecipients.GUARDIANS, all.groupRecipients)

        val pupil = composeSelection(requireNotNull(fixture("spotlight-pupil-message.json").rows.first().target).query)!!
        assertEquals(Selection.Mode.PUPILS, pupil.mode)
        assertEquals(setOf("5a1c0000-0000-4000-8000-000000000002"), pupil.studentIds)

        assertNull(composeSelection(emptyMap()))
    }

    @Test fun anAnswerIsStaleFromTheSchoolMidnightItNames() {
        val midnight = "2026-12-22T23:00:00+00:00"
        assertFalse(spotlightStale(midnight, Instant.parse("2026-12-22T22:59:59Z")))
        assertTrue(spotlightStale(midnight, Instant.parse("2026-12-22T23:00:00Z")))
        assertFalse(spotlightStale(null, Instant.parse("2030-01-01T00:00:00Z")))
        assertFalse("an unreadable time never blocks a row", spotlightStale("tomorrow", Instant.now()))
    }

    @Test fun thePupilsRowIsFoundInEitherSection() {
        // band, progress, one banner, the unmarked heading, then a and b; the marked heading, then c.
        assertEquals(4, registerRowIndex("a", listOf("a", "b"), listOf("c"), scan = false, problem = false, banners = 1))
        assertEquals(7, registerRowIndex("c", listOf("a", "b"), listOf("c"), scan = false, problem = false, banners = 1))
        assertEquals(4, registerRowIndex("c", emptyList(), listOf("c"), scan = true, problem = false, banners = 0))
        assertNull(registerRowIndex("z", listOf("a"), listOf("c"), scan = false, problem = false, banners = 0))
    }

    @Test fun whatSpotlightPrefilledIsNotSavedWithTheStack() {
        val scope = navigationScope("session-a", "school-a", "membership-a", "director")
        val pay = SchoolRoute(SchoolPage.RecordPayment, "payer-a", prefill = mapOf("amount" to "5000"))
        val saved = SchoolNavigation(scope).push(pay).save()
        assertFalse(saved.contains("5000"))
        assertEquals(SchoolRoute(SchoolPage.RecordPayment, "payer-a"), SchoolNavigation.restore(scope, saved).current.route)
    }

    @Test fun aPushedRouteKeepsItsPrefillWhileTheStackLives() {
        val scope = navigationScope("session-a", "school-a", "membership-a", "director")
        val pay = SchoolRoute(SchoolPage.RecordPayment, "payer-a", prefill = mapOf("amount" to "5000"))
        val live = SchoolNavigation(scope).push(pay)
        assertEquals(pay, SchoolNavigation.restore(scope, live.save(), live).current.route)
        // A stack that moved on without it, or another account's, is read from what was saved.
        assertEquals(SchoolPage.Home, SchoolNavigation.restore(scope, SchoolNavigation(scope).save(), live).current.route.page)
    }
}
