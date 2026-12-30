import Attendance004
import Foundation
import Scheduling003

// What the office attendance pages read and write: Today (003), the attendance settings, the outstanding and
// release queues, the absent-pupils follow-up and the guardian call (004 US4 to US7). The pages and models only
// see the plain values below; `Live…` is the one place that knows the generated clients, so tests script it.

private typealias Wire = Attendance004.Components.Schemas
private typealias Wire003 = Scheduling003.Components.Schemas

// MARK: - Today (P31)

/// One field of a session that differs from the usual timetable (003 `SessionMark`).
struct OfficeSessionMark: Equatable, Sendable {
    /// `room`, `time` or `teacher`.
    var field: String
    var usualRoom: String?
    var usualStartTime: String?
    var usualEndTime: String?
    var usualTeacher: String?
}

/// 003 `SessionView`, as the Today page shows it.
struct OfficeSession: Equatable, Sendable, Identifiable {
    var id: String
    var groupLabel: String
    var startTime: String
    var endTime: String
    /// `scheduled`, `changed`, `cancelled` or `taught`.
    var status: String
    var cancelNote: String?
    var roomName: String?
    var teacherName: String?
    var extra: Bool
    /// `none`, `unassigned`, `teacher_ended` or `absent_uncovered`.
    var needsTeacher: String
    var changes: [OfficeSessionMark]
    var groupId = ""
    /// Pupils marked and enrolled, only for the office (028 R7); nil elsewhere.
    var marked: Int?
    var total: Int?
    /// 039 R13: set for an extra session.
    var extraSession: ExtraMark? = nil
}

struct OfficeClosure: Equatable, Sendable {
    /// `holiday` or `closure`.
    var kind: String
    var label: String
}

struct OfficeToday: Equatable, Sendable {
    var date: String
    var closure: OfficeClosure?
    var needsTeacher: [OfficeSession]
    var sessions: [OfficeSession]
}

// MARK: - Settings (P35)

struct OfficeAttendanceSettings: Equatable, Sendable {
    /// `daily` or `per_session`.
    var attendanceMode: String
    /// `on_submission` or `office_review`.
    var releasePolicy: String
    var correctionWindowTeachingDays: Int
    var dailyCutoffTime: String
    var sessionGraceMinutes: Int
    var coordinatorName: String?
    var selfCheckIn = true
    var arrivalNotifications = true
    var checkInLeadMinutes = 15
}

/// The four fields the screen changes; the others stay as the school has them.
struct OfficeSettingsChange: Equatable, Sendable {
    var releasePolicy: String
    var correctionWindowTeachingDays: Int
    var dailyCutoffTime: String
    var sessionGraceMinutes: Int
    var selfCheckIn = true
    var arrivalNotifications = true
    var checkInLeadMinutes = 15
}

// MARK: - Registers (P36)

struct OutstandingRegister: Equatable, Sendable, Identifiable {
    var sessionId: String
    var groupLabel: String
    var sessionDate: String
    var startTime: String
    var endTime: String
    /// The teacher of record; nil when the session has none (nobody to remind).
    var teacherName: String?
    var hasTeacher: Bool
    var groupId = ""
    var overdue = true
    /// The school already reminded the teacher.
    var reminded = false

    var id: String { sessionId }
}

// MARK: - Follow-up (P40)

/// A pupil with an absent, late or excused mark and where the follow-up stands.
struct AbsentPupil: Equatable, Sendable, Identifiable {
    var studentId: String
    var studentName: String
    var groupLabel: String
    /// `absent`, `late` or `excused`.
    var mark: String
    var markId: String
    var attempts: Int
    var lastOutcome: String?

    var id: String { markId }
}

/// A guardian the office can call: name and relationship first (002 FR-011); the number comes from the record.
struct CallGuardian: Equatable, Sendable, Identifiable {
    var guardianId: String
    var name: String
    /// 002 `Relationship` wire value.
    var relationship: String
    var numberVerified: Bool
    /// The number as the record shows it; nil when none is on file.
    var phoneDisplay: String?

