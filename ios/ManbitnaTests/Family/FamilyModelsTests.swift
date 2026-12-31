import Foundation
import Testing
@testable import Manbitna

/// The family screens' rules (US2; 015 FR-004, FR-033, FR-035): which child a page shows, what today says,
/// the week as lessons, and the states that must never read as one another.
@MainActor
struct FamilyModelsTests {
    private let ilyes = FamilyChild(id: "c-1", name: " عبد الرحمن بن علي ", isPayer: true, status: "enrolled")
    private let souad = FamilyChild(id: "c-2", name: "عبد الله بن علي", isPayer: false, status: "withdrawn")

    // MARK: Child choice

    @Test func aChildNamedByTheRouteWinsWhenItIsNotTheDefault() {
        let children = [ilyes, souad]
        #expect(FamilyChildChoice.resolve(children: children, route: "c-2", remembered: "c-1")?.id == "c-2")
    }

    @Test func theRememberedChoiceHoldsWhenTheRouteIsOnlyTheDefaultChild() {
        let children = [ilyes, souad]
        #expect(FamilyChildChoice.resolve(children: children, route: "c-1", remembered: "c-2")?.id == "c-2")
        #expect(FamilyChildChoice.resolve(children: children, route: nil, remembered: "c-2")?.id == "c-2")
    }

    @Test func aChildTheSchoolDidNotListIsNeverChosen() {
        let children = [ilyes, souad]
        #expect(FamilyChildChoice.resolve(children: children, route: "stranger", remembered: "other")?.id == "c-1")
        #expect(FamilyChildChoice.resolve(children: [], route: "c-1", remembered: "c-1") == nil)
    }

    @Test func compoundNamesAreKeptWhole() {
        #expect(ilyes.trimmedName == "عبد الرحمن بن علي")
        #expect(souad.trimmedName != ilyes.trimmedName)
        #expect(souad.archived && !ilyes.archived)
        #expect(souad.statusKey == "family-not-enrolled" && ilyes.statusKey == "student-status-enrolled-male")
    }

    // MARK: Attendance

    private func entry(_ date: String, _ mark: MbAttendanceMark, start: String? = nil, group: String = "أ") -> FamilyDayEntry {
        FamilyDayEntry(date: date, group: group, start: start, end: nil, mark: mark, corrected: false)
    }

    @Test func theStripShortensOnlyTheSchoolsUnrenamedDefaultWord() {
        let short = MbAttendanceWords(present: "حاضر", absent: "غائب", late: "متأخر", excused: "بعذر", unmarked: "—")
        let full = MbAttendanceWords(present: "حاضر", absent: "غائب", late: "متأخر", excused: "غائب بعذر", unmarked: "—")
        func attendance(excused: String, late: String) -> FamilyAttendance {
            FamilyAttendance(
                studentId: "c-1", studentName: "",
                labels: [.present: "حاضر", .absent: "غائب", .late: late, .excused: excused], entries: []
            )
        }
        let kept = attendance(excused: "غائب بعذر", late: "متأخر")
        #expect(kept.stripWords(fallback: short, full: full).excused == "بعذر")
        #expect(kept.words(fallback: short).excused == "غائب بعذر")
        let renamed = attendance(excused: "مستأذن", late: "تأخّر")
        #expect(renamed.stripWords(fallback: short, full: full).excused == "مستأذن")
        #expect(renamed.stripWords(fallback: short, full: full).late == "تأخّر")
    }

    @Test func historyIsNewestFirstAndTheLaterSessionComesFirst() {
        let ordered = FamilyAttendanceLogic.historyOrder([
            entry("2026-12-01", .present, start: "08:00"), entry("2026-12-03", .late, start: "08:00"),
            entry("2026-12-03", .absent, start: "10:00"),
        ])
        #expect(ordered.map(\.mark) == [.absent, .late, .present])
    }

    @Test func aDayReadsAsItsWorstMarkAndNothingReleasedIsNotAbsent() {
        #expect(FamilyAttendanceLogic.dayMark([entry("d", .present), entry("d", .late)]) == .late)
        #expect(FamilyAttendanceLogic.dayMark([entry("d", .excused), entry("d", .present)]) == .excused)
        #expect(FamilyAttendanceLogic.dayMark([entry("d", .present), entry("d", .absent)]) == .absent)
        #expect(FamilyAttendanceLogic.dayMark([]) == nil)
    }

    private func session(_ day: String, status: String = "scheduled") -> FamilySession {
        FamilySession(
            id: "s-\(day)-\(status)", group: "أ", date: day, start: "08:00", end: "09:00", status: status,
            cancelNote: nil, room: nil, teacher: nil, extra: false, changes: []
        )
    }

