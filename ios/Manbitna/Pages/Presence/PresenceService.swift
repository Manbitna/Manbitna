import Attendance004
import Foundation
import Presence038

/// 038 guardian presence request on the phone (spec FR-013 to FR-031, FR-037; Android `presence/`). The school
/// decides every access (request handlers, linked guardians) and sends every label already translated; the app
/// only shows what it is sent and posts what the person chose.
typealias PresenceWire = Presence038.Components.Schemas

enum Presence {
    /// The child-specific item type a presence request is (005 FR-032); its id is the item's notice id.
    static let itemType = "presence_request"
    static let etas = [15, 30, 60]
    static let maxSlots = 5

    static func iso(_ day: LocalDate) -> String { String(format: "%04d-%02d-%02d", day.year, day.month, day.day) }

    /// The instant of `time` (`HH:MM`) on `day` in the school's zone; nil for a time that cannot be read.
    static func instant(day: LocalDate, time: String, zone: String?) -> Date? {
        let parts = time.split(separator: ":")
        guard parts.count == 2, let hour = Int(parts[0]), let minute = Int(parts[1]), (0..<24).contains(hour), (0..<60).contains(minute)
        else { return nil }
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = zone.flatMap(TimeZone.init(identifier:)) ?? .current
        return calendar.date(from: DateComponents(year: day.year, month: day.month, day: day.day, hour: hour, minute: minute))
    }

    /// `10:42` in the school's zone and digits (history lines).
    static func clock(_ date: Date, zone: String?, digits: SchoolDigits) -> String {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = zone.flatMap(TimeZone.init(identifier:)) ?? .current
        let c = calendar.dateComponents([.hour, .minute], from: date)
        return digits.format(String(format: "%02d:%02d", c.hour ?? 0, c.minute ?? 0))
    }

    /// The pupil's family tab, where the office adds or verifies a guardian (048 FR-016).
    static func familyTab(studentId: String) -> SchoolRoute { SchoolRoute(.StudentRecord, id: studentId, relatedId: "guardians") }

    /// The page that shows a request: the guardian's detail, or the office's tracking (the page picks by role).
    static func route(requestId: String, access: SchoolAccess) -> SchoolRoute {
        SchoolRoute(.PresenceRequest, id: requestId)
    }
}

/// 038 FR-065: guardians a reminder reaches, and those to call instead; none reached means nothing was recorded.
struct PresenceReminder: Equatable, Sendable {
    var reminded: Int
    var unreachable: Int

    @MainActor func text(_ l10n: L10n, _ digits: SchoolDigits) -> String {
        digits.format(
            reminded == 0 ? l10n.t("presence-app-remind-nobody")
                : unreachable > 0 ? l10n.t("presence-app-reminded-some", String(reminded), String(unreachable))
                : l10n.t("presence-app-reminded", String(reminded))
        )
    }
}

protocol PresenceService: Sendable {
    func detail(_ requestId: String) async throws(APIError) -> PresenceWire.PresenceRequestDetail
    func answer(_ requestId: String, _ input: PresenceWire.AnswerInput) async throws(APIError) -> PresenceWire.PresenceRequestDetail
    func recipients(studentId: String, urgency: PresenceWire.Urgency) async throws(APIError) -> PresenceWire.RecipientPreviewPage
    func send(studentId: String, _ input: PresenceWire.PresenceRequestInput) async throws(APIError) -> PresenceWire.PresenceRequestDetail
    func remind(_ requestId: String) async throws(APIError) -> PresenceReminder
    func handOver(_ requestId: String, _ input: PresenceWire.HandoverInput) async throws(APIError) -> PresenceWire.PresenceRequestDetail
    func cancel(_ requestId: String, reason: String) async throws(APIError) -> PresenceWire.PresenceRequestDetail
    func close(_ requestId: String) async throws(APIError) -> PresenceWire.PresenceRequestDetail
    func group(_ groupId: String) async throws(APIError) -> PresenceWire.GroupTracking
    /// Starts a 004 contact attempt linked to the request (FR-024); returns the attempt and its `tel:` link.
    func startCall(requestId: String, studentId: String, guardianId: String, clientId: String) async throws(APIError) -> (attemptId: String, tel: String?)
    /// The 004 outcome of that attempt (`reached`, `no_answer`, `wrong_number`, `left_message`).
    func recordCallOutcome(attemptId: String, outcome: String) async throws(APIError)
}

