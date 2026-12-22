import Testing
@testable import Manbitna

@MainActor @Suite struct SpotlightTests {
    private struct Fake: SpotlightService {
        var fails = false
        func answer(_ step: SpotlightStep) async throws -> SpotlightAnswer {
            if fails { throw CancellationError() }
            return SpotlightAnswer(rows: [SpotlightRow(id: "student:s1", title: "ليلى", record: "student:s1")], total: 1)
        }
    }

    @Test func recordsWaitLongerThanTasksAndShortcutsNotAtAll() {
        #expect(SpotlightRules.pause("") == nil)
        #expect(SpotlightRules.pause("ل") == .milliseconds(80))
        #expect(SpotlightRules.pause("لي") == .milliseconds(300))
    }

    @Test func backUnwindsOneStepAtATime() async {
        let model = SpotlightModel(service: Fake())
        model.browse("student:s1")
        model.all = true
        await model.run { _ in "" }
        #expect(model.answer?.rows.map(\.id) == ["student:s1"])
        model.stepBack()
        #expect(!model.all && model.step.record == "student:s1")
        model.stepBack()
        #expect(!model.canStepBack)
    }

    @Test func aTargetOpensItsScreen() {
        #expect(spotlightRoute(SpotlightTarget(screen: "student_attendance", id: "s1"), role: "director") == SchoolRoute(.PupilAttendance, id: "s1"))
        #expect(spotlightRoute(SpotlightTarget(screen: "page", page: "my-week"), role: "teacher") == SchoolRoute(.Registers))
        #expect(spotlightRoute(SpotlightTarget(screen: "register"), role: "teacher") == nil)
    }
}
