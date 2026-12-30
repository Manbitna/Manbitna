import Attendance004
import Foundation
import OpenAPIRuntime

// The 004 calls of the register screens that are not the offline protocol (reads, corrections,
// pupil history), through the app's generated client and its credentials. A `401` reaches
// `AppModel` through the middleware. Ported from Android `AttendanceApi` and the register view model.

/// A register as the school answered it: the offline copy of it plus what only a live answer carries.
struct OpenedRegister: Sendable, Equatable {
    var snapshot: RegisterSnapshot
    /// Pupils whose mark was corrected after submission.
    var corrected: Set<String> = []
    var room: String?
    /// 039 R13: set for an extra session (live answers only, never the offline copy).
    var extra: ExtraMark? = nil
}

/// The school's answer to one correction (004 R3 `CorrectionResult`).
struct CorrectionOutcome: Sendable, Equatable {
    /// The effective mark after the correction, nil when it was refused.
    var applied: RegisterMark?
    /// The reason it was refused (`mark_changed`, `correction_window_closed`, …).
    var refusal: String?
    /// The current mark the school sent with a `mark_changed` refusal.
    var currentMark: RegisterMark?
}

struct CorrectionEntry: Sendable, Equatable {
    var by: String
    var reason: String
}

struct PupilAttendanceRow: Sendable, Equatable, Identifiable {
    var id: String
    var groupLabel: String
    var date: String
    var mark: RegisterMark
    var corrections: [CorrectionEntry]
}

struct PupilHistory: Sendable, Equatable {
    var name: String
    var rows: [PupilAttendanceRow]
}

struct ContactAttemptRow: Sendable, Equatable, Identifiable {
    var id: String
    var outcome: String?
    var startedBy: String
    var startedAt: String
}

/// What the register's model reads and corrects at the school; tests answer it themselves.
protocol RegisterReading: Sendable {
    func register(_ sessionId: String) async throws(APIError) -> OpenedRegister
    /// The school picks the days when none are given: from the oldest register still writable to the coming ones (004 FR-028).
    func mine(from: String?, to: String?) async throws(APIError) -> [RegisterListing]
    func correct(sessionId: String, studentId: String, from: RegisterMark?, to: RegisterMark, reason: String) async throws(APIError) -> CorrectionOutcome
}

struct RegisterReader: RegisterReading {
    let api: API
    let membershipId: String

    func register(_ sessionId: String) async throws(APIError) -> OpenedRegister {
        let output = try await API.run {
            try await api.attendance.getRegister(path: .init(membershipId: membershipId, sessionId: sessionId))
        }
        guard case .ok(let ok) = output, case .json(let v) = ok.body else { throw APIError.transport(.unrecognized) }
        let session = RegisterSession(
            id: v.session.id, group: RegisterGroup(id: v.session.group.id, label: v.session.group.label),
            sessionDate: v.session.sessionDate, startTime: v.session.startTime, endTime: v.session.endTime
        )
        let snapshot = RegisterSnapshot(
            session: session, scope: v.scope.rawValue, status: v.status.rawValue, revision: v.revision,
            teacherOfRecord: TeacherOfRecord(
                staffId: v.teacherOfRecord.staffId, name: v.teacherOfRecord.name, source: v.teacherOfRecord.source.rawValue
            ),
            labels: RegisterLabels(present: v.labels.present, absent: v.labels.absent, late: v.labels.late, excused: v.labels.excused),
            roster: v.roster.map { RosterPupil(studentId: $0.studentId, name: $0.name, mark: $0.mark.flatMap { RegisterMark(rawValue: $0.rawValue) }, source: $0.source, activity: $0.activity, announced: $0.announced) },
            submittedAt: v.submittedAt.map(WireTime.string),
            correctionWindowEndsAt: WireTime.string(v.correctionWindowEndsAt),
            can: RegisterCan(write: v.can.write, submit: v.can.submit, correct: v.can.correct, release: v.can.release, submitLate: v.can.submitLate, excuse: v.can.excuse),
            dueAt: WireTime.string(v.dueAt), serverTime: WireTime.string(v.serverTime), canScanCards: v.canScanCards,
            arrivalAlertUntil: v.arrivalAlertUntil.map(WireTime.string)
        )
        return OpenedRegister(
            snapshot: snapshot, corrected: Set(v.roster.filter { $0.corrected == true }.map(\.studentId)), room: v.session.room?.name,
            extra: v.session.extraSession.map { ExtraMark(type: $0._type, note: $0.note) }
        )
    }

