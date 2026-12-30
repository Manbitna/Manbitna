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
        var own: [SubjectSession] = []
        private(set) var asked: [String] = []

        func mySessions(from: String, to: String) async throws -> [SubjectSession] {
            asked.append("mine")
            return own
        }
        func subjectSessions(_ subject: WeekSubject, from: String, to: String) async throws -> [SubjectSession] {
            asked.append("office")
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

    /// 019 FR-010, 003 FR-018: a teacher reads their own week through `/my/sessions`; `/sessions` is the office's.
    @Test func aTeacherReadsTheirOwnWeekWithoutTheOfficeList() async {
        let reader = FakeReader()
        let me = WeekSubject(kind: .teacher, id: "t-1")
        reader.own = [session("s-1", group: "g-1", date: "2026-12-13", "08:00", "09:00", teacher: "t-1")]
        reader.sessions[me] = reader.own

        let teacher = SubjectWeekModel(service: reader, subject: me, office: false, today: today, weekendDays: [5, 6])
        await teacher.load()
        #expect(teacher.answer == .received)
        #expect(teacher.sessions.map(\.id) == ["s-1"])
        #expect(reader.asked == ["mine"])

        let office = SubjectWeekModel(service: reader, subject: me, office: true, today: today, weekendDays: [5, 6])
        await office.load()
        #expect(office.answer == .received)
        #expect(reader.asked == ["mine", "office"])
    }

    /// 003 FR-027: the office alone reads that a lesson's teacher has left the school.
    @Test func onlyTheOfficeReadsThatTheTeacherLeft() throws {
        let days = FamilyWeekLogic.days(today: try #require(LocalDate(iso: "2026-12-15")), weekendDays: [5, 6], offset: 0)
        var lesson = FamilySession(
            id: "s1", group: "6A", date: "2026-12-15", start: "16:00", end: "17:00", status: "scheduled",
            cancelNote: nil, room: nil, teacher: "Amina", extra: false, changes: []
        )
        lesson.teacherLeft = true
        let l10n = L10n(.en), digits = SchoolDigits(arabicIndic: false)
        let office = FamilyWeekLogic.lessons(sessions: [lesson], days: days, l10n: l10n, digits: digits, marksDeparted: true)
        #expect(office.first?.statusWord == l10n.t("schedule-needs-teacher-ended"))
        let family = FamilyWeekLogic.lessons(sessions: [lesson], days: days, l10n: l10n, digits: digits)
        #expect(family.first?.statusWord == nil && family.first?.notes.isEmpty == true)
    }
}
