import Attendance004
import Foundation
import Scheduling003

// What the absence and cover pages read and write (004 US1, US2; port of Android `AttendanceApi` calls used by
// `absence/` and `cover/`). The pages and models only see the plain values below; `Live…Service` is the one
// place that knows the generated clients, so tests script the services instead.

/// A staff member as the absence pages name one (a teacher, an absent teacher).
struct AbsenceStaffRef: Equatable, Hashable, Sendable {
    var id: String
    var name: String
}

/// One row of the staff directory the office picks an absent teacher from.
struct AbsenceStaffChoice: Equatable, Hashable, Sendable, Identifiable {
    var id: String
    var name: String
    /// 003 `StaffKind`: `regular`, `occasional` or `external`.
    var kind: String
    var title: String?
    var endsOn: String?
}

/// 004 `Absence`. `status` is `reported`, `confirmed` or `withdrawn`.
struct AbsenceRecord: Equatable, Sendable, Identifiable {
    var id: String
    var staff: AbsenceStaffRef
    var startsAt: Date
    var endsAt: Date
    var reason: String?
    var status: String
    var reportedBy: String
    var onBehalf: Bool
    var enteredAfterStart: Bool
    var lateReason: String?
    var confirmedBy: String?
    var withdrawnReason: String?
    var affectedSessions: [CoverDeskItem]

    /// Something was hit and nothing waits for a decision any more.
    var allDecided: Bool { !affectedSessions.isEmpty && affectedSessions.allSatisfy { $0.decision != nil } }
}

/// 004 `DeskItem`: one session an absence affects, with its cover state.
/// `state` is `pending_confirmation`, `pending`, `assigned`, `cancelled` or `uncovered`.
struct CoverDeskItem: Equatable, Sendable, Identifiable {
    var sessionId: String
    var groupId = ""
    var groupLabel: String
    var sessionDate: String
    var startTime: String
    var endTime: String
    var roomName: String?
    var absenceId: String
    var absenceStatus: String
    var absentTeacher: AbsenceStaffRef
    var state: String
    var decision: CoverDecisionRecord?

    var id: String { "\(sessionId)/\(absenceId)" }
}

/// 004 `CoverDecision`. `kind` is `assigned`, `cancelled` or `uncovered`.
struct CoverDecisionRecord: Equatable, Sendable, Identifiable {
    var id: String
    var kind: String
    var note: String?
    var changeReason: String?
    var decidedBy: String?
    var decidedAt: Date?
    var substituteName: String?
}

/// 004 `Candidate`: a teacher who could cover. `overrideFlags` (`busy`, `outside_availability`) need a reason;
/// `blockedReasons` (`absent_themselves`, `confirmed_absence`, `not_active`) never can be chosen.
struct CoverCandidate: Equatable, Hashable, Sendable, Identifiable {
    var staffId: String
    var name: String
    var hasAccount: Bool
    /// A teacher (018 FR-002); the other employees come after them, in a group of their own (004 FR-006).
    var teaching = true
    var overrideFlags: [String]
    var blockedReasons: [String]

    var id: String { staffId }
}

struct CoverOptionsData: Equatable, Sendable {
    var free: [CoverCandidate]
    var override: [CoverCandidate]
    var blocked: [CoverCandidate]
    /// `reported` until the office confirms it: no decision before that (FR-042).
    var absenceStatus: String?
    /// A decision now needs `change_reason`: the session has started, or a decision is replaced (FR-011).
    var changeReasonRequired = false
    /// Cancelling is the direction's (038 FR-048), through its own confirmation.
    var canCancel = false
}

struct CoverDeskSnapshot: Equatable, Sendable {
    var date: String
    var items: [CoverDeskItem]
}

/// 004 `CoverDecisionRequest`.
struct CoverDecisionRequest: Equatable, Sendable {
    var absenceId: String
    var expectedDecisionId: String?
    var kind: String
    var substituteStaffId: String?
    var overrideReason: String?
    var note: String?
    var changeReason: String?
    var inviteEmail: String?
    var allowAnnouncements: Bool?
}

protocol AbsenceService: Sendable {
    func report(staffId: String?, startsAt: Date, endsAt: Date, reason: String?, lateReason: String?) async throws(APIError) -> AbsenceRecord
    func list(staffId: String?) async throws(APIError) -> [AbsenceRecord]
    func detail(id: String) async throws(APIError) -> AbsenceRecord
    func confirm(id: String) async throws(APIError) -> AbsenceRecord
    func withdraw(id: String, reason: String) async throws(APIError) -> AbsenceRecord
    /// The teacher's own report, while nobody confirmed it (FR-043); a nil reason removes it.
    func update(id: String, startsAt: Date, endsAt: Date, reason: String?) async throws(APIError) -> AbsenceRecord
}

