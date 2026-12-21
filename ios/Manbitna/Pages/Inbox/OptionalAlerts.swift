import Foundation
import Observation

// «Turn off alerts» on the alert preferences screen (037 FR-015, T051). It switches every optional category off
// (and back on) through the notification-preferences API and never touches the device registration, so the
// mandatory categories (urgent presence requests, essential notices, cover action) keep arriving. The
// registration goes only with sign-out or the phone's own refusal.

struct NotificationCategory: Equatable, Sendable, Identifiable {
    var id: String
    var mandatory: Bool
    var enabled: Bool
}

protocol NotificationCategoryService: Sendable {
    func categories() async throws(APIError) -> [NotificationCategory]
    /// One optional category; the school refuses a mandatory one.
    func set(category: String, enabled: Bool, key: String) async throws(APIError)
}

@Observable @MainActor
final class OptionalAlertsModel {
    private(set) var categories: [NotificationCategory]?
    private(set) var busy = false

    private let service: any NotificationCategoryService
    init(service: any NotificationCategoryService) { self.service = service }

    private var optional: [NotificationCategory] { (categories ?? []).filter { !$0.mandatory } }

    /// Whether the button is offered: the school lists at least one optional category.
    var offered: Bool { !optional.isEmpty }

    /// Every optional category is off: the button then turns them back on.
    var allOff: Bool { offered && optional.allSatisfy { !$0.enabled } }

    func load() async throws(APIError) {
        categories = try await service.categories()
    }

    func set(category: String, enabled: Bool, key: String) async throws(APIError) {
        try await service.set(category: category, enabled: enabled, key: key)
        try await load()
    }

    /// Off for every optional category still on, or back on for all when they are all off. Mandatory
    /// categories are never sent. Re-reads the list afterwards, also after a failure part way.
    func toggle() async throws(APIError) {
        let turnOn = allOff
        busy = true
        defer { busy = false }
        do throws(APIError) {
            for category in optional where category.enabled == turnOn ? false : true {
                try await service.set(category: category.id, enabled: turnOn, key: UUID().uuidString.lowercased())
            }
        } catch {
            categories = try? await service.categories()
            throw error
        }
        try await load()
    }
}

struct LiveNotificationCategories: NotificationCategoryService {
    let api: API
    let membershipId: String

    func categories() async throws(APIError) -> [NotificationCategory] {
        try await api.notificationCategories(membershipId: membershipId)
    }

    func set(category: String, enabled: Bool, key: String) async throws(APIError) {
        _ = try await api.notificationCategories(membershipId: membershipId, change: (category, enabled, key))
    }
}
