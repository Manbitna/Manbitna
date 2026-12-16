import Foundation
import Suggestions030

typealias SugWire = Suggestions030.Components.Schemas

/// The suggestion box (030). The school checks access again on every call.
protocol SuggestionsService: Sendable {
    func access() async throws(APIError) -> SugWire.Access
    func list(answered: Bool, cursor: String?) async throws(APIError) -> SugWire.SuggestionPage
    /// Marks an author's answer as seen.
    func get(_ id: String) async throws(APIError) -> SugWire.Suggestion
    func send(id: String, text: String) async throws(APIError) -> SugWire.Suggestion
    func act(
        _ id: String, version: Int, state: String, explanation: String?, correctionReason: String?
    ) async throws(APIError) -> SugWire.Suggestion
    func participation(staff: Bool, guardians: Bool, reason: String) async throws(APIError) -> SugWire.Access
}

struct LiveSuggestionsService: SuggestionsService {
    let client: Suggestions030.Client
    let membershipId: String

    func access() async throws(APIError) -> SugWire.Access {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.getSuggestionAccess(path: .init(membershipId: id)).ok.body.json }
    }

    func list(answered: Bool, cursor: String?) async throws(APIError) -> SugWire.SuggestionPage {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.listSuggestions(path: .init(membershipId: id), query: .init(state: answered ? .answered : .open, cursor: cursor)).ok.body.json
        }
    }

    func get(_ suggestionId: String) async throws(APIError) -> SugWire.Suggestion {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.getSuggestion(path: .init(membershipId: id, suggestionId: suggestionId)).ok.body.json }
    }

    func send(id suggestionId: String, text: String) async throws(APIError) -> SugWire.Suggestion {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.sendSuggestion(path: .init(membershipId: id), body: .json(.init(id: suggestionId, text: text))).created.body.json
        }
    }

    func act(
        _ suggestionId: String, version: Int, state: String, explanation: String?, correctionReason: String?
    ) async throws(APIError) -> SugWire.Suggestion {
        let (client, id) = (client, membershipId)
        return try await API.run {
            guard let state = Operations.ActOnSuggestion.Input.Body.JsonPayload.StatePayload(rawValue: state) else {
                throw APIError.transport(.unrecognized)
            }
            return try await client.actOnSuggestion(
                path: .init(membershipId: id, suggestionId: suggestionId),
                body: .json(.init(version: version, state: state, explanation: explanation, correctionReason: correctionReason))
            ).ok.body.json
        }
    }

    func participation(staff: Bool, guardians: Bool, reason: String) async throws(APIError) -> SugWire.Access {
        let (client, id) = (client, membershipId)
        return try await API.run {
            try await client.setSuggestionParticipation(
                path: .init(membershipId: id), body: .json(.init(staff: staff, guardians: guardians, reason: reason))
            ).ok.body.json
        }
    }
}

/// The school's text rule (`domain::suggestions::text`): the same trim, counted in code points.
enum SuggestionText {
    static let max = 1000

    static func trimmed(_ text: String) -> String { text.trimmingCharacters(in: CharacterSet(charactersIn: " \t\r\n")) }
    static func count(_ text: String) -> Int { text.unicodeScalars.count }
    static func valid(_ text: String) -> Bool {
        let t = trimmed(text)
        return !t.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && count(t) <= max
    }
}

extension APIError {
    /// The school's message under a field of a `422`.
    func fieldMessage(_ field: String) -> String? {
        if case .problem(let problem) = self { problem.errors?[field] } else { nil }
    }

    var isStale: Bool {
        if case .problem(let problem) = self { problem.status == 409 } else { false }
    }
}

/// Puts the navigation entry up once the school says the box exists for this person (FR-001). A failed
/// call leaves what was known.
@MainActor
enum SuggestionAccessCheck {
    static func verify(app: AppModel) async {
        guard let context = app.context, !["student", "operator"].contains(context.role),
              let scope = app.navigationScopeID else { return }
        let service = LiveSuggestionsService(client: app.api.suggestions, membershipId: context.membershipId)
        guard let access = try? await service.access(), app.navigationScopeID == scope else { return }
        app.suggestionBox = access.visible
    }
}

/// The unsent suggestion (FR-003): its text and id stay after a failed send, so a retry cannot make a
/// second entry, and both go when the school or role changes. Held only by the open form, never saved.
@MainActor @Observable
final class SuggestionDraft {
    var text = ""
    private(set) var sendId: String?
    private(set) var sending = false
    private(set) var sent = false
    private(set) var failure: APIError?

    private let service: any SuggestionsService
    private let currentScope: () -> String?
    private let scope: String?

    init(service: any SuggestionsService, currentScope: @escaping () -> String?) {
        self.service = service
        self.currentScope = currentScope
        scope = currentScope()
    }

