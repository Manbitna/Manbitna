import Foundation
import Observation

/// The one cancel confirmation of a dated session (038 FR-047 to FR-061; Android `sessioncancel/`): the school decides
/// what this person may do and sends every label already translated.
protocol SessionCancelService: Sendable {
    func preview(_ sessionId: String) async throws(APIError) -> PresenceWire.SessionCancelPreview
    /// The group request it sent, when guardians were called.
    func cancel(_ sessionId: String, _ input: PresenceWire.SessionCancelInput) async throws(APIError) -> String?
    func restore(_ sessionId: String) async throws(APIError)
    func callGuardians(_ sessionId: String, waitingPlace: String?) async throws(APIError) -> String?
    func seen(_ sessionId: String) async throws(APIError)
}

extension LivePresenceService: SessionCancelService {
    func preview(_ sessionId: String) async throws(APIError) -> PresenceWire.SessionCancelPreview {
        let (client, m) = (api.presence, membershipId)
        return try await API.run {
            try await client.previewSessionCancellation(path: .init(membershipId: m, sessionId: sessionId)).ok.body.json
        }
    }

    func cancel(_ sessionId: String, _ input: PresenceWire.SessionCancelInput) async throws(APIError) -> String? {
        let (client, m) = (api.presence, membershipId)
        return try await API.run {
            try await client.cancelSession(path: .init(membershipId: m, sessionId: sessionId), body: .json(input)).created.body.json.presenceGroupId
        }
    }

    func restore(_ sessionId: String) async throws(APIError) {
        let (client, m) = (api.presence, membershipId)
        _ = try await API.run {
            try await client.restoreSession(path: .init(membershipId: m, sessionId: sessionId)).created
        }
    }

    func callGuardians(_ sessionId: String, waitingPlace: String?) async throws(APIError) -> String? {
        let (client, m) = (api.presence, membershipId)
        return try await API.run {
            try await client.callGuardiansAfterCancellation(
                path: .init(membershipId: m, sessionId: sessionId), body: .json(.init(waitingPlace: waitingPlace))
            ).created.body.json.presenceGroupId
        }
    }

    func seen(_ sessionId: String) async throws(APIError) {
        let (client, m) = (api.presence, membershipId)
        _ = try await API.run {
            try await client.markSessionCancellationSeen(path: .init(membershipId: m, sessionId: sessionId)).noContent
        }
    }
}

@Observable @MainActor
final class SessionCancelModel {
    typealias Reason = PresenceWire.SessionCancelReason

    private(set) var preview: PresenceWire.SessionCancelPreview?
    private(set) var failure: APIError?
    private(set) var busy = false
    var reason: Reason?
    var reasonText = ""
    var notify = false
    let call = PresenceCoverOption()
    /// The Fluent id of a missing reason, said under the choices.
    private(set) var reasonError: String?
    /// The Fluent id of what the last action did.
    private(set) var done: String?

    private let service: any SessionCancelService
    private let sessionId: String
    private let office: Bool
    /// Chosen when the confirmation opens, so a second confirm writes nothing (FR-061).
    private var cancellationId = UUID().uuidString.lowercased()

    init(service: any SessionCancelService, sessionId: String, office: Bool) {
        self.service = service
        self.sessionId = sessionId
        self.office = office
    }

    func load() async {
        do throws(APIError) {
            let p = try await service.preview(sessionId)
            let first = preview == nil
            preview = p
            failure = nil
            call.preview = p.call
            if first {
                reason = p.suggestedReason
                notify = p.noticeTicked
                call.askGuardians = p.callTicked
            }
            // The direction read it: its card leaves the home (FR-058). Losing this only leaves the card.
            if office && p.status == "cancelled" { try? await service.seen(sessionId) }
        } catch {
            failure = error
        }
    }

    /// The group request it sent, if any.
    func cancel() async -> String? {
        guard let p = preview else { return nil }
        let text = reasonText.trimmingCharacters(in: .whitespacesAndNewlines)
        reasonError = if reason == nil && p.reasonRequired {
            "session-cancel-reason-required"
        } else if reason == .other && !(3...280).contains(text.count) {
            "session-cancel-reason-text"
        } else {
            nil
        }
        guard reasonError == nil else { return nil }
        let calls = p.callOffered && call.askGuardians
        let input = PresenceWire.SessionCancelInput(
            cancellationId: cancellationId, revision: p.revision, reason: reason, reasonText: reason == .other ? text : nil,
            notifyFamilies: p.noticeOffered && notify, callGuardians: calls, waitingPlace: calls ? call.place : nil
        )
        return await act("session-cancel-done") { () async throws(APIError) -> String? in
            try await self.service.cancel(self.sessionId, input)
        }
    }

    func callGuardians() async -> String? {
        await act(nil) { () async throws(APIError) -> String? in
            try await self.service.callGuardians(self.sessionId, waitingPlace: self.call.place)
        }
    }

    func restore() async {
        _ = await act("session-restore-done") { () async throws(APIError) -> String? in
            try await self.service.restore(self.sessionId)
            return nil
        }
    }

    private func act(_ said: String?, _ block: () async throws(APIError) -> String?) async -> String? {
        guard !busy else { return nil }
        busy = true
        defer { busy = false }
        done = nil
        do throws(APIError) {
            let group = try await block()
            await reload()
            done = said
            return group
        } catch {
            // The page shows the change that refused it.
            if case .problem(let refused) = error, refused.status == 409 { await reload() }
            failure = error
            return nil
        }
    }

    private func reload() async {
        cancellationId = UUID().uuidString.lowercased()
        await load()
    }
}