protocol CoverService: Sendable {
    func desk(date: String?) async throws(APIError) -> CoverDeskSnapshot
    func options(sessionId: String) async throws(APIError) -> CoverOptionsData
    func history(sessionId: String) async throws(APIError) -> [CoverDecisionRecord]
    func decide(sessionId: String, request: CoverDecisionRequest) async throws(APIError) -> CoverDecisionRecord
}

protocol AbsenceStaffService: Sendable {
    /// The signed-in teacher's own staff record.
    func mine() async throws(APIError) -> AbsenceStaffRef
    func staff(id: String) async throws(APIError) -> AbsenceStaffRef
    /// The teachers, or the employees who do not teach (003 FR-026).
    func search(_ query: String, teachers: Bool) async throws(APIError) -> [AbsenceStaffChoice]
}

// MARK: - Live

private typealias Wire = Attendance004.Components.Schemas

private extension AbsenceRecord {
    init(_ a: Wire.Absence) {
        self.init(
            id: a.id, staff: AbsenceStaffRef(a.staff), startsAt: a.startsAt, endsAt: a.endsAt, reason: a.reason,
            status: a.status.rawValue, reportedBy: a.reportedBy, onBehalf: a.onBehalf,
            enteredAfterStart: a.enteredAfterStart, lateReason: a.lateReason, confirmedBy: a.confirmedBy,
            withdrawnReason: a.withdrawnReason, affectedSessions: (a.affectedSessions ?? []).map(CoverDeskItem.init)
        )
    }
}

private extension AbsenceStaffRef {
    init(_ s: Wire.StaffRef) {
        self.init(id: s.id, name: s.name)
    }
}

private extension CoverDeskItem {
    init(_ d: Wire.DeskItem) {
        self.init(
            sessionId: d.session.id, groupId: d.session.group.id, groupLabel: d.session.group.label, sessionDate: d.session.sessionDate,
            startTime: d.session.startTime, endTime: d.session.endTime, roomName: d.session.room?.name,
            absenceId: d.absenceId, absenceStatus: d.absenceStatus.rawValue, absentTeacher: AbsenceStaffRef(d.absentTeacher),
            state: d.state.rawValue, decision: d.decision.map(CoverDecisionRecord.init)
        )
    }
}

private extension CoverDecisionRecord {
    init(_ d: Wire.CoverDecision) {
        self.init(
            id: d.id, kind: d.kind.rawValue, note: d.note, changeReason: d.changeReason, decidedBy: d.decidedBy,
            decidedAt: d.decidedAt, substituteName: d.substitute?.name
        )
    }
}

private extension CoverCandidate {
    init(_ c: Wire.Candidate) {
        self.init(
            staffId: c.staffId, name: c.name, hasAccount: c.hasAccount, teaching: c.teaching ?? true,
            overrideFlags: (c.overrideFlags ?? []).map(\.rawValue), blockedReasons: (c.blockedReasons ?? []).map(\.rawValue)
        )
    }
}

struct LiveAbsenceService: AbsenceService {
    let client: Attendance004.Client
    let membershipId: String

    func report(staffId: String?, startsAt: Date, endsAt: Date, reason: String?, lateReason: String?) async throws(APIError) -> AbsenceRecord {
        let body = Wire.AbsenceCreate(staffId: staffId, startsAt: startsAt, endsAt: endsAt, reason: reason, lateReason: lateReason)
        return try await API.run {
            AbsenceRecord(try await client.reportAbsence(path: .init(membershipId: membershipId), body: .json(body)).created.body.json)
        }
    }

    func list(staffId: String?) async throws(APIError) -> [AbsenceRecord] {
        try await API.run {
            try await client.listAbsences(path: .init(membershipId: membershipId), query: .init(staffId: staffId))
                .ok.body.json.items.map(AbsenceRecord.init)
        }
    }

    func detail(id: String) async throws(APIError) -> AbsenceRecord {
        try await API.run {
            AbsenceRecord(try await client.getAbsence(path: .init(membershipId: membershipId, absenceId: id)).ok.body.json)
        }
    }

