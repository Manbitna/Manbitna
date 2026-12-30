import Foundation
import Testing
@testable import Manbitna

/// 005 FR-033, US8 and 033: a guardian's child-specific items, from the wire to the two places that list them.
@MainActor @Suite struct ChildItemsTests {
    private static let json = """
    {"items":[
     {"noticeId":"n1","studentId":"s1","itemType":"test_item","urgent":true,"state":"open","title":"أول","sentAt":"2026-12-20T08:00:00Z",
      "closedAt":null,"acknowledgementRequested":true,"acknowledged":false,"lastRemindedAt":"2026-12-20T09:00:00Z"},
     {"noticeId":"n2","studentId":"s2","itemType":"future_type","urgent":false,"state":"closed","title":"ثان","sentAt":"2026-12-19T08:00:00Z",
      "closedAt":"2026-12-19T10:00:00Z","acknowledgementRequested":false,"acknowledged":false,"lastRemindedAt":null}]}
    """

    private struct Reader: ChildItemReading {
        var result: Result<[ChildItem], APIError>
        func items(studentId: String?, openOnly: Bool) async throws(APIError) -> [ChildItem] { try result.get() }
    }

    private func decode() throws -> [ChildItem] {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return try decoder.decode(InboxSchemas.ChildItems.self, from: Data(Self.json.utf8)).items
    }

    @Test func theSchoolsItemsDecodeWithAnUnknownTypeAndTheReminder() throws {
        let items = try decode()
        #expect(items.map(\.noticeId) == ["n1", "n2"])
        #expect(items.map(\.isOpen) == [true, false])
        #expect(items[1].itemType == "future_type" && items[1].closedAt != nil)
    }

    /// 040 FR-014: two notes about one child are told apart by kind and date, never by their text (FR-031).
    @Test func aBehaviourNoteSaysItsKindTheChildAndTheDate() throws {
        let json = Self.json.replacingOccurrences(of: #""itemType":"test_item","urgent":true"#, with: #""itemType":"behaviour_note","kindLabel":"إشادة","praise":true,"urgent":false"#)
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        let note = try decoder.decode(InboxSchemas.ChildItems.self, from: Data(json.utf8)).items[0]
        let line = ChildItemWords.line(note, childName: "سعاد", date: "20 ديسمبر", l10n: L10n(.ar))
        #expect(line.hasPrefix("إشادة · سعاد · 20 ديسمبر") && note.praise == true)
    }

    @Test func openItemsListBeforePastOnesInTheSchoolsOrder() async throws {
        let model = ChildItemsModel(reader: Reader(result: .success(try decode())), studentId: "s1", openOnly: false)
        #expect(model.items.isEmpty)
        await model.load()
        #expect(model.current.map(\.noticeId) == ["n1"] && model.past.map(\.noticeId) == ["n2"])
        #expect(model.failure == nil)
    }

    @Test func aGuardianOpensAnItemAsAPageOfItsOwnOverHome() {
        let route = SchoolRoute(.ChildItem, id: "n1")
        #expect(route.hasRequiredArguments && !SchoolRoute(.ChildItem).hasRequiredArguments)
        #expect(SchoolAccess(role: "guardian", permissions: []).allows(.ChildItem))
        for role in ["student", "teacher", "director", "administrator", "finance_officer", "operator"] {
            #expect(!SchoolAccess(role: role, permissions: []).allows(.ChildItem))
        }
        #expect(SchoolNavigation(scope: "s").push(route).path.map(\.route) == [route])
    }
}
