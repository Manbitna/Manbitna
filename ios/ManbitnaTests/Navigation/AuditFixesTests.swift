import Testing
@testable import Manbitna

/// 017 FR-040: the small fixes of the 2026-12-12 UX audit.
@Suite struct AuditFixesTests {
    @Test func registersToDoAreListedOldestFirstAndSentOnesNewestFirst() {
        let items = [
            listing("sent-old", date: "2026-12-07", status: "submitted"),
            listing("todo-new", date: "2026-12-11", status: "untouched"),
            listing("sent-new", date: "2026-12-10", status: "submitted"),
            listing("todo-old", date: "2026-12-09", status: "in_progress"),
        ]
        #expect(items.inView("todo").map(\.session.id) == ["todo-old", "todo-new"])
        #expect(items.inView("sent").map(\.session.id) == ["sent-new", "sent-old"])
    }

    @Test func emptyIsolateIsNothing() {
        #expect(isolate("") == "")
        #expect(isolate("08:00").count == 7)
    }

    @Test func todayLineHasNoDanglingSeparatorWithoutAStartTime() {
        let l10n = L10n(.ar)
        let none = FamilyDayEntry(date: "2026-12-12", group: "الأولى أ", start: nil, end: nil, mark: .present, corrected: false)
        let line = FamilyAttendanceLogic.arrivalLine(none, l10n: l10n, digits: SchoolDigits())
        #expect(line.hasPrefix("حصة") && line.contains("الأولى أ"))
        #expect(!line.contains("·"))
        var timed = none
        timed.start = "08:00"
        #expect(FamilyAttendanceLogic.arrivalLine(timed, l10n: l10n, digits: SchoolDigits()).contains("·"))
    }
}
