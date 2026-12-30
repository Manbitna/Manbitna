package com.manbitna.app.presence

import com.manbitna.app.api.ApiProblem
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** 038 FR-002, FR-004, FR-007, FR-013, FR-024 to FR-026, FR-031: what the screens check before the server does. */
class PresenceViewModelTest {
    private val api = FakePresenceApi()
    private val algiers = ZoneId.of("Africa/Algiers")

    @Test fun comingNeedsAnArrivalTimeInTheApp() = runBlocking {
        val vm = GuardianRequestViewModel(api, "r1")
        assertFalse(vm.coming())
        assertEquals("presence_eta_required", vm.problem?.code)
        vm.eta = 30
        assertTrue(vm.coming())
        assertEquals(PresenceAnswerInput("coming", etaMin = 30), api.answers.single())
    }

    @Test fun someoneElseNeedsNameRelationshipAndTime() = runBlocking {
        val vm = GuardianRequestViewModel(api, "r1")
        vm.otherName = "يوسف بلقاسم"
        vm.eta = 15
        assertFalse(vm.someoneElse())
        vm.otherRelationship = " العم "
        assertTrue(vm.someoneElse())
        assertEquals(PresenceAnswerInput("someoneElse", 15, "يوسف بلقاسم", "العم"), api.answers.single())
    }

    @Test fun aProposedTimeIsTheSchoolsZone() = runBlocking {
        val vm = GuardianRequestViewModel(api, "r1")
        vm.proposeDate = LocalDate.of(2026, 12, 22)
        vm.proposeTime = "nope"
        assertFalse(vm.propose(algiers))
        vm.proposeTime = "10:30"
        assertTrue(vm.propose(algiers))
        assertEquals("2026-12-22T10:30+01:00", api.answers.single().proposedAt)
    }

    @Test fun lockScreenRepliesOnlyOnUrgentSendsFromAndroid12() {
        assertTrue(presenceQuickReplies("urgent_request_sent", 31))
        assertTrue(presenceQuickReplies("urgent_request_reminded", 34))
        assertFalse(presenceQuickReplies("urgent_request_sent", 30))
        assertFalse(presenceQuickReplies("urgent_request_escalated", 34))
        assertFalse(presenceQuickReplies("urgent_request_cancelled", 34))
        assertFalse(presenceQuickReplies(null, 34))
        assertEquals(PresenceAnswerInput("coming", source = "lockScreen"), quickReplyAnswer("presence.coming"))
        assertNull(quickReplyAnswer("presence.coming")?.etaMin)
        assertEquals("callMe", quickReplyAnswer("presence.call_me")?.kind)
        assertNull(quickReplyAnswer("presence.other"))
    }

    @Test fun composeStartsFromTheServersSelectionAndAsksToConfirmWithoutAnyApp() = runBlocking {
        val vm = OfficeComposeViewModel(api, "s1")
        assertTrue(vm.load())
        assertEquals(listOf("g1"), vm.selected.toList())
        assertEquals("presence_reason_required", vm.invalid(algiers))
        vm.reason = "medicalEmergency"
        assertNull(vm.invalid(algiers))
        vm.toggle("g1")
        vm.toggle("g2")
        assertTrue(vm.needsConfirmation)
        assertFalse(vm.send(algiers))
        assertEquals("presence_no_recipient", vm.problem?.code)
        vm.confirmed = true
        assertTrue(vm.send(algiers))
        val sent = api.sends.single()
        assertEquals(URGENT, sent.urgency)
        assertEquals(listOf("g2"), sent.recipientGuardianIds)
        assertTrue(sent.confirmNoRecipient)
    }

    @Test fun aGuardianRowTicksOnlyThatGuardianWhileLinked() = runBlocking {
        val fromRow = OfficeComposeViewModel(api, "s1", guardianId = "g2")
        fromRow.load()
        assertEquals(listOf("g2"), fromRow.selected.toList())
        val unlinked = OfficeComposeViewModel(api, "s1", guardianId = "g9")
        unlinked.load()
        assertEquals(listOf("g1"), unlinked.selected.toList())
    }

    @Test fun aMeetingNeedsItsFieldsAndValidSlots() = runBlocking {
        val vm = OfficeComposeViewModel(api, "s1")
        vm.load(NON_URGENT)
        assertEquals("presence_fields_required", vm.invalid(algiers))
        vm.subject = "حفظ إلياس"
        vm.message = "نقترح لقاءً لمناقشة الحفظ."
        vm.replyBy = LocalDate.of(2026, 12, 21)
        assertEquals("presence_slots_invalid", vm.invalid(algiers))
        vm.slots[0] = SlotDraft(LocalDate.of(2026, 12, 22), "09:00", 30)
        assertNull(vm.invalid(algiers))
        val input = vm.input(algiers)
        assertEquals("2026-12-22T09:00+01:00", input.slots.single().startsAt)
        assertEquals("2026-12-21", input.replyBy)
        vm.slotPolicy = "guardianProposes"
        assertTrue(vm.input(algiers).slots.isEmpty())
    }

    @Test fun aFailedCallKeepsItsIdSoTheRetryIsTheSameAttempt() = runBlocking {
        api.detail = officeDetail()
        val vm = OfficeTrackingViewModel(api, "r1", newId = { "id-${api.calls.size}" })
        vm.load()
        api.fail = ApiProblem(503, "unavailable", "")
        assertFalse(vm.startCall("g2") {})
        api.fail = null
        var dialled: String? = null
        assertTrue(vm.startCall("g2") { dialled = it })
        assertEquals(listOf("id-0", "id-0"), api.calls)
        assertEquals("tel:+213555000222", dialled)
        assertTrue(vm.outcome("reached"))
        assertNull(vm.call)
    }

    /** 038 FR-065: after a send the read back gets a second try; the page says «أُرسل الطلب.» meanwhile. */
    @Test fun theReadRightAfterASendIsTriedTwice() = runBlocking {
        api.failingReads = 1
        val sent = OfficeTrackingViewModel(api, "r1", justSent = true)
        assertTrue(sent.load())
        assertNull(sent.problem)
        api.failingReads = 2
        val stillDown = OfficeTrackingViewModel(api, "r1", justSent = true)
        assertFalse(stillDown.load())
        assertEquals(503, stillDown.problem?.status)
        api.failingReads = 1
        assertFalse("any other opening shows the error at once", OfficeTrackingViewModel(api, "r1").load())
    }

    @Test fun aReminderSaysWhomItReachedAndWhomItDidNot() = runBlocking {
        val vm = OfficeTrackingViewModel(api, "r1")
        api.reminder = PresenceReminder(1, 1)
        assertTrue(vm.remind())
        assertEquals(PresenceReminder(1, 1), vm.reminded)
    }

    @Test fun handOverAndCancelSayWhoAndWhy() = runBlocking {
        val vm = OfficeTrackingViewModel(api, "r1")
        assertFalse(vm.handover(PresenceHandoverInput("other", collectorName = " ")))
        assertFalse(vm.handover(PresenceHandoverInput("guardian")))
        assertTrue(vm.handover(PresenceHandoverInput("guardian", guardianId = "g1")))
        assertFalse(vm.cancel("  "))
        assertEquals("presence_cancel_reason_required", vm.problem?.code)
        assertTrue(vm.cancel("تلميذ خطأ"))
    }
}
