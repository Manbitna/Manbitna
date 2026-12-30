import Foundation
import Scheduling003
import Students002

/// 019: the subject week reads of the scheduling API (Android `HttpSchedulingApi` 019 methods). Access is the
/// server's: a refused or unknown subject answers `403`, which the page shows as unavailable.
extension LiveSchedulingService: SubjectWeekReading {
    private typealias Session = Scheduling003.Components.Schemas.SessionView

    private func subjectQuery(_ subject: WeekSubject) -> (group: String?, teacher: String?, room: String?, student: String?) {
        (subject.kind == .group ? subject.id : nil, subject.kind == .teacher ? subject.id : nil,
         subject.kind == .room ? subject.id : nil, subject.kind == .student ? subject.id : nil)
    }

    private static func mapSession(_ view: Session) -> SubjectSession {
        SubjectSession(
            week: FamilySession(view), group: .init(id: view.group.id, name: view.group.label),
            teacher: view.teacher.map { .init(id: $0.id, name: $0.name) }, room: view.room.map { .init(id: $0.id, name: $0.name) }
        )
    }

    func subjectSessions(_ subject: WeekSubject, from: String, to: String) async throws -> [SubjectSession] {
        let rows: [Session]
        switch subject.kind {
        case .group:
            rows = try await scheduling.listGroupSessions(
                path: .init(membershipId: membershipId, groupId: subject.id), query: .init(from: from, to: to)
            ).ok.body.json
        case .student:
            rows = try await scheduling.listStudentSessions(
                path: .init(membershipId: membershipId, studentId: subject.id), query: .init(from: from, to: to)
            ).ok.body.json
        case .teacher, .room:
            let q = subjectQuery(subject)
            rows = try await scheduling.listSessions(
                path: .init(membershipId: membershipId), query: .init(from: from, to: to, teacherId: q.teacher, roomId: q.room)
            ).ok.body.json
        }
        return rows.map(Self.mapSession)
    }

    func mySessions(from: String, to: String) async throws -> [SubjectSession] {
        try await scheduling.listMySessions(path: .init(membershipId: membershipId), query: .init(from: from, to: to))
            .ok.body.json.map(Self.mapSession)
    }

    func subjectDays(_ subject: WeekSubject, from: String, to: String) async throws -> [SubjectDay] {
        let q = subjectQuery(subject)
        return try await scheduling.getCalendarWeek(
            path: .init(membershipId: membershipId),
            query: .init(from: from, to: to, groupId: q.group, teacherId: q.teacher, roomId: q.room, studentId: q.student)
        ).ok.body.json.filter { !$0.exceptions.isEmpty }.map { SubjectDay(date: $0.date, names: $0.exceptions.map(\.name)) }
    }

    func projection(timetableId: String, subject: WeekSubject, from: String, to: String) async throws -> [SubjectSession] {
        let q = subjectQuery(subject)
        return try await scheduling.getTimetableProjection(
            path: .init(membershipId: membershipId, timetableId: timetableId),
            query: .init(from: from, to: to, groupId: q.group, teacherId: q.teacher, roomId: q.room, studentId: q.student)
        ).ok.body.json.map { slot in
            let teacher = slot.teacherId.map { Sched.Ref(id: $0, name: slot.teacherName ?? "") }
            let room = slot.roomId.map { Sched.Ref(id: $0, name: slot.roomName ?? "") }
            // A draft has no changes, cancellations or cover: each slot reads as an ordinary class.
            let week = FamilySession(
                id: "draft:\(slot.date):\(slot.start):\(slot.groupId):\(slot.teacherId ?? ""):\(slot.roomId ?? "")",
                group: slot.groupLabel, date: slot.date, start: slot.start, end: slot.end, status: "scheduled",
                cancelNote: nil, room: room?.name, teacher: teacher?.name, extra: false, changes: []
            )
            return SubjectSession(week: week, group: .init(id: slot.groupId, name: slot.groupLabel), teacher: teacher, room: room)
        }
    }

    func openDrafts() async throws -> [Sched.Timetable] {
        try await listTimetables().filter { $0.status == "draft" }.sorted { $0.effectiveFrom < $1.effectiveFrom }
    }

    func myGroupIds() async throws -> Set<String> {
        Set(try await listGroups(query: nil).map(\.id))
    }

    func heading(_ subject: WeekSubject, today: LocalDate) async throws -> SubjectHeading? {
        switch subject.kind {
        case .group:
            let group = try await group(id: subject.id)
            return SubjectHeading(name: group.label, active: !group.archived)
        case .teacher:
            let record = try await staff(id: subject.id)
            return SubjectHeading(name: record.name, active: record.endsOn.map { $0 > SchedDates.iso(today) } ?? true)
        case .room:
            return try await rooms().first { $0.id == subject.id }.map { SubjectHeading(name: $0.name, active: !$0.archived) }
        case .student:
            let detail = try await students.getStudent(path: .init(membershipId: membershipId, studentId: subject.id)).ok.body.json
            return SubjectHeading(name: detail.displayName, active: detail.status == .enrolled)
        }
    }
}
