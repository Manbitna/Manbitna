import Foundation

/// One Spotlight row (044): a record, a task or a page. The server matches, ranks and checks access.
struct SpotlightRow: Identifiable, Equatable, Sendable {
    var id: String
    var title: String
    var subtitle: String?
    var icon: String = "search"
    var best = false
    /// Pass back as `record` to browse this record's tasks.
    var record: String?
    /// A kind of record to choose before the `task` can open.
    var needs: String?
    var task: String?
    var target: SpotlightTarget?
}

struct SpotlightTarget: Equatable, Sendable {
    var screen: String
    var id: String?
    /// The contract's `query`: `page`, and from stage 2 `date`, `student`, `mark`, `amount`, `groups`, `recipients`,
    /// `staff`, `staffName` (with report_absence), `absence`.
    var query: [String: String] = [:]

    var page: String? { query["page"] }
}

/// A value the server recognised in the typed words (FR-009): edited by putting `without` or a choice's `q` in the
/// field, so the app never parses what was typed.
struct SpotlightPart: Equatable, Sendable {
    struct Choice: Equatable, Sendable {
        var label: String
        var q: String
    }

    var kind: String
    var label: String
    var problem: String?
    var without: String
    var choices: [Choice] = []
}

struct SpotlightAnswer: Equatable, Sendable {
    var rows: [SpotlightRow] = []
    var total = 0
    var suggestion: String?
    var parts: [SpotlightPart] = []
    /// Set with a date part: past it, «أمس» means another day, so the answer is asked again (FR-013).
    var validUntil: Date?

    func isStale(at now: Date) -> Bool { validUntil.map { now >= $0 } ?? false }
}

/// What is being looked at: typed words, a task waiting for its target, or one record's tasks.
struct SpotlightStep: Hashable, Sendable {
    var q = ""
    var task: String?
    var record: String?
    var all = false
}

protocol SpotlightService: Sendable {
    func answer(_ step: SpotlightStep) async throws -> SpotlightAnswer
}

/// Records are asked for from two characters; tasks and pages answer from the first one (FR-004).
enum SpotlightRules {
    static let minimumLength = 2

    static func pause(_ q: String) -> Duration? {
        q.isEmpty ? nil : .milliseconds(q.count >= minimumLength ? 300 : 80)
    }
}

@MainActor @Observable
final class SpotlightModel {
    private let service: any SpotlightService
    private var generation = 0

    var query = ""
    private(set) var task: String?
    private(set) var record: String?
    var all = false
    private(set) var answer: SpotlightAnswer?
    private(set) var loading = false
    private(set) var failure: String?
    private(set) var attempt = 0
    /// The answer outlived its `validUntil` when a row was chosen: it is being asked again (FR-013).
    var stale = false

    init(service: any SpotlightService) { self.service = service }

    /// Whether a row of the current answer may open now; a stale answer is asked again instead.
    func mayOpen(at now: Date = Date()) -> Bool {
        guard answer?.isStale(at: now) == true else { return true }
        stale = true
        attempt += 1
        return false
    }

    var step: SpotlightStep {
        SpotlightStep(q: query.trimmingCharacters(in: .whitespacesAndNewlines), task: task, record: record, all: all)
    }

    var canStepBack: Bool { all || task != nil || record != nil }

    func browse(_ record: String) { self.record = record; task = nil; query = "" }
    func choose(task: String) { self.task = task; query = "" }
    func retry() { failure = nil; attempt += 1 }

    /// One step at a time: all results, then the task or record chosen (FR-002).
    func stepBack() {
        if all { all = false } else if task != nil { task = nil } else { record = nil }
    }

    /// Asks for the current step; an older answer arrives unseen (FR-004).
    func run(message: (Error) -> String) async {
        generation += 1
        let mine = generation
        let asked = step
        loading = true
        do {
            let found = try await service.answer(asked)
            guard !Task.isCancelled, mine == generation, step == asked else { return }
            answer = found
            failure = nil
        } catch {
            guard !Task.isCancelled, mine == generation, !(error is CancellationError) else { return }
            failure = message(error)
        }
        loading = false
    }
}
