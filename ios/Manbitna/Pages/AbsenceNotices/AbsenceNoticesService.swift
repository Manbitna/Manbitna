import Foundation
import PupilAbsences059

/// One version of a report (059), latest first in `AbsenceNotice.history`. The last three fields are for the office only.
struct AbsenceVersion: Equatable, Sendable, Decodable {
    var event: String
    var firstDay: String
    var lastDay: String
    var at: String
    var by: String
    var byName: String?
    var channel: String?
    var reason: String?
}

/// A family's report that a pupil will be absent (059). Days are inclusive. Port of Android `AbsenceNotice`.
struct AbsenceNotice: Equatable, Sendable, Identifiable, Decodable, CustomStringConvertible {
    /// The reasons, in the order of the sheet.
    static let categories = ["illness", "appointment", "family", "travel", "other"]

    var id: String
    var studentId: String
    var version: Int
    var firstDay: String
    var lastDay: String
    /// Health data (FR-013): the office and the pupil's guardians only. Nil once erased (FR-017).
    var category: String?
    var state: String
    var started: Bool?
    var canChange: Bool
    var canCancel: Bool
    var history: [AbsenceVersion]

    var hasStarted: Bool { started == true }

    /// Never the reason, so that no log or crash report holds it (FR-013).
    var description: String { "AbsenceNotice(\(id), \(version))" }
}

struct AbsenceNotices: Equatable, Sendable {
    var today: String
    var maxDays: Int
    var maxDaysAhead: Int
    var canReport: Bool
    var items: [AbsenceNotice]
}

/// The verified guardians of the pupil and the office; anyone else is refused (FR-012).
struct AbsenceNoticesService: Sendable {
    typealias Wire = PupilAbsences059.Components.Schemas

    let client: PupilAbsences059.Client
    let membershipId: String

    func list(_ studentId: String) async throws(APIError) -> AbsenceNotices {
        let page = try await API.run {
            try await client.listPupilAbsenceNotices(path: .init(membershipId: membershipId, studentId: studentId)).ok.body.json
        }
        return AbsenceNotices(
            today: page.today, maxDays: page.maxDays, maxDaysAhead: page.maxDaysAhead, canReport: page.canReport, items: page.items.map(AbsenceNotice.init)
        )
    }

    /// Sending the same `clientId` again adds nothing and answers with the report as it is.
    func report(_ studentId: String, clientId: String, days: (first: String, last: String), category: String, channel: String?) async throws(APIError) -> AbsenceNotice {
        let body = Wire.AbsenceReportInput(
            clientId: clientId, firstDay: days.first, lastDay: days.last, category: try Self.category(category), channel: channel.flatMap { .init(rawValue: $0) }
        )
        return AbsenceNotice(try await API.run {
            switch try await client.reportPupilAbsence(path: .init(membershipId: membershipId, studentId: studentId), body: .json(body)) {
            case .created(let answer): try answer.body.json
            case let other: try other.ok.body.json
            }
        })
    }

    func change(_ notice: AbsenceNotice, days: (first: String, last: String), category: String, reason: String?) async throws(APIError) -> AbsenceNotice {
        let body = Wire.AbsenceChangeInput(
            version: notice.version, firstDay: days.first, lastDay: days.last, category: try Self.category(category), reason: reason
        )
        return AbsenceNotice(try await API.run {
            try await client.changePupilAbsence(path: .init(membershipId: membershipId, noticeId: notice.id), body: .json(body)).ok.body.json
        })
    }

    func cancel(_ notice: AbsenceNotice, reason: String?) async throws(APIError) -> AbsenceNotice {
        AbsenceNotice(try await API.run {
            try await client.cancelPupilAbsence(
                path: .init(membershipId: membershipId, noticeId: notice.id), body: .json(.init(version: notice.version, reason: reason))
            ).ok.body.json
        })
    }

    private static func category(_ code: String) throws(APIError) -> Wire.Category {
        guard let category = Wire.Category(rawValue: code) else { throw .transport(.unrecognized) }
        return category
    }
}

extension AbsenceNotice {
    init(_ v: AbsenceNoticesService.Wire.AbsenceNotice) {
        self.init(
            id: v.id, studentId: v.studentId, version: v.version, firstDay: v.firstDay, lastDay: v.lastDay, category: v.category?.rawValue,
            state: v.state.rawValue, started: v.started, canChange: v.canChange, canCancel: v.canCancel,
            history: v.history.map {
                AbsenceVersion(
                    event: $0.event.rawValue, firstDay: $0.firstDay, lastDay: $0.lastDay, at: WireTime.string($0.at), by: $0.by.rawValue,
                    byName: $0.byName, channel: $0.channel?.rawValue, reason: $0.reason
                )
            }
        )
    }
}