    var canSend: Bool { !sending && SuggestionText.valid(text) }

    /// True when the school confirmed the entry.
    @discardableResult func send() async -> Bool {
        guard keepsContext(), canSend else { return false }
        let id = sendId ?? UUIDv7.string()
        sendId = id
        sending = true
        sent = false
        failure = nil
        defer { sending = false }
        do throws(APIError) {
            let saved = try await service.send(id: id, text: SuggestionText.trimmed(text))
            guard keepsContext() else { return false }
            // A different saved text is an earlier try that did arrive: what is typed stays, as a new draft.
            if saved.text == SuggestionText.trimmed(text) { text = "" }
            sendId = nil
            sent = true
            return true
        } catch {
            if keepsContext() { failure = error }
            return false
        }
    }

    /// Clears the draft when the school or role is no longer the one it was written in.
    @discardableResult func keepsContext() -> Bool {
        if currentScope() == scope { return true }
        text = ""
        sendId = nil
        sent = false
        failure = nil
        return false
    }
}

/// The box: the director's queue, or the person's own entries under the form.
@MainActor @Observable
final class SuggestionsListModel {
    private(set) var access: SugWire.Access?
    private(set) var items: [SugWire.Suggestion] = []
    private(set) var next: String?
    private(set) var loading = false
    private(set) var failure: APIError?
    var answered = false

    /// The director's unsaved switches; nil shows what the school has.
    var choice: (staff: Bool, guardians: Bool)?
    var reason = ""
    private(set) var saving = false
    private(set) var choiceSaved = false
    private(set) var choiceFailure: APIError?

    let service: any SuggestionsService
    let draft: SuggestionDraft

    init(service: any SuggestionsService, currentScope: @escaping () -> String?) {
        self.service = service
        draft = SuggestionDraft(service: service, currentScope: currentScope)
    }

    func reload() async { await fetch(cursor: nil) }
    func more() async { if let next { await fetch(cursor: next) } }

    func show(answered: Bool) async {
        guard answered != self.answered else { return }
        self.answered = answered
        items = []
        next = nil
        await reload()
    }

    private func fetch(cursor: String?) async {
        let wanted = answered
        loading = true
        defer { loading = false }
        do throws(APIError) {
            if cursor == nil { access = try await service.access() }
            let page = try await service.list(answered: wanted, cursor: cursor)
            guard wanted == answered else { return }
            items = cursor == nil ? page.items : items + page.items
            next = page.nextCursor
            failure = nil
        } catch {
            if wanted == answered { failure = error }
        }
    }

    func send() async {
        if await draft.send() { await reload() }
    }

    func saveParticipation() async {
        guard let access, !saving else { return }
        let wanted = choice ?? (access.staffEnabled, access.guardiansEnabled)
        saving = true
        choiceSaved = false
        choiceFailure = nil
        defer { saving = false }
        do throws(APIError) {
            self.access = try await service.participation(staff: wanted.staff, guardians: wanted.guardians, reason: reason)
            choice = nil
            reason = ""
            choiceSaved = true
        } catch { choiceFailure = error }
    }
}

/// One suggestion. The director acts on the version shown; a stale one shows the newer state first.
@MainActor @Observable
final class SuggestionDetailModel {
    private(set) var item: SugWire.Suggestion?
    private(set) var canReview = false
    private(set) var failure: APIError?
    private(set) var actionFailure: APIError?
    private(set) var stale = false
    private(set) var saved = false
    private(set) var acting = false
    var decision = "adopted"
    var explanation = ""
    var reason = ""

    private let service: any SuggestionsService
    private let id: String

    init(service: any SuggestionsService, id: String) {
        self.service = service
        self.id = id
    }

    var decided: Bool { item?.state == .adopted || item?.state == .deferred }

    func load() async {
        do throws(APIError) {
            canReview = try await service.access().canReview
            item = try await service.get(id)
            failure = nil
        } catch { failure = error }
    }

    func startReview() async { await act("review", explanation: nil, correctionReason: nil) }
    func decide() async { await act(decision, explanation: explanation, correctionReason: decided ? reason : nil) }

    private func act(_ state: String, explanation: String?, correctionReason: String?) async {
        guard let item, !acting else { return }
        acting = true
        stale = false
        saved = false
        actionFailure = nil
        defer { acting = false }
        do throws(APIError) {
            self.item = try await service.act(
                item.id, version: item.version, state: state, explanation: explanation, correctionReason: correctionReason
            )
            if explanation != nil {
                self.explanation = ""
                reason = ""
                saved = true
            }
        } catch {
            if error.isStale {
                await load()
                stale = true
            } else {
                actionFailure = error
            }
        }
    }
}