    func confirm(id: String) async throws(APIError) -> AbsenceRecord {
        try await API.run {
            AbsenceRecord(try await client.confirmAbsence(path: .init(membershipId: membershipId, absenceId: id)).ok.body.json)
        }
    }

    func withdraw(id: String, reason: String) async throws(APIError) -> AbsenceRecord {
        try await API.run {
            AbsenceRecord(
                try await client.withdrawAbsence(
                    path: .init(membershipId: membershipId, absenceId: id), body: .json(.init(reason: reason))
                ).ok.body.json
            )
        }
    }

    func update(id: String, startsAt: Date, endsAt: Date, reason: String?) async throws(APIError) -> AbsenceRecord {
        try await API.run {
            AbsenceRecord(
                try await client.updateAbsence(
                    path: .init(membershipId: membershipId, absenceId: id),
                    body: .json(.init(startsAt: startsAt, endsAt: endsAt, reason: try .init(unvalidatedValue: reason)))
                ).ok.body.json
            )
        }
    }
}

struct LiveCoverService: CoverService {
    let client: Attendance004.Client
    let membershipId: String

    func desk(date: String?) async throws(APIError) -> CoverDeskSnapshot {
        let desk = try await API.run {
            try await client.getCoverDesk(path: .init(membershipId: membershipId), query: .init(date: date)).ok.body.json
        }
        return CoverDeskSnapshot(date: desk.date, items: desk.items.map(CoverDeskItem.init))
    }

    func options(sessionId: String) async throws(APIError) -> CoverOptionsData {
        let options = try await API.run {
            try await client.getCoverOptions(path: .init(membershipId: membershipId, sessionId: sessionId)).ok.body.json
        }
        return CoverOptionsData(
            free: options.free.map(CoverCandidate.init), override: options.override.map(CoverCandidate.init),
            blocked: options.blocked.map(CoverCandidate.init), absenceStatus: options.absence?.status.rawValue,
            changeReasonRequired: options.changeReasonRequired ?? false, canCancel: options.canCancel ?? false
        )
    }

    func history(sessionId: String) async throws(APIError) -> [CoverDecisionRecord] {
        try await API.run {
            try await client.getCoverHistory(path: .init(membershipId: membershipId, sessionId: sessionId))
                .ok.body.json.map(CoverDecisionRecord.init)
        }
    }

    func decide(sessionId: String, request: CoverDecisionRequest) async throws(APIError) -> CoverDecisionRecord {
        guard let kind = Wire.DecisionKind(rawValue: request.kind) else {
            throw .problem(APIProblem(status: 422, code: "validation_failed", title: "", errors: nil))
        }
        let body = Wire.CoverDecisionRequest(
            absenceId: request.absenceId, expectedDecisionId: request.expectedDecisionId, kind: kind,
            substituteStaffId: request.substituteStaffId, overrideReason: request.overrideReason, note: request.note,
            changeReason: request.changeReason, inviteEmail: request.inviteEmail, allowAnnouncements: request.allowAnnouncements
        )
        return try await API.run {
            CoverDecisionRecord(
                try await client.decideCover(path: .init(membershipId: membershipId, sessionId: sessionId), body: .json(body))
                    .ok.body.json
            )
        }
    }
}

struct LiveAbsenceStaffService: AbsenceStaffService {
    let client: Scheduling003.Client
    let membershipId: String

    func mine() async throws(APIError) -> AbsenceStaffRef {
        let staff = try await API.run { try await client.getMyStaff(path: .init(membershipId: membershipId)).ok.body.json }
        return AbsenceStaffRef(id: staff.id, name: staff.name)
    }

    func staff(id: String) async throws(APIError) -> AbsenceStaffRef {
        let staff = try await API.run {
            try await client.getStaff(path: .init(membershipId: membershipId, staffId: id)).ok.body.json
        }
        return AbsenceStaffRef(id: staff.id, name: staff.name)
    }

    func search(_ query: String, teachers: Bool) async throws(APIError) -> [AbsenceStaffChoice] {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return try await API.run {
            try await client.listStaff(path: .init(membershipId: membershipId), query: .init(q: text.isEmpty ? nil : text, directory: teachers ? .teachers : .employees))
                .ok.body.json.items.map {
                    AbsenceStaffChoice(id: $0.id, name: $0.name, kind: $0.kind.rawValue, title: $0.title, endsOn: $0.endsOn)
                }
        }
    }
}