    var id: String { guardianId }
}

/// One contact attempt (004 `ContactAttempt`).
struct ContactAttemptRecord: Equatable, Sendable, Identifiable {
    var id: String
    var studentId: String
    var guardianId: String
    var attendanceMarkId: String?
    var startedAt: Date
    var outcome: String?
    var startedBy = ""
}

/// What a call from the follow-up page is about: an attendance entry, or a pickup request (038 FR-065).
enum CallTopic: Equatable, Sendable {
    case absence(markId: String?)
    case presence(requestId: String)

    /// As the route's `relatedId` carries it.
    init(relatedId: String?) {
        if let relatedId, relatedId.hasPrefix(Self.presencePrefix) {
            self = .presence(requestId: String(relatedId.dropFirst(Self.presencePrefix.count)))
        } else {
            self = .absence(markId: relatedId)
        }
    }

    static func presenceRoute(studentId: String, requestId: String) -> SchoolRoute {
        SchoolRoute(.CallGuardian, id: studentId, relatedId: presencePrefix + requestId)
    }

    private static let presencePrefix = "presence:"
}

struct CallContext: Equatable, Sendable {
    var studentName: String
    /// 002 `Sex` wire value, for the grammatical gender of a relationship.
    var sex: String?
    var guardians: [CallGuardian]
    var attempts: [ContactAttemptRecord]
}

// MARK: - Services

protocol OfficeTodayService: Sendable {
    func today(date: String?) async throws(APIError) -> OfficeToday
}

protocol OfficeSettingsService: Sendable {
    func settings() async throws(APIError) -> OfficeAttendanceSettings
    func save(_ change: OfficeSettingsChange) async throws(APIError) -> OfficeAttendanceSettings
}

protocol OfficeRegistersService: Sendable {
    func outstanding() async throws(APIError) -> [OutstandingRegister]
    func remind(sessionId: String) async throws(APIError)
}

protocol OfficeFollowupService: Sendable {
    func absentPupils() async throws(APIError) -> [AbsentPupil]
    func callContext(studentId: String) async throws(APIError) -> CallContext
    /// Starts the attempt (idempotent by `clientId`) and returns it with the `tel:` link.
    func startCall(studentId: String, guardianId: String, topic: CallTopic, clientId: String) async throws(APIError)
        -> (attempt: ContactAttemptRecord, tel: String?)
    func recordOutcome(attemptId: String, outcome: String) async throws(APIError) -> ContactAttemptRecord
}

// MARK: - Live

struct LiveOfficeService: OfficeTodayService, OfficeSettingsService, OfficeRegistersService, OfficeFollowupService {
    let attendance: Attendance004.Client
    let scheduling: Scheduling003.Client
    let students: StudentsService
    let membershipId: String

    // Today

    func today(date: String?) async throws(APIError) -> OfficeToday {
        let view = try await API.run {
            try await scheduling.getToday(path: .init(membershipId: membershipId), query: .init(date: date)).ok.body.json
        }
        return OfficeToday(
            date: view.date,
            closure: view.closure.map { OfficeClosure(kind: $0.kind.rawValue, label: $0.label) },
            needsTeacher: view.needsTeacher.map(OfficeSession.init),
            sessions: view.groups.flatMap { $0.sessions.map(OfficeSession.init) }
        )
    }

    // Settings

    func settings() async throws(APIError) -> OfficeAttendanceSettings {
        let settings = try await API.run {
            try await attendance.getAttendanceSettings(path: .init(membershipId: membershipId)).ok.body.json
        }
        return OfficeAttendanceSettings(settings)
    }

