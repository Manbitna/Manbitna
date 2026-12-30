package com.manbitna.app.presence

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ProblemException

/** Fictional data only (constitution): the demo story's pupils and guardians. */
internal fun guardianDetail(answer: PresenceAnswer? = null, state: String = "open") = PresenceDetail(
    id = "r1", viewer = "guardian", studentId = "s1", studentName = "إلياس عمراني", title = "طلب حضور عاجل",
    urgency = URGENT, reasonLabel = "غياب الأستاذ وإلغاء الحصة", note = null, waitingPlace = "مكتب الإدارة",
    subject = null, message = null, slots = emptyList(), slotPolicy = null, replyBy = null, state = state,
    stateLabel = if (state == "open") "مفتوح" else "سُلِّم", sentAt = "2026-12-20T09:05:00Z", sentBy = "نبيلة حداد",
    groupId = null, escalated = false, myAnswer = answer,
    labels = PresenceLabels("أنا قادمة", "سيأتي شخص آخر", "اتصلوا بي", "ينتظر ردّكِ"),
    coGuardians = listOf(PresenceCoGuardian("زكرياء عمراني", "الأب", PresenceAnswer("coming", "قادم · خلال 15 د", etaMin = 15))),
    schoolPhone = "+213555000111", canAnswer = state == "open", recipients = emptyList(), counts = null, canCall = false,
    handover = null, cancelReason = null, history = emptyList(),
)

internal fun officeDetail() = guardianDetail().copy(
    viewer = "office", labels = null, coGuardians = emptyList(), schoolPhone = null, canAnswer = false, canCall = true,
    recipients = listOf(
        PresenceGuardianRow("g1", "لينا عمراني", "الأم", "coming", "قادمة · خلال 30 د", PresenceAnswer("coming", "قادمة · خلال 30 د", etaMin = 30), true, null),
        PresenceGuardianRow("g2", "زكرياء عمراني", "الأب", "notReached", "لم يصله إشعار", null, false, null),
        PresenceGuardianRow("g3", "يوسف بلقاسم", "العم", "someoneElse", "سيأتي: يوسف بلقاسم (العم)", PresenceAnswer("someoneElse", "سيأتي: يوسف بلقاسم (العم)", 30, "يوسف بلقاسم", "العم"), true, null),
    ),
    counts = PresenceCounts(1, 1, 0, 0, 1, 0, 2, 3),
    history = listOf(PresenceHistoryEvent("sent", "2026-12-20T09:05:00Z", "نبيلة حداد", "أُرسل الطلب إلى وليَّين")),
)

internal class FakePresenceApi : PresenceApi {
    var fail: ApiProblem? = null
    var detail = guardianDetail()
    val answers = mutableListOf<PresenceAnswerInput>()
    val sends = mutableListOf<PresenceInput>()
    val calls = mutableListOf<String>()
    val handovers = mutableListOf<PresenceHandoverInput>()
    var recipients = PresenceRecipientPage(
        "إلياس عمراني",
        listOf(
            PresenceRecipient("g1", "لينا عمراني", "الأم", selected = true, receivesAttendance = true, numberVerified = true, appActive = true),
            PresenceRecipient("g2", "زكرياء عمراني", "الأب", selected = false, receivesAttendance = false, numberVerified = true, appActive = false),
        ),
        10, null, "طلب عاجل: نرجو حضوركم إلى المدرسة",
    )

    private fun check() = fail?.let { throw ProblemException(it) }

    /** Detail reads that fail before one works. */
    var failingReads = 0
    override suspend fun detail(id: String): PresenceDetail {
        check()
        if (failingReads-- > 0) throw ProblemException(ApiProblem(503, "unavailable", ""))
        return detail
    }
    override suspend fun answer(id: String, input: PresenceAnswerInput): PresenceDetail {
        check(); answers += input; return detail
    }
    override suspend fun recipients(studentId: String, urgency: String) = check().let { recipients }
    override suspend fun send(studentId: String, input: PresenceInput): PresenceDetail {
        check(); sends += input; return detail
    }
    override suspend fun group(groupId: String) = throw NotImplementedError()
    var rows = emptyList<PresenceTrackingRow>()
    override suspend fun list(state: String) = check().let { rows }
    var reminder = PresenceReminder(2, 0)
    override suspend fun remind(id: String) = check().let { reminder }
    override suspend fun handover(id: String, input: PresenceHandoverInput): PresenceDetail {
        check(); handovers += input; return detail
    }
    override suspend fun cancel(id: String, reason: String) = check().let { detail }
    override suspend fun close(id: String) = check().let { detail }
    override suspend fun startCall(studentId: String, guardianId: String, requestId: String, clientId: String): PresenceCall {
        calls += clientId; check(); return PresenceCall("a1", "tel:+213555000222")
    }
    override suspend fun recordOutcome(attemptId: String, outcome: String) = check() ?: Unit
}
