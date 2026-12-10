import Foundation
import Testing
@testable import Manbitna

/// 019 T040 (Android `SubjectWeekViewModelTest`): a subject's week, a refusal read as unavailable, the office's
/// draft switch, overlaps and the links each role may follow.
@MainActor
struct SubjectWeekModelTests {
    private struct Refused: Error {}

    private final class FakeReader: SubjectWeekReading, @unchecked Sendable {
        var sessions: [WeekSubject: [SubjectSession]] = [:]
        var projections: [String: [SubjectSession]] = [:]
        var drafts: [Sched.Timetable] = []
        var groups: Set<String> = []

        func subjectSessions(_ subject: WeekSubject, from: String, to: String) async throws -> [SubjectSession] {
            guard let rows = sessions[subject] else { throw Refused() }
            return rows
        }
        func subjectDays(_ subject: WeekSubject, from: String, to: String) async throws -> [SubjectDay] {
            [SubjectDay(date: "2026-12-16", names: ["عيد"])]
        }
        func projection(timetableId: String, subject: WeekSubject, from: String, to: String) async throws -> [SubjectSession] {
            guard let rows = projections[timetableId] else { throw Refused() }
            return rows
        }
        func openDrafts() async throws -> [Sched.Timetable] { drafts }
        func myGroupIds() async throws -> Set<String> { groups }
        func heading(_ subject: WeekSubject, today: LocalDate) async throws -> SubjectHeading? {
            SubjectHeading(name: "الأولى أ", active: true)
        }
    }

    private let today = LocalDate(year: 2026, month: 12, day: 13)!
    private let pupil = WeekSubject(kind: .student, id: "st-1")

    private func session(_ id: String, group: String, date: String, _ start: String, _ end: String, teacher: String? = nil) -> SubjectSession {
        SubjectSession(
            week: FamilySession(id: id, group: group, date: date, start: start, end: end, status: "scheduled",
                                cancelNote: nil, room: nil, teacher: teacher, extra: false, changes: []),
            group: Sched.Ref(id: group, name: group), teacher: teacher.map { Sched.Ref(id: $0, name: $0) }, room: nil
        )
    }

    @Test func aPupilInTwoGroupsSeesBothAndTheirOverlap() async {
        let reader = FakeReader()
        reader.sessions[pupil] = [
            session("s-3", group: "g-1", date: "2026-12-14", "08:00", "09:00"),
            session("s-2", group: "g-2", date: "2026-12-13", "08:30", "09:30"),
            session("s-1", group: "g-1", date: "2026-12-13", "08:00", "09:00", teacher: "t-1"),
        ]
        let model = SubjectWeekModel(service: reader, subject: pupil, office: true, today: today, weekendDays: [5, 6])
        await model.load()
        #expect(model.answer == .received)
        #expect(model.sessions.map(\.id) == ["s-1", "s-2", "s-3"])
        #expect(SubjectWeekLogic.overlapping(model.sessions.map(\.week)) == ["s-1", "s-2"])
        #expect(model.exceptions.count == 1)
        #expect(model.links.map(\.0.id) == ["g-1", "g-2", "t-1"])
    }

    @Test func aRefusedSubjectIsUnavailableNeverAnEmptyWeek() async {
        let model = SubjectWeekModel(service: FakeReader(), subject: WeekSubject(kind: .group, id: "g-9"), office: false, today: today, weekendDays: [5, 6])
        await model.load()
        #expect(model.answer == .unavailable)
        #expect(model.failure != nil)
        #expect(model.sessions.isEmpty)
    }

    @Test func theOfficeReadsAnOpenDraftAndATeacherLinksOnlyTheirGroups() async {
        let reader = FakeReader()
        let group = WeekSubject(kind: .group, id: "g-1")
        reader.sessions[group] = [session("s-1", group: "g-1", date: "2026-12-13", "08:00", "09:00", teacher: "t-1")]
        reader.drafts = [Sched.Timetable(
            id: "tt-2", kind: "special", label: "أسبوع الامتحانات", status: "draft", effectiveFrom: "2026-12-13",
            effectiveTo: "2026-12-20", slotCount: 1
        )]
        reader.projections["tt-2"] = [session("d-1", group: "g-1", date: "2026-12-16", "12:00", "13:00")]
        reader.groups = ["g-2"]

        let office = SubjectWeekModel(service: reader, subject: group, office: true, today: today, weekendDays: [5, 6])
        await office.loadContext()
        #expect(office.drafts.map(\.id) == ["tt-2"])
        office.show(draft: "tt-2")
        await office.load()
        #expect(office.sessions.map(\.week.start) == ["12:00"])

        let teacher = SubjectWeekModel(service: reader, subject: WeekSubject(kind: .student, id: "st-1"), office: false, today: today, weekendDays: [5, 6])
        reader.sessions[teacher.subject] = [
            session("s-1", group: "g-1", date: "2026-12-13", "08:00", "09:00", teacher: "t-1"),
            session("s-2", group: "g-2", date: "2026-12-14", "08:00", "09:00"),
        ]
        await teacher.loadContext()
        await teacher.load()
        #expect(teacher.drafts.isEmpty)
        #expect(teacher.links.map(\.0.id) == ["g-2"])
    }
}
