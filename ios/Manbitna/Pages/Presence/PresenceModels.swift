import Foundation
import Observation

// MARK: - Answers (FR-013, FR-014, FR-031)

/// The answers a guardian can send, built as the contract wants them. Validation stays at the school; these
/// only refuse what the screen must not send (an empty name, an arrival time outside 15/30/60).
enum PresenceAnswers {
    static func coming(eta: Int) -> PresenceWire.AnswerInput? {
        Presence.etas.contains(eta) ? .init(kind: .coming, etaMin: eta, source: .app) : nil
    }

    static func someoneElse(name: String, relationship: String, eta: Int) -> PresenceWire.AnswerInput? {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let relationship = relationship.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, name.count <= 80, !relationship.isEmpty, relationship.count <= 40, Presence.etas.contains(eta)
        else { return nil }
        return .init(kind: .someoneElse, etaMin: eta, otherName: name, otherRelationship: relationship, source: .app)
    }

    static let callMe = PresenceWire.AnswerInput(kind: .callMe, source: .app)

    static func slot(_ id: String) -> PresenceWire.AnswerInput { .init(kind: .slot, slotId: id, source: .app) }

    static func propose(_ at: Date) -> PresenceWire.AnswerInput { .init(kind: .propose, proposedAt: at, source: .app) }

    /// A lock-screen action (FR-031): «أنا قادم/ة» without an arrival time, or «اتصلوا بي». Nil for any other id.
    static func lockScreen(action: String) -> PresenceWire.AnswerInput? {
        switch action {
        case PresenceNotifications.comingAction: .init(kind: .coming, source: .lockScreen)
        case PresenceNotifications.callMeAction: .init(kind: .callMe, source: .lockScreen)
        default: nil
        }
    }
}

// MARK: - Compose (FR-001 to FR-008)

/// What the office fills in on the compose screen; `input` is nil while something required is missing.
struct PresenceDraft: Equatable {
    struct Slot: Equatable, Identifiable {
        var id = UUID()
        var day: LocalDate?
        /// `HH:MM`.
        var time = ""
        var durationMin = 30

        func startsAt(zone: String?) -> Date? { day.flatMap { Presence.instant(day: $0, time: time, zone: zone) } }
    }

    var urgency: PresenceWire.Urgency = .urgent
    var reason: PresenceWire.Reason?
    var note = ""
    var subject = ""
    var message = ""
    var slotPolicy: PresenceWire.SlotPolicy = .slots
    var slots: [Slot] = []
    var replyBy: LocalDate?
    var selected: Set<String> = []

    static let reasons: [PresenceWire.Reason] = [.teacherAbsent, .medicalEmergency, .programmeFinished]

    private static func trimmed(_ s: String) -> String { s.trimmingCharacters(in: .whitespacesAndNewlines) }

    var canAddSlot: Bool { slots.count < Presence.maxSlots }

    /// The school's time zone, for the slots' instants.
    var zone: String?

    var isComplete: Bool {
        switch urgency {
        case .urgent:
            return reason != nil && note.count <= 280
        case .nonUrgent:
            let needsSlots = slotPolicy != .guardianProposes
            return !Self.trimmed(subject).isEmpty && subject.count <= 120 && !Self.trimmed(message).isEmpty
                && message.count <= 2000 && replyBy != nil && (!needsSlots || !slots.isEmpty) && slots.count <= Presence.maxSlots
                && (!needsSlots || slots.allSatisfy { $0.startsAt(zone: zone) != nil && (5...180).contains($0.durationMin) })
        }
    }

    func input(confirmNoRecipient: Bool) -> PresenceWire.PresenceRequestInput? {
        guard isComplete else { return nil }
        let ids = selected.sorted()
        switch urgency {
        case .urgent:
            let note = Self.trimmed(note)
            return .init(
                urgency: .urgent, reason: reason, note: note.isEmpty ? nil : note,
                recipientGuardianIds: ids, confirmNoRecipient: confirmNoRecipient
            )
        case .nonUrgent:
            let slots = slotPolicy == .guardianProposes ? [] : self.slots
            return .init(
                urgency: .nonUrgent, subject: Self.trimmed(subject), message: Self.trimmed(message), slotPolicy: slotPolicy,
                slots: slots.compactMap { slot in slot.startsAt(zone: zone).map { .init(startsAt: $0, durationMin: slot.durationMin) } }, replyBy: replyBy.map(Presence.iso),
                recipientGuardianIds: ids, confirmNoRecipient: confirmNoRecipient
            )
        }
    }

    /// FR-007, 005 FR-030: nobody selected can get the alert in the app, so the office confirms first.
    func reachesNobody(_ guardians: [PresenceWire.RecipientPreview]) -> Bool {
        !guardians.contains { selected.contains($0.guardianId) && $0.appActive }
    }
}

// MARK: - Screen models

/// One request: the guardian's detail (answers) or the office's tracking (remind, hand-over, cancel, close).
@Observable @MainActor
final class PresenceRequestModel {
    private(set) var detail: PresenceWire.PresenceRequestDetail?
    private(set) var failure: APIError?
    private(set) var busy = false
    /// A short line after a write that worked: its Fluent id.
    private(set) var done: String?
    /// What the last reminder did.
    private(set) var reminder: PresenceReminder?

    let service: any PresenceService
    let requestId: String
    /// Opened by the send itself: the page says so even when the request cannot be read back yet.
    let justSent: Bool

    init(service: any PresenceService, requestId: String, justSent: Bool = false) {
        self.service = service
        self.requestId = requestId
        self.justSent = justSent
    }