    @Test func todayTellsNoClassFromAClassWithoutAPublishedMark() {
        let marked = [entry("2026-12-06", .present)]
        let held = [session("2026-12-06")]
        let cancelled = [session("2026-12-06", status: "cancelled")]
        #expect(FamilyTodayStatus.of(todayEntries: marked, todaySessions: held, unavailable: false) == .marked)
        #expect(FamilyTodayStatus.of(todayEntries: [], todaySessions: held, unavailable: false) == .notPublished)
        #expect(FamilyTodayStatus.of(todayEntries: [], todaySessions: [], unavailable: false) == .noClass)
        #expect(FamilyTodayStatus.of(todayEntries: [], todaySessions: cancelled, unavailable: false) == .noClass)
        #expect(FamilyTodayStatus.of(todayEntries: [], todaySessions: nil, unavailable: false) == .loading)
        #expect(FamilyTodayStatus.of(todayEntries: [], todaySessions: nil, unavailable: true) == .unavailable)
        #expect(FamilyTodayStatus.of(todayEntries: [], todaySessions: [], unavailable: true) == .noClass)
    }

    @Test func aWeekendDayIsOnTheStripOnlyWithAClassOrAMark() throws {
        let week = FamilyWeekLogic.days(today: try #require(LocalDate(iso: "2026-12-06")), weekendDays: [5, 6], offset: 0)
        let friday = try #require(LocalDate(iso: "2026-12-11"))
        #expect(FamilyAttendanceLogic.stripDays(week: week, weekendDays: [5, 6], active: []).count == 5)
        #expect(FamilyAttendanceLogic.stripDays(week: week, weekendDays: [5, 6], active: [friday]).contains(friday))
    }

    // MARK: Week

    @Test func theWeekStartsAfterTheWeekendAndMovesBySevenDays() throws {
        let today = try #require(LocalDate(iso: "2026-12-06"))
        let thisWeek = FamilyWeekLogic.days(today: today, weekendDays: [5, 6], offset: 0)
        #expect(thisWeek.count == 7 && FamilyWeekLogic.iso(thisWeek[0]) == "2026-12-06")
        #expect(FamilyWeekLogic.iso(FamilyWeekLogic.days(today: today, weekendDays: [5, 6], offset: 1)[0]) == "2026-12-13")
        #expect(FamilyWeekLogic.iso(FamilyWeekLogic.days(today: today, weekendDays: [5, 6], offset: -1)[0]) == "2026-11-29")
        // Half-open window: the day after the last day closes it.
        #expect(FamilyWeekLogic.window(of: thisWeek)?.from == "2026-12-06")
        #expect(FamilyWeekLogic.window(of: thisWeek)?.to == "2026-12-13")
    }

    @Test func lessonsCarryTheirWordAndLeaveOutWhatIsOutsideTheWeek() throws {
        let days = FamilyWeekLogic.days(today: try #require(LocalDate(iso: "2026-12-06")), weekendDays: [5, 6], offset: 0)
        var moved = session("2026-12-07")
        moved.room = "قاعة 3"
        moved.changes = [FamilySessionChange(field: "room", usualRoom: "قاعة 1")]
        var cancelled = session("2026-12-08", status: "cancelled")
        cancelled.cancelNote = "عطلة"
        var extra = session("2026-12-09")
        extra.extra = true
        let l10n = L10n(.en)
        let lessons = FamilyWeekLogic.lessons(
            sessions: [moved, cancelled, extra, session("2026-12-20"), session("2026-12-10")], days: days, l10n: l10n,
            digits: SchoolDigits(arabicIndic: false)
        )
        #expect(lessons.count == 4)
        #expect(lessons[0].dayIndex == 1 && lessons[0].statusWord == l10n.t("schedule-chip-changed"))
        #expect(lessons[0].notes == [l10n.t("schedule-mark-room", "قاعة 3", "قاعة 1")])
        #expect(lessons[1].cancelled && lessons[1].statusWord == l10n.t("schedule-chip-cancelled"))
        #expect(lessons[1].notes == [l10n.t("schedule-cancel-note", "عطلة")])
        #expect(lessons[2].statusWord == l10n.t("extra-mark") && lessons[2].extra)
        #expect(lessons[3].statusWord == nil && lessons[3].startMinute == 480 && lessons[3].endMinute == 540)
    }

    @Test func aMovedLessonSaysTheDayItLeft() throws {
        let days = FamilyWeekLogic.days(today: try #require(LocalDate(iso: "2026-12-06")), weekendDays: [5, 6], offset: 0)
        var moved = session("2026-12-07")
        moved.movedFrom = "2026-12-06"
        let l10n = L10n(.en)
        let digits = SchoolDigits(arabicIndic: false)
        let lesson = try #require(FamilyWeekLogic.lessons(sessions: [moved], days: days, l10n: l10n, digits: digits).first)
        #expect(lesson.statusWord == l10n.t("schedule-chip-changed"))
        let day = formatDayDate(try #require(LocalDate(iso: "2026-12-06")), language: "en", monthNames: nil, digits: digits)
        #expect(lesson.notes == [l10n.t("schedule-mark-moved", day)])
    }

    @Test func lessonTimesUseTheSchoolsDigits() throws {
        let days = FamilyWeekLogic.days(today: try #require(LocalDate(iso: "2026-12-06")), weekendDays: [5, 6], offset: 0)
        let lessons = FamilyWeekLogic.lessons(
            sessions: [session("2026-12-06")], days: days, l10n: L10n(.ar), digits: SchoolDigits(arabicIndic: true)
        )
        #expect(lessons.first?.timeLabel == "\u{2066}٠٨:٠٠\u{200E}–\u{2060}\u{200E}٠٩:٠٠\u{2069}")
    }

    // MARK: Models

    private struct Reader: FamilyReading {
        var childList: Result<[FamilyChild], APIError> = .success([])
        var attendanceRead: Result<FamilyAttendance, APIError> = .failure(.transport(.offline))
        var sessionList: Result<[FamilySession], APIError> = .success([])

        func children() async throws(APIError) -> [FamilyChild] { try childList.get() }
        func childProfile(studentId: String) async throws(APIError) -> FamilyProfile { throw .transport(.offline) }
        func ownProfile() async throws(APIError) -> FamilyProfile { throw .transport(.offline) }
        func attendance(studentId: String?) async throws(APIError) -> FamilyAttendance { try attendanceRead.get() }
        func sessions(studentId: String, from: String, to: String) async throws(APIError) -> [FamilySession] {
            try sessionList.get()
        }
        func weekendDays() async throws(APIError) -> [Int] { [5, 6] }
    }

    private func subjectModel(_ reader: Reader, route: String? = nil, memory: FamilyMemory = FamilyMemory()) -> FamilySubjectModel {
        FamilySubjectModel(reader: reader, membershipId: "m-1", isGuardian: true, routeChild: route, memory: memory)
    }

    @Test func switchingChildKeepsTheChoiceAndOnlyTakesListedChildren() async {
        let memory = FamilyMemory()
        let model = subjectModel(Reader(childList: .success([ilyes, souad])), memory: memory)
        await model.load()
        #expect(model.subject?.id == "c-1" && model.subject?.name == "عبد الرحمن بن علي")
        model.select("c-2")
        #expect(model.subject?.id == "c-2" && memory.chosen(in: "m-1") == "c-2")
        model.select("stranger")
        #expect(model.subject?.id == "c-2")
        let next = subjectModel(Reader(childList: .success([ilyes, souad])), route: "c-1", memory: memory)
        await next.load()
        #expect(next.subject?.id == "c-2")
        // 012 FR-023: a page kept open follows a choice made elsewhere.
        memory.choose("c-1", in: "m-1")
        next.followChoice()
        #expect(next.subject?.id == "c-1")
        // A child opened from search is the selected one everywhere.
        let opened = subjectModel(Reader(childList: .success([ilyes, souad])), route: "c-2", memory: memory)
        await opened.load()
        #expect(memory.chosen(in: "m-1") == "c-2")
    }

    @Test func noChildrenAndNoAnswerAreDifferentStates() async {
        let none = subjectModel(Reader(childList: .success([])))
        #expect(!none.settled)
        await none.load()
        #expect(none.settled && none.subject == nil && none.failure == nil)

        let forbidden = APIProblem(status: 403, code: "forbidden", title: "", errors: nil)
        let refused = subjectModel(Reader(childList: .failure(.problem(forbidden))))
        await refused.load()
        #expect(refused.subject == nil && refused.failure != nil)
    }

    @Test func attendanceIsLoadingThenAnswersOrIsUnavailable() async throws {
        let subject = FamilySubject(id: "c-1", name: "عبد الرحمن", isOwn: false)
        let today = try #require(LocalDate(iso: "2026-12-06"))
        let unavailable = FamilyAttendanceModel(
            subject: subject, reader: Reader(), membershipId: "m-1", today: today, memory: FamilyMemory()
        )
        #expect(unavailable.todayStatus == .loading && unavailable.attendance == nil && unavailable.failure == nil)
        await unavailable.load()
        #expect(unavailable.attendance == nil && unavailable.failure != nil)

        let read = FamilyAttendance(studentId: "c-1", studentName: "عبد الرحمن بن علي", labels: [:], entries: [])
        let empty = FamilyAttendanceModel(
            subject: subject, reader: Reader(attendanceRead: .success(read), sessionList: .success([session("2026-12-06")])),
            membershipId: "m-1", today: today, memory: FamilyMemory()
        )
        await empty.load()
        #expect(empty.attendance != nil && empty.entries.isEmpty && empty.failure == nil)
        #expect(empty.todayStatus == .notPublished)
    }

    @Test func aWeekWithoutAnAnswerIsUnavailableNeverEmpty() async throws {
        let subject = FamilySubject(id: "c-1", name: "عبد الرحمن", isOwn: false)
        let today = try #require(LocalDate(iso: "2026-12-06"))
        let down = FamilyWeekModel(
            subject: subject, reader: Reader(sessionList: .failure(.transport(.timeout))), membershipId: "m-1", today: today,
            memory: FamilyMemory()
        )
        #expect(down.answer == .waiting)
        await down.load()
        #expect(down.answer == .unavailable)

        let quiet = FamilyWeekModel(subject: subject, reader: Reader(), membershipId: "m-1", today: today, memory: FamilyMemory())
        await quiet.load()
        #expect(quiet.answer == .received && quiet.sessions.isEmpty)
        quiet.next()
        #expect(quiet.answer == .waiting && quiet.offset == 1)
        quiet.current()
        #expect(quiet.offset == 0)
    }
}
