import Foundation
import Inventory021

typealias InvWire = Inventory021.Components.Schemas

/// 021 on the phone (parity I01 to I04; 017 FR-039): the numbered list, one item with its history, the add
/// sheet and change, move, retire and restore. Office only; the school checks every write again.
protocol InventoryService: Sendable {
    func list(retired: Bool, number: Int?, cursor: String?) async throws(APIError) -> (items: [InvWire.Item], total: Int, next: String?)
    func options() async throws(APIError) -> (next: Int, types: [String], rooms: [InvWire.Room])
    func item(_ id: String) async throws(APIError) -> (item: InvWire.Item, history: [InvWire.HistoryEntry])
    func add(_ new: InvWire.NewItems) async throws(APIError) -> Int
    func save(_ id: String, _ fields: InvWire.ItemFields) async throws(APIError) -> InvWire.Item
    func retire(_ id: String, reason: String) async throws(APIError) -> InvWire.Item
    func restore(_ id: String, reason: String) async throws(APIError) -> InvWire.Item
}

struct LiveInventoryService: InventoryService {
    let client: Inventory021.Client
    let membershipId: String

    func list(retired: Bool, number: Int?, cursor: String?) async throws(APIError) -> (items: [InvWire.Item], total: Int, next: String?) {
        let (client, id) = (client, membershipId)
        let page = try await API.run {
            try await client.listInventory(path: .init(membershipId: id), query: .init(number: number, retired: retired, cursor: cursor)).ok.body.json
        }
        return (page.items, page.total, page.nextCursor)
    }

    func options() async throws(APIError) -> (next: Int, types: [String], rooms: [InvWire.Room]) {
        let (client, id) = (client, membershipId)
        let body = try await API.run { try await client.getInventoryOptions(path: .init(membershipId: id)).ok.body.json }
        return (body.nextNumber, body.types, body.rooms)
    }

    func item(_ itemId: String) async throws(APIError) -> (item: InvWire.Item, history: [InvWire.HistoryEntry]) {
        let (client, id) = (client, membershipId)
        let body = try await API.run { try await client.getInventoryItem(path: .init(membershipId: id, itemId: itemId)).ok.body.json }
        return (body.item, body.history)
    }

    func add(_ new: InvWire.NewItems) async throws(APIError) -> Int {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.addInventoryItems(path: .init(membershipId: id), body: .json(new)).created.body.json.quantity }
    }

    func save(_ itemId: String, _ fields: InvWire.ItemFields) async throws(APIError) -> InvWire.Item {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.updateInventoryItem(path: .init(membershipId: id, itemId: itemId), body: .json(fields)).ok.body.json }
    }

    func retire(_ itemId: String, reason: String) async throws(APIError) -> InvWire.Item {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.retireInventoryItem(path: .init(membershipId: id, itemId: itemId), body: .json(.init(reason: reason))).ok.body.json }
    }

    func restore(_ itemId: String, reason: String) async throws(APIError) -> InvWire.Item {
        let (client, id) = (client, membershipId)
        return try await API.run { try await client.restoreInventoryItem(path: .init(membershipId: id, itemId: itemId), body: .json(.init(reason: reason))).ok.body.json }
    }
}

/// A form value turned into the request, with the checks the school repeats (so a mistake is caught before the call).
enum InventoryForm {
    static let numberRange = 1...999_999
    static let quantityRange = 1...50

    static func number(_ text: String) -> Int?? {
        let t = text.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { return .some(nil) }
        guard let n = Int(t), numberRange.contains(n) else { return nil }
        return .some(n)
    }

    static func quantity(_ text: String) -> Int? {
        let t = text.trimmingCharacters(in: .whitespaces)
        if t.isEmpty { return 1 }
        guard let n = Int(t), quantityRange.contains(n) else { return nil }
        return n
    }

    static func validReason(_ text: String) -> Bool { (3...200).contains(text.trimmingCharacters(in: .whitespacesAndNewlines).count) }
}

@MainActor @Observable
final class InventoryListModel {
    private(set) var items: [InvWire.Item] = []
    private(set) var total = 0
    private(set) var next: String?
    private(set) var loading = false
    private(set) var failure: APIError?
    var retired = false { didSet { if oldValue != retired { Task { await reload() } } } }
    var numberQuery = ""

    let service: any InventoryService
    init(service: any InventoryService) { self.service = service }

    /// The first page replaces the list when it arrives, so a reload keeps the old rows on screen (028 FR-036).
    func reload() async { await fetch(cursor: nil) }
    func more() async { if let next { await fetch(cursor: next) } }

    private func fetch(cursor: String?) async {
        loading = true
        defer { loading = false }
        do throws(APIError) {
            let page = try await service.list(retired: retired, number: Int(numberQuery.trimmingCharacters(in: .whitespaces)), cursor: cursor)
            items = cursor == nil ? page.items : items + page.items
            total = page.total
            next = page.next
            failure = nil
        } catch { failure = error }
    }
}
