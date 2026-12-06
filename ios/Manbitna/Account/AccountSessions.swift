import Foundation
import Observation
import Workspace001

/// One live session of the signed-in account (001 `AccountSession`, FR-010a; 015 FR-016). The server
/// sends no token, so nothing here can sign in as another device.
struct AccountSessionItem: Equatable, Identifiable, Sendable {
    var id: String
    /// `web`, `android` or `ios`.
    var client: String
    var deviceLabel: String?
    /// RFC 3339, shown as a date and time, never as ISO text.
    var lastSeenAt: String
    var isCurrent: Bool
}

/// What the sessions list can load; a stub in tests.
protocol AccountSessionsLoading: Sendable {
    func sessions() async throws(APIError) -> [AccountSessionItem]
}

struct LiveAccountSessions: AccountSessionsLoading {
    let api: API

    func sessions() async throws(APIError) -> [AccountSessionItem] {
        let list = try await API.run { try await api.workspace.listMySessions().ok.body.json }
        return list.sessions.map {
            AccountSessionItem(
                id: $0.sessionId, client: $0.client.rawValue, deviceLabel: $0.deviceLabel,
                lastSeenAt: ISO8601DateFormatter.string(from: $0.lastSeenAt, timeZone: .gmt, formatOptions: [.withInternetDateTime]),
                isCurrent: $0.isCurrent
            )
        }
    }
}

/// The sessions of the account, loaded from the school. Until they load, or when the school cannot be
/// reached, the list holds the one session this phone knows, marked as this device (the offline case of
/// Android's list), so Account never shows an empty list.
@MainActor
@Observable
final class AccountSessionsModel {
    private(set) var sessions: [AccountSessionItem]
    private(set) var loaded = false
    @ObservationIgnored private let loader: any AccountSessionsLoading

    init(loader: any AccountSessionsLoading, thisDevice: String) {
        self.loader = loader
        sessions = [AccountSessionItem(id: "this-device", client: "ios", deviceLabel: thisDevice, lastSeenAt: "", isCurrent: true)]
    }

    func load() async {
        guard let list = try? await loader.sessions(), !list.isEmpty else { return }
        sessions = list
        loaded = true
    }
}