    func save(_ change: OfficeSettingsChange) async throws(APIError) -> OfficeAttendanceSettings {
        guard let policy = Wire.ReleasePolicy(rawValue: change.releasePolicy) else {
            throw .problem(APIProblem(status: 422, code: "validation_failed", title: "", errors: nil))
        }
        let saved = try await API.run {
            try await attendance.updateAttendanceSettings(
                path: .init(membershipId: membershipId),
                body: .json(.init(
                    releasePolicy: policy, correctionWindowTeachingDays: change.correctionWindowTeachingDays,
                    dailyCutoffTime: change.dailyCutoffTime,
                    selfCheckIn: change.selfCheckIn, arrivalNotifications: change.arrivalNotifications,
                    checkInLeadMinutes: change.checkInLeadMinutes, sessionGraceMinutes: change.sessionGraceMinutes
                ))
            ).ok.body.json
        }
        return OfficeAttendanceSettings(saved)
    }

    // Registers

    func outstanding() async throws(APIError) -> [OutstandingRegister] { try await outstanding(from: nil, to: nil) }

    /// Without days, today's.
    func outstanding(from: String?, to: String?) async throws(APIError) -> [OutstandingRegister] {
        try await API.run {
            try await attendance.listOutstandingRegisters(path: .init(membershipId: membershipId), query: .init(from: from, to: to))
                .ok.body.json.items.map(OutstandingRegister.init)
        }
    }

    func remind(sessionId: String) async throws(APIError) {
        _ = try await API.run {
            try await attendance.remindRegisterTeacher(path: .init(membershipId: membershipId, sessionId: sessionId)).accepted
        }
    }

    // Follow-up

    func absentPupils() async throws(APIError) -> [AbsentPupil] {
        try await API.run {
            try await attendance.listAbsentPupils(path: .init(membershipId: membershipId), query: .init())
                .ok.body.json.items.map(AbsentPupil.init)
        }
    }

    func callContext(studentId: String) async throws(APIError) -> CallContext {
        let membershipId = membershipId
        let attendance = attendance
        // The number is read from the record (002); the follow-up operation never returns one. Both reads fail
        // as one: a guardian list without its numbers would show people nobody can call.
        async let record = students.getStudent(studentId)
        async let options = API.run {
            try await attendance.listContactAttempts(path: .init(membershipId: membershipId, studentId: studentId))
                .ok.body.json
        }
        let detail: StudentSchemas.StudentDetail
        let found: Wire.ContactOptions
        do {
            detail = try await record
            found = try await options
        } catch let failure as StudentFailure {
            throw failure.api
        } catch {
            throw APIError.from(error)
        }
        guard detail.permissions.canCall else {
            throw .problem(APIProblem(status: 403, code: "forbidden", title: "", errors: nil))
        }
        let numbers = Dictionary(
            detail.guardians.map { ($0.guardianId, $0.contact?.phoneDisplay ?? $0.contact?.phoneE164) },
            uniquingKeysWith: { first, _ in first }
        )
        return CallContext(
            studentName: detail.displayName, sex: detail.sex?.rawValue,
            guardians: found.guardians.map { option in
                CallGuardian(
                    guardianId: option.guardianId, name: option.guardianName, relationship: option.relationship,
                    numberVerified: option.numberVerified, phoneDisplay: numbers[option.guardianId] ?? nil
                )
            },
            attempts: found.attempts.map(ContactAttemptRecord.init)
        )
    }

    func startCall(studentId: String, guardianId: String, topic: CallTopic, clientId: String) async throws(APIError)
        -> (attempt: ContactAttemptRecord, tel: String?)
    {
        let body: Wire.ContactAttemptCreate = switch topic {
        case .absence(let markId):
            .init(clientId: clientId, guardianId: guardianId, attendanceMarkId: markId, purpose: .absenceFollowUp)
        case .presence(let requestId):
            .init(clientId: clientId, guardianId: guardianId, purpose: .presenceRequest, presenceRequestId: requestId)
        }
        let output = try await API.run {
            try await attendance.startContactAttempt(
                path: .init(membershipId: membershipId, studentId: studentId),
                body: .json(body)
            )
        }
        let started: Wire.ContactAttemptStarted
        do {
            switch output {
            case .created(let created): started = try created.body.json
            case .ok(let ok): started = try ok.body.json
            default: throw APIError.transport(.unrecognized)
            }
        } catch {
            throw APIError.from(error)
        }
        return (ContactAttemptRecord(started.attempt), started.tel)
    }

