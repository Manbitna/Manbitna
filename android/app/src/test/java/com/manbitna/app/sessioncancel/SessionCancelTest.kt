package com.manbitna.app.sessioncancel

import app.cash.paparazzi.DeviceConfig
import app.cash.paparazzi.Paparazzi
import com.android.resources.Density as ResourceDensity
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ProblemException
import com.manbitna.app.home.SchoolAccess
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute
import com.manbitna.app.home.attentionRoutes
import com.manbitna.app.home.staffAlertRoute
import com.manbitna.app.presence.PresenceGroupPreview
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbStyle
import com.manbitna.app.ui.theme.MbTheme
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

private val soon = SessionCancelPreview(
    sessionId = "s1", revision = "r1", sessionLabel = "الأولى أ · الإثنين 14 ديسمبر · 14:00–15:00", teacherName = "أمينة بوزيد",
    canCancel = true, noticeOffered = true, noticeTicked = true, guardianCount = 18,
    noticePreview = "أُلغيت حصة «الأولى أ»\nأُلغيت حصة يوم الإثنين 14 ديسمبر من 14:00 إلى 15:00.",
    callOffered = true, callTicked = true, call = PresenceGroupPreview(12, 18, 3, emptyList(), "نرجو حضوركم لاستلام أبنائكم."),
)

private class FakeApi(var next: SessionCancelPreview = soon) : SessionCancelApi {
    val sent = mutableListOf<SessionCancelInput>()
    var refuse: ApiProblem? = null
    var seen = 0
    override suspend fun preview(sessionId: String) = next
    override suspend fun cancel(sessionId: String, input: SessionCancelInput): String? {
        sent += input
        refuse?.let { throw ProblemException(it) }
        next = next.copy(cancelled = true, canCancel = false, canRestore = true)
        return "g1".takeIf { input.callGuardians }
    }
    override suspend fun restore(sessionId: String) { next = soon }
    override suspend fun callGuardians(sessionId: String, waitingPlace: String?): String? = "g2"
    override suspend fun seen(sessionId: String) { seen++ }
}

/** 038 FR-047 to FR-061 on the phone. Fictional data. */
class SessionCancelTest {
    @get:Rule
    val paparazzi = Paparazzi(deviceConfig = DeviceConfig.PIXEL_5.copy(locale = "ar", softButtons = false), maxPercentDifference = 1.5)

    @Test fun aReasonIsAskedForThenTheChoicesAreSentAndThePageShowsTheResult() = runBlocking {
        val api = FakeApi()
        val vm = SessionCancelViewModel(api, "s1", office = true)
        assertTrue(vm.load())
        assertNull(vm.cancel())
        assertEquals(R.string.session_cancel_reason_required, vm.reasonError)
        vm.reason = "other"
        vm.reasonText = " x "
        vm.cancel()
        assertEquals(R.string.session_cancel_reason_text, vm.reasonError)
        assertTrue(api.sent.isEmpty())

        vm.reasonText = " عطل في الكهرباء "
        vm.call.waitingPlace = " "
        assertEquals("g1", vm.cancel())
        val sent = api.sent.single()
        assertEquals(listOf("r1", "other", "عطل في الكهرباء", null), listOf(sent.revision, sent.reason, sent.reasonText, sent.waitingPlace))
        assertTrue(sent.notifyFamilies && sent.callGuardians)
        assertTrue(vm.preview!!.cancelled)
        assertEquals(R.string.session_cancel_done, vm.done)
        assertEquals("the direction saw it", 1, api.seen)
        vm.restore()
        assertFalse(vm.preview!!.cancelled)
    }

    @Test fun aLostConnectionKeepsTheSameConfirmAndAChangedLessonReloadsIt() = runBlocking {
        val api = FakeApi()
        val vm = SessionCancelViewModel(api, "s1", office = false)
        vm.load()
        vm.reason = "tooFewPupils"
        api.refuse = ApiProblem(0, "network", "")
        vm.cancel()
        api.refuse = ApiProblem(409, "session_changed", "تغيّرت هذه الحصة")
        api.next = soon.copy(revision = "r2")
        vm.cancel()
        assertEquals("a retry is the same confirm", api.sent[0].cancellationId, api.sent[1].cancellationId)
        assertEquals("session_changed", vm.problem?.code)
        assertEquals("tooFewPupils", vm.reason)
        api.refuse = null
        vm.cancel()
        assertEquals("r2", api.sent[2].revision)
        assertNotEquals(api.sent[1].cancellationId, api.sent[2].cancellationId)
        assertEquals("a teacher marks nothing seen", 0, api.seen)
    }

    @Test fun thePreviewIsReadAndNullsStayNull() {
        val p = parseSessionCancelPreview(
            JSONObject(
                """{"sessionId":"s1","revision":"r","sessionLabel":"ل","teacherName":null,"status":"cancelled","canCancel":false,"refusal":"ملغاة",
                "canRestore":true,"canCallGuardians":true,"reasonRequired":true,"noticeOffered":false,"noticeTicked":false,"guardianCount":2,"noticePreview":null,
                "callOffered":false,"callTicked":false,"officeWillBeAlerted":false,"openPresenceGroupId":null,
                "call":{"pupilCount":1,"recipientCount":2,"withoutAppCount":0,"excluded":[],"messagePreview":"م"}}""",
            ),
        )
        assertTrue(p.cancelled && p.canRestore && p.canCallGuardians && !p.canCancel)
        assertNull(p.teacherName)
        assertNull(p.openPresenceGroupId)
        assertEquals(2, p.call?.recipientCount)
        val json = sessionCancelJson(SessionCancelInput("c", "r", null, null, true, false, null))
        assertEquals(setOf("cancellationId", "revision", "notifyFamilies", "callGuardians"), json.keys().asSequence().toSet())
    }

    @Test fun theCardAndTheAlertOpenTheSession() {
        val teacher = SchoolAccess("teacher", emptyList())
        assertEquals(SchoolRoute(SchoolPage.Register, "s1"), staffAlertRoute("session", "s1", attentionRoutes, teacher::allows))
        assertEquals(SchoolRoute(SchoolPage.SessionCancellation, "s1"), staffAlertRoute("session_cancellation", "s1", attentionRoutes, teacher::allows))
        assertFalse(SchoolAccess("guardian", emptyList()).allows(SchoolPage.SessionCancellation))
    }

    @Test fun screen() {
        paparazzi.unsafeUpdateConfig(
            DeviceConfig.PIXEL_5.copy(
                locale = "ar", softButtons = false, screenWidth = 1170, screenHeight = 3600,
                density = ResourceDensity.XXHIGH, xdpi = 480, ydpi = 480,
            ),
        )
        val vm = SessionCancelViewModel(FakeApi(), "s1", office = true).apply { runBlocking { load() }; reason = "schoolCircumstance" }
        paparazzi.snapshot(name = "session_cancel_390_ar_light") {
            MbTheme(paletteId = "sidr", style = MbStyle.Waha, appearance = MbAppearance.Light, reducedMotion = true) {
                SessionCancelContent(vm, soon, onOpenGroup = {})
            }
        }
    }
}
