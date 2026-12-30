import Testing
@testable import Manbitna

struct LessonTagTests {
    /// 028 M03: nothing is claimed late or done while the unsent registers are unknown.
    @Test func tagsFollowTheClockAndTheUnsentRegisters() {
        let lesson = DatedLesson(id: "s", groupId: "g", group: "G", date: "2026-12-17", start: "08:00:00", end: "09:00:00", cancelled: false)
        func tag(_ time: String, _ unsent: [OutstandingRegister]?) -> LessonTag? {
            lessonTag(lesson, today: "2026-12-17", time: time, outstanding: unsent)
        }
        let own = OutstandingRegister(
            sessionId: "s", groupLabel: "G", sessionDate: "2026-12-17", startTime: "08:00", endTime: "09:00",
            teacherName: nil, hasTeacher: false, groupId: "g"
        )
        #expect(tag("08:30", nil) == .now)
        #expect(tag("10:00", nil) == nil)
        #expect(tag("10:00", []) == .done)
        #expect(tag("10:00", [own]) == .late)
    }

    /// 167 item 8: the week says «أُرسل» and the red «متأخر», as «اليوم» does.
    @Test func theWeekUsesTheWordsAndColoursOfToday() {
        #expect(LessonChip.look(.late).kind == .absent)
        #expect(LessonChip.look(.late).key == "outstanding-overdue")
        #expect(LessonChip.look(.done).kind == .present && LessonChip.look(.done).key == "register-status-submitted")
    }
}
