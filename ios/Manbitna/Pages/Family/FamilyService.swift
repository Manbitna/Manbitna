import Foundation
import Attendance004
import Scheduling003
import Students002
import Workspace001

/// What the family screens read. A protocol so the models are tested with a fake; the school's own API
/// answers in the app. Every read is a call the school re-checks (guardian link, own account): nothing
/// here is filtered locally to show more than the school sent (015 FR-002).
protocol FamilyReading: Sendable {
    func children() async throws(APIError) -> [FamilyChild]
    func childProfile(studentId: String) async throws(APIError) -> FamilyProfile
    func ownProfile() async throws(APIError) -> FamilyProfile
    /// Released attendance, the school's default window when `from` and `to` are nil.
    func attendance(studentId: String?) async throws(APIError) -> FamilyAttendance
    /// A child's published classes in `[from, to)`.
    func sessions(studentId: String, from: String, to: String) async throws(APIError) -> [FamilySession]
    /// The school's rest days (ISO weekdays).
    func weekendDays() async throws(APIError) -> [Int]
}

struct FamilyService: FamilyReading {
    let api: API
    let membershipId: String

    func children() async throws(APIError) -> [FamilyChild] {
        let list = try await API.run { try await api.workspace.listChildren(path: .init(membershipId: membershipId)).ok.body.json }
        return list.map {
            FamilyChild(id: $0.studentId, name: $0.name, isPayer: $0.isPayer ?? false, status: $0.status)
        }
    }

    func childProfile(studentId: String) async throws(APIError) -> FamilyProfile {
        let profile = try await API.run {
            try await api.students.getChildProfile(path: .init(membershipId: membershipId, studentId: studentId)).ok.body.json
        }
        return FamilyProfile(profile)
    }

    func ownProfile() async throws(APIError) -> FamilyProfile {
        let profile = try await API.run {
            try await api.students.getMyStudentProfile(path: .init(membershipId: membershipId)).ok.body.json
        }
        return FamilyProfile(profile)
    }

    func attendance(studentId: String?) async throws(APIError) -> FamilyAttendance {
        let read: Attendance004.Components.Schemas.FamilyAttendance
        if let studentId {
            read = try await API.run {
                try await api.attendance.getChildAttendance(path: .init(membershipId: membershipId, studentId: studentId)).ok.body.json
            }
        } else {
            read = try await API.run {
                try await api.attendance.getMyAttendance(path: .init(membershipId: membershipId)).ok.body.json
            }
        }
        return FamilyAttendance(read)
    }

    func sessions(studentId: String, from: String, to: String) async throws(APIError) -> [FamilySession] {
        let read = try await API.run {
            try await api.scheduling.listStudentSessions(
                path: .init(membershipId: membershipId, studentId: studentId), query: .init(from: from, to: to)
            ).ok.body.json
        }
        return read.map(FamilySession.init)
    }

    func weekendDays() async throws(APIError) -> [Int] {
        try await API.run {
            try await api.workspace.getContext(path: .init(membershipId: membershipId)).ok.body.json.settings.weekendDays
        }
    }
}

// MARK: - From the generated types

extension FamilyProfile {
    fileprivate init(_ profile: Students002.Components.Schemas.ChildProfile) {
        self.init(
            studentId: profile.studentId, nameAr: profile.nameAr, nameLatin: profile.nameLatin,
            schoolNumber: profile.schoolNumber, dateOfBirth: profile.dateOfBirth, sex: profile.sex?.rawValue,
            status: profile.status.rawValue, relationship: profile.relationship?.rawValue,
            groups: (profile.groups ?? []).compactMap { group in
                guard let label = group.groupLabel, let start = group.startsOn else { return nil }
                return FamilyGroupMembership(
                    groupLabel: label, programmeName: group.programmeName ?? "", startsOn: start, endsOn: group.endsOn
                )
            }, photo: profile.photo
        )
    }
}

extension FamilyAttendance {
    fileprivate init(_ read: Attendance004.Components.Schemas.FamilyAttendance) {
        self.init(
            studentId: read.student.id, studentName: read.student.name,
            labels: [
                .present: read.labels.present, .absent: read.labels.absent,
                .late: read.labels.late, .excused: read.labels.excused,
            ],
            entries: read.entries.map {
                let mark: MbAttendanceMark = switch $0.mark {
                case .present: .present
                case .absent: .absent
                case .late: .late
                case .excused: .excused
                }
                return FamilyDayEntry(
                    date: $0.registerDate, group: $0.groupLabel, start: $0.startTime, end: $0.endTime,
                    mark: mark, corrected: $0.corrected
                )
            }
        )
    }
}

extension FamilySession {
    init(_ view: Scheduling003.Components.Schemas.SessionView) {
        self.init(
            id: view.id, group: view.group.label, date: view.sessionDate, start: view.startTime, end: view.endTime,
            status: view.status.rawValue, cancelNote: view.cancelNote, room: view.room?.name,
            teacher: view.teacher?.name, extra: view.extra,
            changes: (view.changes ?? []).map {
                FamilySessionChange(
                    field: $0.field.rawValue, usualRoom: $0.usualRoom, usualStart: $0.usualStartTime,
                    usualEnd: $0.usualEndTime, usualTeacher: $0.usualTeacher
                )
            },
            cover: view.cover != nil, teacherLeft: view.needsTeacher == .teacherEnded,
            extraSession: view.extraSession.map { ExtraMark(type: $0._type, note: $0.note) },
            movedFrom: view.movedFrom
        )
    }
}