struct LivePresenceService: PresenceService {
    let api: API
    let membershipId: String

    private var client: Presence038.Client { api.presence }

    func detail(_ requestId: String) async throws(APIError) -> PresenceWire.PresenceRequestDetail {
        let (client, m) = (client, membershipId)
        return try await API.run {
            try await client.getPresenceRequest(path: .init(membershipId: m, requestId: requestId)).ok.body.json
        }
    }

    func answer(_ requestId: String, _ input: PresenceWire.AnswerInput) async throws(APIError) -> PresenceWire.PresenceRequestDetail {
        let (client, m) = (client, membershipId)
        return try await API.run {
            try await client.answerPresenceRequest(path: .init(membershipId: m, requestId: requestId), body: .json(input)).created.body.json
        }
    }

    func recipients(studentId: String, urgency: PresenceWire.Urgency) async throws(APIError) -> PresenceWire.RecipientPreviewPage {
        let (client, m) = (client, membershipId)
        return try await API.run {
            try await client.presenceRecipientPreview(
                path: .init(membershipId: m, studentId: studentId), query: .init(urgency: urgency)
            ).ok.body.json
        }
    }

    func send(studentId: String, _ input: PresenceWire.PresenceRequestInput) async throws(APIError) -> PresenceWire.PresenceRequestDetail {
        let (client, m) = (client, membershipId)
        return try await API.run {
            try await client.sendPresenceRequest(path: .init(membershipId: m, studentId: studentId), body: .json(input)).created.body.json
        }
    }

    func remind(_ requestId: String) async throws(APIError) -> PresenceReminder {
        let (client, m) = (client, membershipId)
        return try await API.run {
            let told = try await client.remindPresenceRequest(path: .init(membershipId: m, requestId: requestId)).accepted.body.json
            return PresenceReminder(reminded: told.reminded, unreachable: told.unreachable ?? 0)
        }
    }

    func handOver(_ requestId: String, _ input: PresenceWire.HandoverInput) async throws(APIError) -> PresenceWire.PresenceRequestDetail {
        let (client, m) = (client, membershipId)
        return try await API.run {
            try await client.handOverPresenceRequest(path: .init(membershipId: m, requestId: requestId), body: .json(input)).created.body.json
        }
    }

    func cancel(_ requestId: String, reason: String) async throws(APIError) -> PresenceWire.PresenceRequestDetail {
        let (client, m) = (client, membershipId)
        return try await API.run {
            try await client.cancelPresenceRequest(
                path: .init(membershipId: m, requestId: requestId), body: .json(.init(reason: reason))
            ).created.body.json
        }
    }

    func close(_ requestId: String) async throws(APIError) -> PresenceWire.PresenceRequestDetail {
        let (client, m) = (client, membershipId)
        return try await API.run {
            try await client.closePresenceRequest(path: .init(membershipId: m, requestId: requestId)).created.body.json
        }
    }

    func group(_ groupId: String) async throws(APIError) -> PresenceWire.GroupTracking {
        let (client, m) = (client, membershipId)
        return try await API.run {
            try await client.getPresenceGroup(path: .init(membershipId: m, groupId: groupId)).ok.body.json
        }
    }

    func startCall(requestId: String, studentId: String, guardianId: String, clientId: String) async throws(APIError) -> (attemptId: String, tel: String?) {
        let data = try await api.sendJSON(
            .post, path: "/m/\(membershipId)/students/\(studentId)/contact-attempts",
            json: ["client_id": clientId, "guardian_id": guardianId, "purpose": "presence_request", "presence_request_id": requestId],
            operationID: "startContactAttempt"
        )
        struct Started: Decodable {
            struct Attempt: Decodable { var id: String }
            var attempt: Attempt
            var tel: String?
        }
        guard let started = try? JSONDecoder().decode(Started.self, from: data) else { throw .transport(.unrecognized) }
        return (started.attempt.id, started.tel)
    }

    func recordCallOutcome(attemptId: String, outcome: String) async throws(APIError) {
        guard let value = Attendance004.Components.Schemas.ContactOutcome(rawValue: outcome) else { throw .transport(.unrecognized) }
        let (client, m) = (api.attendance, membershipId)
        _ = try await API.run {
            try await client.recordContactOutcome(path: .init(membershipId: m, attemptId: attemptId), body: .json(.init(outcome: value))).ok
        }
    }
}
