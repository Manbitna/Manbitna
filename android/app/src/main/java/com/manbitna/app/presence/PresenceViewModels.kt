package com.manbitna.app.presence

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ProblemException
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.util.UUID

/** The arrival times a guardian may pick (FR-013). */
val ETA_MINUTES = listOf(15, 30, 60)

/** The three preset urgent reasons (FR-002), in the order the compose screen lists them. */
val URGENT_REASONS = listOf("teacherAbsent", "medicalEmergency", "programmeFinished")

const val NOTE_MAX = 280
const val MAX_SLOTS = 5

/** Shared loading, problem and run-once state of the presence screens. */
abstract class PresenceState {
    var busy by mutableStateOf(false)
        protected set
    var problem by mutableStateOf<ApiProblem?>(null)
        protected set

    fun local(code: String) {
        problem = ApiProblem(422, code, "")
    }

    protected suspend fun run(block: suspend () -> Unit): Boolean {
        if (busy) return false
        busy = true
        problem = null
        return try {
            block()
            true
        } catch (e: ProblemException) {
            problem = e.problem
            false
        } finally {
            busy = false
        }
    }
}

/** The guardian's request detail and answer (FR-013 to FR-017, FR-031). */
class GuardianRequestViewModel(private val api: PresenceApi, val requestId: String) : PresenceState() {
    var detail by mutableStateOf<PresenceDetail?>(null)
        private set
    var eta by mutableStateOf<Int?>(null)
    var otherName by mutableStateOf("")
    var otherRelationship by mutableStateOf("")
    var proposeDate by mutableStateOf<LocalDate?>(null)
    var proposeTime by mutableStateOf("")

    suspend fun load(): Boolean = run { detail = api.detail(requestId) }

    /** «أنا قادم/ة» with an arrival time; the time is required in the app (only the lock screen sends none). */
    suspend fun coming(): Boolean {
        val minutes = eta ?: return false.also { local("presence_eta_required") }
        return answer(PresenceAnswerInput("coming", etaMin = minutes))
    }

    suspend fun someoneElse(): Boolean {
        val name = otherName.trim()
        val relationship = otherRelationship.trim()
        val minutes = eta
        if (name.isEmpty() || name.length > 80 || relationship.isEmpty() || relationship.length > 40 || minutes == null) {
            local("presence_answer_kind_invalid")
            return false
        }
        return answer(PresenceAnswerInput("someoneElse", etaMin = minutes, otherName = name, otherRelationship = relationship))
    }

    suspend fun callMe(): Boolean = answer(PresenceAnswerInput("callMe"))

    suspend fun pickSlot(slotId: String): Boolean = answer(PresenceAnswerInput("slot", slotId = slotId))

    suspend fun propose(zone: ZoneId): Boolean {
        val at = slotStart(proposeDate, proposeTime, zone) ?: return false.also { local("presence_slots_invalid") }
        return answer(PresenceAnswerInput("propose", proposedAt = at))
    }

    private suspend fun answer(input: PresenceAnswerInput): Boolean = run { detail = api.answer(requestId, input) }
}

/** One slot being typed on the compose screen: a date and an `HH:MM` time in the school's zone. */
data class SlotDraft(val date: LocalDate? = null, val time: String = "", val durationMin: Int = 30)

/** The ISO instant of [date] at [time] (`HH:MM`) in [zone], or null when either is missing or malformed. */
fun slotStart(date: LocalDate?, time: String, zone: ZoneId): String? {
    date ?: return null
    val clock = runCatching { LocalTime.parse(time.trim()) }.getOrNull() ?: return null
    return date.atTime(clock).atZone(zone).toOffsetDateTime().toString()
}

