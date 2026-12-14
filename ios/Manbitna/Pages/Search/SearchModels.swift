import Foundation

/// One result of the global search (017 FR-037): a student, a family (guardian) or a staff member.
struct SearchHit: Identifiable, Equatable, Sendable {
    enum Kind: String, Sendable { case student, guardian, staff }

    var kind: Kind
    var id: String
    var title: String
    var detail: String?
}

/// The three result groups; a group the role may not search stays empty and is not drawn.
struct SearchResults: Equatable, Sendable {
    var students: [SearchHit] = []
    var guardians: [SearchHit] = []
    var staff: [SearchHit] = []

    var isEmpty: Bool { students.isEmpty && guardians.isEmpty && staff.isEmpty }
}

/// Search across students, families and staff. Today the live service composes the three directory reads
/// the roles already have (002 and 003); the shared JSON search API (012 R10) replaces it behind this port.
protocol GlobalSearchService: Sendable {
    func search(_ query: String) async throws -> SearchResults
}

/// The least a search is asked to answer: two characters, as the web (`search-hint`).
enum SearchRules {
    static let minimumLength = 2
    static let perGroup = 5

    static func normalized(_ query: String) -> String? {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return text.count >= minimumLength ? text : nil
    }
}

@MainActor @Observable
final class GlobalSearchModel {
    enum Phase: Equatable { case idle, loading, done(SearchResults), failed(String) }

    private let service: any GlobalSearchService
    private var generation = 0

    var query = ""
    private(set) var phase: Phase = .idle

    init(service: any GlobalSearchService) { self.service = service }

    /// The query that is worth sending; nil while it is too short.
    var effectiveQuery: String? { SearchRules.normalized(query) }

    func prepare() {
        generation += 1
        phase = effectiveQuery == nil ? .idle : .loading
    }

    /// Runs the current query; a newer query makes an older answer arrive unseen.
    func run(message: (Error) -> String) async {
        generation += 1
        let mine = generation
        guard let text = effectiveQuery else {
            phase = .idle
            return
        }
        phase = .loading
        do {
            let results = try await service.search(text)
            guard !Task.isCancelled, mine == generation, effectiveQuery == text else { return }
            phase = .done(results)
        } catch {
            guard !Task.isCancelled, mine == generation, effectiveQuery == text, !(error is CancellationError) else { return }
            phase = .failed(message(error))
        }
    }
}
