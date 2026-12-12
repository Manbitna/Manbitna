import Testing
@testable import Manbitna

@MainActor @Suite struct GlobalSearchTests {
    private struct Fake: GlobalSearchService {
        var results = SearchResults(students: [SearchHit(kind: .student, id: "s1", title: "ليلى", detail: "1")])
        var fails = false
        func search(_ query: String) async throws -> SearchResults {
            if fails { throw CancellationError() }
            return results
        }
    }

    @Test func shortQueryNeverSearches() async {
        let model = GlobalSearchModel(service: Fake())
        model.query = "ل"
        await model.run { _ in "" }
        #expect(model.phase == .idle)
        #expect(SearchRules.normalized("  ") == nil)
        #expect(SearchRules.normalized(" لي ") == "لي")
    }

    @Test func queryReturnsGroupedHits() async {
        let model = GlobalSearchModel(service: Fake())
        model.query = "ليلى"
        await model.run { _ in "" }
        guard case .done(let results) = model.phase else { Issue.record("not done"); return }
        #expect(results.students.map(\.id) == ["s1"])
        #expect(!results.isEmpty)
    }

    @Test func emptyResultsAreEmpty() {
        #expect(SearchResults().isEmpty)
    }
}