/** The office compose screen: urgent with a preset reason, or a meeting with slots (FR-001 to FR-008). */
class OfficeComposeViewModel(
    private val api: PresenceApi,
    val studentId: String,
    /** Opened from a guardian row: only that guardian is ticked, while they are still linked (FR-022). */
    private val guardianId: String? = null,
) : PresenceState() {
    var urgency by mutableStateOf(URGENT)
        private set
    var page by mutableStateOf<PresenceRecipientPage?>(null)
        private set
    val selected = mutableStateListOf<String>()
    var reason by mutableStateOf<String?>(null)
    var note by mutableStateOf("")
    var subject by mutableStateOf("")
    var message by mutableStateOf("")
    var slotPolicy by mutableStateOf("slots")
    val slots = mutableStateListOf(SlotDraft())
    var replyBy by mutableStateOf<LocalDate?>(null)
    var confirmed by mutableStateOf(false)
    var sent by mutableStateOf<PresenceDetail?>(null)
        private set

    suspend fun load(next: String = urgency): Boolean {
        urgency = next
        return run {
            val loaded = api.recipients(studentId, next)
            page = loaded
            selected.clear()
            if (loaded.guardians.any { it.guardianId == guardianId }) selected.add(guardianId!!)
            else selected.addAll(loaded.guardians.filter { it.selected }.map { it.guardianId })
            confirmed = false
        }
    }

    fun toggle(guardianId: String) {
        if (!selected.remove(guardianId)) selected.add(guardianId)
        confirmed = false
    }

    /** No selected guardian can get a push: the office confirms before sending (FR-007, edge case). */
    val needsConfirmation: Boolean
        get() = page?.guardians.orEmpty().none { it.guardianId in selected && it.appActive }

    /** Local checks before the server's; null when the input can be sent. */
    fun invalid(zone: ZoneId): String? = when {
        urgency == URGENT && reason == null -> "presence_reason_required"
        urgency == URGENT && note.length > NOTE_MAX -> "presence_note_too_long"
        urgency == NON_URGENT && (subject.isBlank() || message.isBlank() || replyBy == null) -> "presence_fields_required"
        urgency == NON_URGENT && slotPolicy != "guardianProposes" &&
            (slots.isEmpty() || slots.size > MAX_SLOTS || slots.any { slotStart(it.date, it.time, zone) == null }) -> "presence_slots_invalid"
        needsConfirmation && !confirmed -> "presence_no_recipient"
        else -> null
    }

    fun input(zone: ZoneId): PresenceInput = if (urgency == URGENT) {
        PresenceInput(URGENT, selected.toList(), reason = reason, note = note.trim().ifEmpty { null }, confirmNoRecipient = confirmed)
    } else {
        PresenceInput(
            NON_URGENT, selected.toList(), subject = subject.trim(), message = message.trim(), slotPolicy = slotPolicy,
            slots = if (slotPolicy == "guardianProposes") emptyList()
            else slots.mapNotNull { s -> slotStart(s.date, s.time, zone)?.let { PresenceSlotInput(it, s.durationMin) } },
            replyBy = replyBy?.toString(), confirmNoRecipient = confirmed,
        )
    }

    suspend fun send(zone: ZoneId): Boolean {
        invalid(zone)?.let { local(it); return false }
        return run { sent = api.send(studentId, input(zone)) }
    }
}

/** The office tracking page of one pupil's request: answers, calls, reminder, hand-over, cancel and close (FR-021 to FR-026). */
class OfficeTrackingViewModel(
    private val api: PresenceApi,
    val requestId: String,
    private val newId: () -> String = { UUID.randomUUID().toString() },
) : PresenceState() {
    var detail by mutableStateOf<PresenceDetail?>(null)
        private set
    var reminded by mutableStateOf<Int?>(null)
        private set
    /** The call whose outcome is asked next. */
    var call by mutableStateOf<PresenceCall?>(null)
        private set
    private val callIds = mutableMapOf<String, String>()

    suspend fun load(): Boolean = run { detail = api.detail(requestId) }

    suspend fun remind(): Boolean = run { reminded = api.remind(requestId) }

    /** Logs the 004 contact attempt first (idempotent per guardian until it succeeds), then hands back the `tel:` URI. */
    suspend fun startCall(guardianId: String, dial: (String) -> Unit): Boolean {
        val studentId = detail?.studentId ?: return false
        val clientId = callIds.getOrPut(guardianId, newId)
        return run {
            val started = api.startCall(studentId, guardianId, requestId, clientId)
            callIds.remove(guardianId)
            call = started
            started.tel?.let(dial)
        }
    }

    suspend fun outcome(outcome: String): Boolean {
        val attempt = call ?: return false
        return run {
            api.recordOutcome(attempt.attemptId, outcome)
            call = null
            detail = api.detail(requestId)
        }
    }

    fun skipOutcome() {
        call = null
    }

    suspend fun handover(input: PresenceHandoverInput): Boolean {
        if (input.collectorKind == "guardian" && input.guardianId == null ||
            input.collectorKind == "other" && input.collectorName.isNullOrBlank()
        ) return false.also { local("presence_collector_required") }
        return run { detail = api.handover(requestId, input) }
    }

    suspend fun cancel(reason: String): Boolean {
        val text = reason.trim()
        if (text.isEmpty() || text.length > NOTE_MAX) return false.also { local("presence_cancel_reason_required") }
        return run { detail = api.cancel(requestId, text) }
    }

    suspend fun close(): Boolean = run { detail = api.close(requestId) }
}

/** The group tracking page (FR-021, FR-022). */
class GroupTrackingViewModel(private val api: PresenceApi, val groupId: String) : PresenceState() {
    var group by mutableStateOf<PresenceGroup?>(null)
        private set

    suspend fun load(): Boolean = run { group = api.group(groupId) }
}

/** The 004 cancel confirmation's group request option (FR-009 to FR-011): ticked by default. */
class CoverPresenceOption(private val api: PresenceApi? = null) : PresenceState() {
    /** The cover desk loads it here; the session's cancellation gets it with its own preview. */
    var preview by mutableStateOf<PresenceGroupPreview?>(null)
    var ask by mutableStateOf(true)
    var waitingPlace by mutableStateOf("")

    suspend fun load(sessionId: String): Boolean = run { preview = api?.groupPreview(sessionId) }

    /** The body member the cancel sends: only once a preview was shown, so a failed preview never sends anything. */
    fun member(): Pair<Boolean, String?>? = preview?.let { ask to waitingPlace.trim().ifEmpty { null } }
}
