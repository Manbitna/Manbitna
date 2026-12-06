import Foundation
import Observation

/// Port of Android `ChangesViewModel`: the sessions of a window, the drafted one-off changes and
/// holidays waiting to be published, and previewing and publishing the selected ones together.
@Observable @MainActor
final class ChangesModel: Failing {
    static let kinds = ["room", "time", "teacher", "cancel", "restore", "add"]

    enum Notice: Equatable {
        case drafted, discarded, published
    }

    var loading = false
    var failure: APIError?
    private(set) var sessions: [Sched.Session] = []
    private(set) var draftChanges: [Sched.Change] = []
    private(set) var draftExceptions: [Sched.Exception] = []
    private(set) var selectedChangeIds = Set<String>()
    private(set) var selectedExceptionIds = Set<String>()
    private(set) var preview: Sched.ChangesPreview?
    private(set) var notice: Notice?
    private(set) var answered = false
    private(set) var groups: [Sched.Ref] = []
    private(set) var teachers: [Sched.Ref] = []
    private(set) var rooms: [Sched.Ref] = []

    @ObservationIgnored private let service: any ChangesService
    @ObservationIgnored private var window: (from: String, to: String)?

    init(service: any ChangesService) {
        self.service = service
    }

    func clearFailure() { failure = nil }
    func clearNotice() { notice = nil }

    /// A change needs a written reason of at least three characters.
    static func isReasonValid(_ reason: String) -> Bool {
        reason.trimmingCharacters(in: .whitespacesAndNewlines).count >= 3
    }

    var hasSelection: Bool { !selectedChangeIds.isEmpty || !selectedExceptionIds.isEmpty }

    func toggleChange(_ id: String) {
        if !selectedChangeIds.insert(id).inserted { selectedChangeIds.remove(id) }
        preview = nil
    }

    func toggleException(_ id: String) {
        if !selectedExceptionIds.insert(id).inserted { selectedExceptionIds.remove(id) }
        preview = nil
    }

    func load(from: String, to: String) async {
        window = (from, to)
        let ok = await attempt {
            sessions = try await service.sessions(from: from, to: to)
            try await reloadDrafts()
            groups = try await service.groupChoices()
            teachers = try await service.teacherChoices()
            rooms = try await service.roomChoices()
            preview = nil
        }
        if ok { answered = true }
    }

    /// Reads the drafts again and selects every one of them: publishing is the default, leaving one out
    /// is the choice.
    private func reloadDrafts() async throws {
        draftChanges = try await service.changes(draftOnly: true)
        draftExceptions = try await service.exceptions(draftOnly: true)
        selectedChangeIds = Set(draftChanges.map(\.id))
        selectedExceptionIds = Set(draftExceptions.map(\.id))
    }

    @discardableResult
    func draft(_ change: Sched.ChangeDraft) async -> Bool {
        guard Self.isReasonValid(change.reason) else {
            failure = .problem(APIProblem(status: 422, code: "validation_failed", title: "", errors: ["reason": "required"]))
            return false
        }
        notice = nil
        let ok = await attempt {
            let created = try await service.draft(change)
            draftChanges = try await service.changes(draftOnly: true)
            selectedChangeIds.insert(created.id)
            preview = nil
        }
        if ok { notice = .drafted }
        return ok
    }

    @discardableResult
    func discard(_ id: String) async -> Bool {
        notice = nil
        let ok = await attempt {
            try await service.discard(changeId: id)
            draftChanges = try await service.changes(draftOnly: true)
            selectedChangeIds.remove(id)
            preview = nil
        }
        if ok { notice = .discarded }
        return ok
    }

    @discardableResult
    func previewPublish() async -> Bool {
        await attempt {
            preview = try await service.previewPublish(
                changeIds: selectedChangeIds.sorted(), exceptionIds: selectedExceptionIds.sorted()
            )
        }
    }

    @discardableResult
    func publishSelected() async -> Bool {
        notice = nil
        let ok = await attempt {
            try await service.publish(changeIds: selectedChangeIds.sorted(), exceptionIds: selectedExceptionIds.sorted())
            preview = nil
            try await reloadDrafts()
            if let window { sessions = try await service.sessions(from: window.from, to: window.to) }
        }
        if ok { notice = .published }
        return ok
    }
}