    func recordOutcome(attemptId: String, outcome: String) async throws(APIError) -> ContactAttemptRecord {
        guard let value = Wire.ContactOutcome(rawValue: outcome) else {
            throw .problem(APIProblem(status: 422, code: "validation_failed", title: "", errors: nil))
        }
        let attempt = try await API.run {
            try await attendance.recordContactOutcome(
                path: .init(membershipId: membershipId, attemptId: attemptId), body: .json(.init(outcome: value))
            ).ok.body.json
        }
        return ContactAttemptRecord(attempt)
    }
}

private extension OfficeSession {
    init(_ view: Wire003.SessionView) {
        self.init(
            id: view.id, groupLabel: view.group.label, startTime: view.startTime, endTime: view.endTime,
            status: view.status.rawValue, cancelNote: view.cancelNote, roomName: view.room?.name,
            teacherName: view.teacher?.name, extra: view.extra, needsTeacher: view.needsTeacher.rawValue,
            changes: (view.changes ?? []).map { mark in
                OfficeSessionMark(
                    field: mark.field.rawValue, usualRoom: mark.usualRoom, usualStartTime: mark.usualStartTime,
                    usualEndTime: mark.usualEndTime, usualTeacher: mark.usualTeacher
                )
            },
            groupId: view.group.id, marked: view.marked, total: view.total,
            extraSession: view.extraSession.map { ExtraMark(type: $0._type, note: $0.note) }
        )
    }
}

private extension OfficeAttendanceSettings {
    init(_ settings: Wire.AttendanceSettings) {
        self.init(
            attendanceMode: settings.attendanceMode.rawValue, releasePolicy: settings.releasePolicy.rawValue,
            correctionWindowTeachingDays: settings.correctionWindowTeachingDays,
            dailyCutoffTime: settings.dailyCutoffTime, sessionGraceMinutes: settings.sessionGraceMinutes,
            coordinatorName: settings.coverCoordinator?.personName,
            selfCheckIn: settings.selfCheckIn, arrivalNotifications: settings.arrivalNotifications,
            checkInLeadMinutes: settings.checkInLeadMinutes
        )
    }
}

private extension OutstandingRegister {
    init(_ item: Wire.OutstandingItem) {
        self.init(
            sessionId: item.session.id, groupLabel: item.session.group.label, sessionDate: item.session.sessionDate,
            startTime: item.session.startTime, endTime: item.session.endTime,
            teacherName: item.teacher.id == nil ? nil : item.teacher.name, hasTeacher: item.teacher.id != nil,
            groupId: item.session.group.id, overdue: item.overdue, reminded: item.lastRemindedAt != nil
        )
    }
}

private extension AbsentPupil {
    init(_ item: Wire.AbsentPupilItem) {
        self.init(
            studentId: item.student.id, studentName: item.student.name, groupLabel: item.group.label,
            mark: item.mark.rawValue, markId: item.markId, attempts: item.contact.attempts,
            lastOutcome: item.contact.lastOutcome?.rawValue
        )
    }
}

private extension ContactAttemptRecord {
    init(_ attempt: Wire.ContactAttempt) {
        self.init(
            id: attempt.id, studentId: attempt.studentId, guardianId: attempt.guardianId,
            attendanceMarkId: attempt.attendanceMarkId, startedAt: attempt.startedAt, outcome: attempt.outcome?.rawValue,
            startedBy: attempt.startedBy
        )
    }
}
