import Testing
@testable import Manbitna

/// The guardian's change card and the push that opens a changed lesson (066 FR-032 to FR-033).
@MainActor
struct FamilyChangeCardsTests {
    private final class Script: FamilyChangeService, @unchecked Sendable {
        var failing = false
        private(set) var dismissed: [(String, [LessonWire.ItemRef])] = []

        func cards() async throws -> [LessonWire.FamilyCard] {
            if failing { throw APIError.transport(.timeout) }
            return [FamilyChangeCardsTests.card]
        }

        func dismiss(studentId: String, items: [LessonWire.ItemRef]) async throws {
            if failing { throw APIError.transport(.timeout) }
            dismissed.append((studentId, items))
        }
    }

    nonisolated static let card = LessonWire.FamilyCard(
        studentId: "s1", childName: "Adam", more: 0, items: [
            .init(value1: .init(source: .timetableChange, id: "c1"), value2: .init(group: "G", before: "Tue 08:00", now: "Tue 10:30", scope: .once)),
        ]
    )

    @Test func seenSendsWhatTheCardShowedAndHidesIt() async {
        let script = Script()
        let model = FamilyChangeCardsModel(service: script)
        await model.load()
        await model.seen(model.cards[0])
        #expect(script.dismissed.first?.0 == "s1")
        #expect(script.dismissed.first?.1.map(\.id) == ["c1"])
        #expect(model.cards.isEmpty)
    }

    @Test func withoutAConnectionTheCardStays() async {
        let script = Script()
        let model = FamilyChangeCardsModel(service: script)
        await model.load()
        script.failing = true
        await model.load()
        await model.seen(model.cards[0])
        #expect(model.cards.count == 1)
        #expect(model.failure == .transport(.timeout))
    }

    @Test func thePushOpensTheChildsWeekOnTheLesson() {
        let route = InboxSchemas.LinkTarget.route(destination: "family_week", id: "s1", date: "2027-01-12", noticeId: nil)
        #expect(route == SchoolRoute(.FamilyWeek, id: "s1", date: "2027-01-12"))
        let teacher = InboxSchemas.LinkTarget.route(destination: "teacher_week", id: nil, date: "2027-01-12", noticeId: nil)
        #expect(teacher == SchoolRoute(.Week, date: "2027-01-12"))
    }
}