    func load() async {
        await read(keepsQuiet: justSent && detail == nil)
        // Right after a send, one more try before the page says it could not be read.
        guard justSent, detail == nil, !Task.isCancelled else { return }
        try? await Task.sleep(for: .milliseconds(500))
        await read()
    }

    private func read(keepsQuiet: Bool = false) async {
        do throws(APIError) {
            let read = try await service.detail(requestId)
            guard !Task.isCancelled else { return }
            detail = read
            failure = nil
        } catch {
            if !Task.isCancelled && !keepsQuiet { failure = error }
        }
    }

    /// Runs one write; the detail it answers replaces the shown one. Returns whether it worked.
    @discardableResult
    func write(doneKey: String? = nil, _ call: @escaping () async throws(APIError) -> PresenceWire.PresenceRequestDetail?) async -> Bool {
        guard !busy else { return false }
        busy = true
        failure = nil
        done = nil
        reminder = nil
        defer { busy = false }
        do throws(APIError) {
            if let updated = try await call() { detail = updated } else { await load() }
            done = doneKey
            return true
        } catch {
            failure = error
            return false
        }
    }

    func answer(_ input: PresenceWire.AnswerInput) async -> Bool {
        let (service, id) = (service, requestId)
        return await write(doneKey: "presence-ios-answer-sent") { () async throws(APIError) in try await service.answer(id, input) }
    }

    func remind() async -> Bool {
        let (service, id) = (service, requestId)
        var told: PresenceReminder?
        let worked = await write { () async throws(APIError) in
            told = try await service.remind(id)
            return nil
        }
        if worked { reminder = told }
        return worked
    }

    func handOver(_ input: PresenceWire.HandoverInput) async -> Bool {
        let (service, id) = (service, requestId)
        return await write { () async throws(APIError) in try await service.handOver(id, input) }
    }

    func cancel(reason: String) async -> Bool {
        let (service, id) = (service, requestId)
        let reason = reason.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !reason.isEmpty, reason.count <= 280 else { return false }
        return await write { () async throws(APIError) in try await service.cancel(id, reason: reason) }
    }

    func close() async -> Bool {
        let (service, id) = (service, requestId)
        return await write { () async throws(APIError) in try await service.close(id) }
    }
}

extension PresenceWire.PresenceRequestDetail {
    var isOpen: Bool { state == .open }
    var isUrgent: Bool { urgency == .urgent }
    /// FR-015: the guardian may answer while the request is open.
    var answerable: Bool { isOpen && (canAnswer ?? true) }
}

/// The office's compose screen for one pupil: the recipients preview, then the send.
@Observable @MainActor
final class PresenceComposeModel {
    var draft = PresenceDraft()
    private(set) var preview: PresenceWire.RecipientPreviewPage?
    private(set) var failure: APIError?
    private(set) var sending = false
    /// The request just sent; the page then opens its tracking.
    private(set) var sent: PresenceWire.PresenceRequestDetail?

    let service: any PresenceService
    let studentId: String
    /// The guardian a record row asked for: selected alone on the first read, then the office may add others.
    private var guardianId: String?

    init(service: any PresenceService, studentId: String, urgency: PresenceWire.Urgency, guardianId: String? = nil) {
        self.service = service
        self.studentId = studentId
        self.guardianId = guardianId
        draft.urgency = urgency
    }

    /// The school's default selection for the urgency (FR-006): every attendance guardian, or the first one.
    func loadRecipients() async {
        do throws(APIError) {
            let read = try await service.recipients(studentId: studentId, urgency: draft.urgency)
            guard !Task.isCancelled else { return }
            preview = read
            draft.selected = Set(read.guardians.filter(\.selected).map(\.guardianId))
            if let chosen = guardianId, read.guardians.contains(where: { $0.guardianId == chosen }) {
                draft.selected = [chosen]
            }
            guardianId = nil
            failure = nil
        } catch {
            if !Task.isCancelled { failure = error }
        }
    }

    var reachesNobody: Bool { draft.reachesNobody(preview?.guardians ?? []) }

    func send(confirmNoRecipient: Bool) async {
        guard !sending, let input = draft.input(confirmNoRecipient: confirmNoRecipient) else { return }
        sending = true
        failure = nil
        defer { sending = false }
        do throws(APIError) {
            sent = try await service.send(studentId: studentId, input)
        } catch {
            failure = error
        }
    }
}

/// A group request (FR-021): counts and rows by what needs action, as the school orders them.
@Observable @MainActor
final class PresenceGroupModel {
    private(set) var group: PresenceWire.GroupTracking?
    private(set) var failure: APIError?

    let service: any PresenceService
    let groupId: String

    init(service: any PresenceService, groupId: String) {
        self.service = service
        self.groupId = groupId
    }

    func load() async {
        do throws(APIError) {
            let read = try await service.group(groupId)
            guard !Task.isCancelled else { return }
            group = read
            failure = nil
        } catch {
            if !Task.isCancelled { failure = error }
        }
    }
}

/// The count lines shown on top of tracking (FR-021), in the order of what needs action; zero counts are left out.
enum PresenceCounts {
    static func lines(_ c: PresenceWire.Counts, l10n: L10n) -> [String] {
        [
            ("presence-app-count-call-me", c.callMe), ("presence-app-count-no-guardian", c.noGuardian ?? 0),
            ("presence-app-count-not-reached", c.notReached),
            ("presence-app-count-no-answer", c.noAnswer), ("presence-app-count-coming", c.coming),
            ("presence-app-count-someone-else", c.someoneElse), ("presence-app-count-handed-over", c.handedOver),
        ]
        .filter { $0.1 > 0 }
        .map { l10n.t($0.0, String($0.1)) }
    }
}