    func mine(from: String?, to: String?) async throws(APIError) -> [RegisterListing] {
        let output = try await API.run {
            try await api.attendance.listMyRegisters(path: .init(membershipId: membershipId), query: .init(from: from, to: to))
        }
        guard case .ok(let ok) = output, case .json(let body) = ok.body else { throw APIError.transport(.unrecognized) }
        return body.items.map {
            RegisterListing(
                session: RegisterSession(
                    id: $0.session.id, group: RegisterGroup(id: $0.session.group.id, label: $0.session.group.label),
                    sessionDate: $0.session.sessionDate, startTime: $0.session.startTime, endTime: $0.session.endTime
                ),
                scope: $0.scope.rawValue, status: $0.status.rawValue, dueAt: WireTime.string($0.dueAt),
                cover: $0.cover, rosterSize: $0.rosterSize, canWrite: $0.canWrite, view: $0.view?.rawValue
            )
        }
    }

    /// One correction of a submitted register (004 R3): the mark the corrector saw, the new one and a reason.
    func correct(
        sessionId: String, studentId: String, from: RegisterMark?, to: RegisterMark, reason: String
    ) async throws(APIError) -> CorrectionOutcome {
        let op = Components.Schemas.CorrectionOp(
            opId: UUIDv7.string(), studentId: studentId, fromMark: from.flatMap { .init(rawValue: $0.rawValue) },
            toMark: .init(rawValue: to.rawValue) ?? .present, reason: reason, markedAt: Date()
        )
        let request = Components.Schemas.CorrectionRequest(batchId: UUIDv7.string(), corrections: [op])
        let output = try await API.run {
            try await api.attendance.correctRegister(
                path: .init(membershipId: membershipId, sessionId: sessionId), body: .json(request)
            )
        }
        guard case .ok(let ok) = output, case .json(let result) = ok.body else { throw APIError.transport(.unrecognized) }
        if let refusal = result.rejected.first {
            return CorrectionOutcome(
                applied: nil, refusal: refusal.reason.rawValue, currentMark: refusal.currentMark.flatMap { RegisterMark(rawValue: $0.rawValue) }
            )
        }
        let effective = result.applied.first.flatMap { RegisterMark(rawValue: $0.effectiveMark.rawValue) } ?? to
        return CorrectionOutcome(applied: effective, refusal: nil, currentMark: nil)
    }

    func attendance(studentId: String) async throws(APIError) -> PupilHistory {
        let output = try await API.run {
            try await api.attendance.getStudentAttendance(path: .init(membershipId: membershipId, studentId: studentId))
        }
        guard case .ok(let ok) = output, case .json(let body) = ok.body else { throw APIError.transport(.unrecognized) }
        return PupilHistory(
            name: body.student.name,
            rows: body.entries.enumerated().map { index, entry in
                PupilAttendanceRow(
                    id: "\(index)-\(entry.registerDate)", groupLabel: entry.group.label, date: entry.registerDate,
                    mark: RegisterMark(rawValue: entry.mark.rawValue) ?? .present,
                    corrections: (entry.corrections ?? []).map { CorrectionEntry(by: $0.correctedBy, reason: $0.reason) }
                )
            }
        )
    }

    func contactAttempts(studentId: String) async throws(APIError) -> [ContactAttemptRow] {
        let output = try await API.run {
            try await api.attendance.listContactAttempts(path: .init(membershipId: membershipId, studentId: studentId))
        }
        guard case .ok(let ok) = output, case .json(let body) = ok.body else { throw APIError.transport(.unrecognized) }
        return body.attempts.map {
            ContactAttemptRow(id: $0.id, outcome: $0.outcome?.rawValue, startedBy: $0.startedBy, startedAt: WireTime.string($0.startedAt))
        }
    }
}

/// The office's print of a register (046).
func printRegister(
    _ attendance: Attendance004.Client, membershipId: String, sessionId: String, _ state: MbDataViewState
) async throws(APIError) -> Data {
    let body = Components.Schemas.ListPrint(
        view: state.view, q: state.q.isEmpty ? nil : state.q, title: state.title.isEmpty ? nil : state.title,
        filters: .init(additionalProperties: state.filters),
        ids: Array(state.ids), all: state.all
    )
    return try await API.run {
        let pdf = try await attendance.printRegister(
            path: .init(membershipId: membershipId, sessionId: sessionId), body: .json(body)
        ).ok.body.pdf
        return try await Data(collecting: pdf, upTo: 16 << 20)
    }
}
